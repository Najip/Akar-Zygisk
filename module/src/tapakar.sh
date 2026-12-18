#!/system/bin/sh
# tapakar.sh - load/unload the TapAkar kernel object: AkarZygisk's kernel-level
# (LKM) injector, the no-ptrace injection path.
#
# TapAkar is the brand name; the technique is the "Taproot" style AT_ENTRY
# injection (kernel replaces zygote's entry with a trampoline, a freestanding
# resolver loads libzygisk.so - no ptrace, so no TracerPid and no GETEVENTMSG
# leak). This script is the whole userspace side of that path: pick the kernel
# object built for this kernel, insmod it through maxsteeel/lkmloader (insmod
# fallback), or rmmod it. Unlike the ptrace monitor this loads EARLY, at
# post-fs-data, before zygote starts.
#
# It is a trimmed, generalized port of RKP-Mfr-Auto-Match's loader
# (module/rkpvb_lkm.sh): the KMI/object machinery is the same, the RKP payload
# (per-app patching, breakpoint VA, Duck uid) is gone - TapAkar's object is an
# injector, not a per-app patcher, so it takes no uid/VA/app list.
#
# Commands:
#   kmi                 print the detected GKI KMI (android14-6.1, ...) or empty
#   ready               exit 0 if a usable object exists for this kernel (what
#                       post-fs-data checks before choosing the LKM path)
#   load [debug]        pick the object and insmod it; debug=1 for verbose dmesg
#   boot                load at post-fs-data with the bootloop guard (see cmd_boot)
#   unload              rmmod the object
#   status              TAPAKAR_* lines: KMI, object, loaded, source, boot result
#   dump                write tapakar-kernel-info.txt to Download: what a fork
#                       needs to build an object for this kernel
#   install [file]      take your own object (default: newest tapakar*.ko in
#                       Download) after checking it is an arm64 tapakar object
#                       built for exactly this kernel
#   remove              delete your own object and a made one (built-in used again)
#   kmis                the KMIs with a built-in object, the detected and chosen one
#   setkmi <kmi|auto>   choose which built-in object loads, or go back to detecting
#   parts               the boot partitions there are (per slot), active slot first
#   make <part|file>    make the object from a boot image: read its kernel, take the
#                       built-in object of its KMI, give it that kernel's exact
#                       vermagic, and load it. Only the running kernel can be made for.
#
# Hot (un)load works any time after boot. A bad object cannot bootloop the phone:
# the guard ($GUARD) exists while a boot load is in flight and, if found at the
# next boot, forces the ptrace path and blocks the LKM path until cleared.
#
# Runs under the root manager's BusyBox sh (boot) and Android's sh (WebUI): keep
# it to plain POSIX sh and commands both have.

MODDIR="${0%/*}"
KODIR="$MODDIR/lkm/ko"
LOADER="$MODDIR/lkm/lkmloader"
HELPERDIR="$MODDIR/lkm/helper"

MODNAME="tapakar"

# Runtime state lives in the module's persistent data dir (survives module
# updates, unlike $MODDIR). Tests point it elsewhere.
ADB_DIR="${TAPAKAR_TEST_ADB:-/data/adb}"
DATADIR="$ADB_DIR/akar-zygisk"
BOOTSTATE="$DATADIR/lkm.boot"     # last boot attempt's result, for the WebUI
GUARD="$DATADIR/lkm.guard"        # exists while a boot load is in flight
BLOCKED="$DATADIR/lkm.blocked"    # exists: LKM path disabled after a bootloop, until cleared

# Your own object (built in a fork) and a made one. Outside $MODDIR so module
# updates keep them.
LKMDIR="$DATADIR/lkm"
CUSTOM_KO="$LKMDIR/custom.ko"
KMI_PICK="$DATADIR/lkm.kmi"       # the KMI chosen with setkmi
MADE_SRC="$LKMDIR/made.src"
MADE_VM="$LKMDIR/made.vermagic"
MADE_KO="$LKMDIR/made.ko"
DL_DIR="${TAPAKAR_TEST_DL:-/sdcard/Download}"
DUMP_NAME="tapakar-kernel-info.txt"

# "5.10.226-android12-9-..." -> android12-5.10; empty when the release does not say
kmi_of() {
  _ver=$(printf '%s' "$1" | grep -oE '^[0-9]+\.[0-9]+' | head -n 1)
  _and=$(printf '%s' "$1" | grep -oE 'android[0-9]+' | head -n 1)
  [ -n "$_ver" ] && [ -n "$_and" ] && printf '%s-%s' "$_and" "$_ver"
}
kernel_release() { printf '%s' "${TAPAKAR_TEST_RELEASE:-$(uname -r)}"; }
machine() { printf '%s' "${TAPAKAR_TEST_MACHINE:-$(uname -m)}"; }
detect_kmi() { kmi_of "$(kernel_release)"; }
valid_kmi() {
  case "$1" in android[0-9]*-[0-9]*.[0-9]*) ;; *) return 1 ;; esac
  case "$1" in *[!a-z0-9.-]*|*..*) return 1 ;; esac
}
# the KMIs with a built-in object, sorted
builtin_kmis() { for _f in "$KODIR"/*.ko; do [ -f "$_f" ] && { _n=${_f##*/}; printf '%s\n' "${_n%.ko}"; }; done | sort | tr '\n' ' ' | sed 's/ $//'; }
# the KMI you chose, when the module still has its object
pinned_kmi() {
  _p=$(head -n 1 "$KMI_PICK" 2>/dev/null)
  valid_kmi "$_p" && [ -f "$KODIR/$_p.ko" ] && printf '%s' "$_p"
}
# gki: the module ships an object for this kernel's version; non-gki: only a
# fork-built object can load
kernel_variant() {
  _xy=$(printf '%s' "$(kernel_release)" | grep -oE '^[0-9]+\.[0-9]+' | head -n 1)
  for _k in $(builtin_kmis); do [ -n "$_xy" ] && [ "${_k##*-}" = "$_xy" ] && { echo gki; return; }; done
  echo non-gki
}
effective_kmi() { _e=$(pinned_kmi); [ -n "$_e" ] && { printf '%s' "$_e"; return; }; detect_kmi; }

detect_abi() {
  case "$(machine)" in
    aarch64|arm64) echo arm64-v8a ;;
    armv8l|armv7l|arm) echo armeabi-v7a ;;
    *) echo arm64-v8a ;;
  esac
}

# The bundled ELF-reader helper for this ABI (reads a .ko's header/.modinfo and
# boot images; loads nothing). Not shipped yet at M0 - install/make/dump that
# need it degrade gracefully; the built-in load path does not use it.
run_helper() {
  _h="${TAPAKAR_TEST_HELPER:-$HELPERDIR/$(detect_abi)/tapakar_kimg}"
  [ -x "$_h" ] || chmod 0755 "$_h" 2>/dev/null
  [ -f "$_h" ] || return 1
  "$_h" "$@"
}
# KO_ARCH, KO_NAME or KO_VERMAGIC of a kernel object
ko_get() { run_helper --ko "$1" 2>/dev/null | sed -n "s/^KO_$2=//p" | head -n 1; }
# the kernel an object was built for: first word of its vermagic
ko_release() { _v=$(ko_get "$1" VERMAGIC); printf '%s' "${_v%% *}"; }

PROC_MODULES="${TAPAKAR_TEST_PROC_MODULES:-/proc/modules}"
is_loaded() { grep -q "^$MODNAME " "$PROC_MODULES" 2>/dev/null; }

# The object to load: your own when there is one, else the one CI built for this
# KMI. Sets _ko, or prints the state that stops the load and returns 1. Yours
# must still be built for the running kernel.
pick_ko() {
  if [ -f "$CUSTOM_KO" ]; then
    _ko="$CUSTOM_KO"
    if [ "$(ko_release "$_ko")" != "$(kernel_release)" ]; then echo "TAPAKAR_STATE=custom-mismatch"; return 1; fi
    return 0
  fi
  _kmi=$(effective_kmi)
  if [ -z "$_kmi" ]; then echo "TAPAKAR_STATE=no-kmi"; return 1; fi
  _ko="$KODIR/$_kmi.ko"
  if [ ! -f "$_ko" ]; then echo "TAPAKAR_STATE=no-ko"; return 1; fi
  # made from the boot image: same object with this kernel's exact vermagic
  if [ -f "$MADE_VM" ]; then
    _vm=$(head -n 1 "$MADE_VM" 2>/dev/null)
    if [ "${_vm%% *}" = "$(kernel_release)" ] && run_helper --ko-vermagic "$_ko" "$MADE_KO" "$_vm" 2>/dev/null | grep -q '^KOV=ok'; then
      _ko="$MADE_KO"
    fi
  fi
}

# ready: exit 0 if the LKM path has a usable object for this kernel. post-fs-data
# calls this before choosing LKM over ptrace.
cmd_ready() { pick_ko >/dev/null 2>&1; }

cmd_load() {
  _dbg=${1:-0}
  if [ -n "$TAPAKAR_TEST" ]; then echo "TAPAKAR_STATE=test-skip"; return 0; fi

  pick_ko || return 1
  # tests: everything up to the insmod itself
  if [ -n "$TAPAKAR_TEST_DRYLOAD" ]; then echo "TAPAKAR_STATE=would-load"; echo "TAPAKAR_KO=$_ko"; return 0; fi

  [ -f "$LOADER" ] && chmod 0755 "$LOADER" 2>/dev/null
  is_loaded && rmmod "$MODNAME" 2>/dev/null

  # The injector takes only debug at M0; libzygisk path params are added in M2.
  _args="debug=$_dbg"
  if [ -x "$LOADER" ] && "$LOADER" "$_ko" $_args >/dev/null 2>&1 && is_loaded; then
    echo "TAPAKAR_STATE=loaded"
  elif insmod "$_ko" $_args 2>/dev/null && is_loaded; then
    echo "TAPAKAR_STATE=loaded-insmod"
  else
    echo "TAPAKAR_STATE=load-failed"
    return 1
  fi
}

# Load at post-fs-data with the bootloop guard.
#  - $GUARD exists from just before the load until 15 s after a successful one.
#  - Finding $GUARD at the next boot means that boot died inside or right after
#    loading the object: $BLOCKED is written so the LKM path stays off (ptrace
#    runs) until the user clears it from the WebUI, and this boot falls back to
#    ptrace. A bad object cannot bootloop the phone.
cmd_boot() {
  if [ -f "$GUARD" ]; then
    rm -f "$GUARD"
    : > "$BLOCKED" 2>/dev/null
    echo "boot-guard" > "$BOOTSTATE"
    echo "TAPAKAR_STATE=boot-guard"
    return 1
  fi
  echo "pending" > "$BOOTSTATE"
  touch "$GUARD"
  _st=$(cmd_load 0 | sed -n 's/^TAPAKAR_STATE=//p' | head -n 1)
  _st=${_st:-load-failed}
  case "$_st" in
    loaded|loaded-insmod)
      echo "$_st" > "$BOOTSTATE"
      echo "TAPAKAR_STATE=$_st"
      # Clear the guard after a grace period in the background, so post-fs-data is
      # not blocked waiting. If this boot dies before the grace period ends, the
      # guard survives to the next boot and the LKM path is blocked (see above).
      ( sleep "${TAPAKAR_GUARD_SECS:-15}"; rm -f "$GUARD" ) &
      return 0
      ;;
  esac
  rm -f "$GUARD"
  echo "$_st" > "$BOOTSTATE"
  echo "TAPAKAR_STATE=$_st"
  return 1
}

cmd_unload() {
  if [ -n "$TAPAKAR_TEST" ]; then echo "TAPAKAR_STATE=test-skip"; return 0; fi
  rmmod "$MODNAME" 2>/dev/null
  if is_loaded; then echo "TAPAKAR_STATE=still-loaded"; return 1; fi
  echo "TAPAKAR_STATE=unloaded"
}

cmd_status() {
  _kmi=$(effective_kmi)
  echo "TAPAKAR_KMI=$_kmi"
  echo "TAPAKAR_KMI_AUTO=$(detect_kmi)"
  echo "TAPAKAR_KMI_PICK=$(pinned_kmi)"
  echo "TAPAKAR_KMIS=$(builtin_kmis)"
  echo "TAPAKAR_VARIANT=$(kernel_variant)"
  echo "TAPAKAR_SLOT=$(slot)"
  echo "TAPAKAR_PARTS=$(list_parts | tr '\n' ' ' | sed 's/ $//')"
  echo "TAPAKAR_RELEASE=$(kernel_release)"
  echo "TAPAKAR_ABI=$(detect_abi)"
  if [ -f "$CUSTOM_KO" ]; then
    echo "TAPAKAR_KO=$CUSTOM_KO"
    echo "TAPAKAR_SRC=custom"
    echo "TAPAKAR_CUSTOM_FOR=$(ko_release "$CUSTOM_KO")"
    echo "TAPAKAR_CUSTOM_FROM=$(head -n 1 "$LKMDIR/custom.src" 2>/dev/null)"
  elif [ -n "$_kmi" ] && [ -f "$KODIR/$_kmi.ko" ]; then
    echo "TAPAKAR_KO=$KODIR/$_kmi.ko"
    if [ -f "$MADE_SRC" ]; then
      echo "TAPAKAR_SRC=made"
      echo "TAPAKAR_MADE_FROM=$(head -n 1 "$MADE_SRC" 2>/dev/null)"
      _mv=$(head -n 1 "$MADE_VM" 2>/dev/null); echo "TAPAKAR_MADE_FOR=${_mv%% *}"
    else
      echo "TAPAKAR_SRC=builtin"
    fi
  else
    echo "TAPAKAR_KO="
    echo "TAPAKAR_SRC=none"
  fi
  [ -f "$BLOCKED" ] && echo "TAPAKAR_BLOCKED=1" || echo "TAPAKAR_BLOCKED=0"
  if [ -f "$BOOTSTATE" ]; then
    _b=$(head -n 1 "$BOOTSTATE" 2>/dev/null); echo "TAPAKAR_BOOT=${_b:-none}"
  else
    echo "TAPAKAR_BOOT=none"
  fi
  if [ -n "$TAPAKAR_TEST" ]; then echo "TAPAKAR_STATE=test"; return 0; fi
  if is_loaded; then echo "TAPAKAR_STATE=loaded"; else echo "TAPAKAR_STATE=off"; fi
}

# install [file]: your own object, built in your fork from this phone's dump. Must
# be an arm64 kernel object named tapakar whose vermagic starts with this kernel's
# release, so an object for another phone or an older kernel is refused here.
cmd_install() {
  _f="$1"
  [ -n "$_f" ] || _f=$(ls -t "$DL_DIR"/tapakar*.ko 2>/dev/null | head -n 1)
  if [ -z "$_f" ] || [ ! -f "$_f" ]; then echo "TAPAKAR_INSTALL=no-file"; return 1; fi
  echo "TAPAKAR_INSTALL_FILE=${_f##*/}"
  _arch=$(ko_get "$_f" ARCH)
  if [ -z "$_arch" ]; then echo "TAPAKAR_INSTALL=not-ko"; return 1; fi
  if [ "$_arch" != aarch64 ]; then echo "TAPAKAR_INSTALL=wrong-arch"; return 1; fi
  if [ "$(ko_get "$_f" NAME)" != "$MODNAME" ]; then echo "TAPAKAR_INSTALL=wrong-name"; return 1; fi
  _for=$(ko_release "$_f")
  if [ "$_for" != "$(kernel_release)" ]; then echo "TAPAKAR_INSTALL_FOR=$_for"; echo "TAPAKAR_INSTALL=wrong-kernel"; return 1; fi
  mkdir -p "$LKMDIR" && cp -f "$_f" "$CUSTOM_KO.new" && chmod 0600 "$CUSTOM_KO.new" && mv -f "$CUSTOM_KO.new" "$CUSTOM_KO" \
    || { rm -f "$CUSTOM_KO.new"; echo "TAPAKAR_INSTALL=copy-failed"; return 1; }
  echo "${_f##*/}" > "$LKMDIR/custom.src"
  rm -f "$MADE_SRC" "$MADE_VM" "$MADE_KO"
  echo "TAPAKAR_INSTALL=ok"
}

cmd_remove() {
  rm -f "$CUSTOM_KO" "$LKMDIR/custom.src" "$MADE_SRC" "$MADE_VM" "$MADE_KO"
  rmdir "$LKMDIR" 2>/dev/null
  echo "TAPAKAR_REMOVE=ok"
}

cmd_setkmi() {
  case "$1" in
    auto|'') rm -f "$KMI_PICK"; echo "TAPAKAR_SETKMI=ok" ;;
    *)
      valid_kmi "$1" || { echo "TAPAKAR_SETKMI=bad"; return 1; }
      [ -f "$KODIR/$1.ko" ] || { echo "TAPAKAR_SETKMI=no-ko"; return 1; }
      printf '%s\n' "$1" > "$KMI_PICK" && chmod 0644 "$KMI_PICK" 2>/dev/null
      echo "TAPAKAR_SETKMI=ok" ;;
  esac
}

# The active slot ("_a", "_b"; empty on a phone without slots)
slot() { printf '%s' "${TAPAKAR_TEST_SLOT-$(getprop ro.boot.slot_suffix 2>/dev/null)}"; }
part_dev() {
  for _d in ${TAPAKAR_TEST_BYNAME:-/dev/block/by-name /dev/block/bootdevice/by-name $(ls -d /dev/block/platform/*/by-name /dev/block/platform/*/*/by-name 2>/dev/null)}; do
    [ -e "$_d/$1" ] && { printf '%s' "$_d/$1"; return 0; }
  done
  return 1
}
list_parts() {
  _s=$(slot); _o=""
  case "$_s" in _a) _o=_b ;; _b) _o=_a ;; esac
  for _p in "boot$_s" "init_boot$_s" ${_o:+"boot$_o" "init_boot$_o"} boot init_boot boot_a init_boot_a boot_b init_boot_b; do
    case " $_seen " in *" $_p "*) continue ;; esac
    _seen="$_seen $_p"
    part_dev "$_p" >/dev/null && printf '%s\n' "$_p"
  done
  _seen=""
}
kv_of() { printf '%s\n' "$2" | sed -n "s/^$1=//p" | head -n 1; }

cmd_make() {
  _src=$1; _kp=""
  case "$_src" in
    boot|boot_a|boot_b|init_boot|init_boot_a|init_boot_b)
      _kp=${_src#init_}
      _img=$(part_dev "$_kp") || { echo "TAPAKAR_MAKE=no-part"; return 1; }
      _label=$_src ;;
    /*)
      [ -f "$_src" ] || { echo "TAPAKAR_MAKE=no-file"; return 1; }
      _img=$_src; _label=${_src##*/} ;;
    *) echo "TAPAKAR_MAKE=bad-source"; return 1 ;;
  esac
  echo "TAPAKAR_MAKE_FROM=$_label"
  [ -n "$_kp" ] && [ "$_kp" != "$_src" ] && echo "TAPAKAR_MAKE_KERNEL_FROM=$_kp"
  mkdir -p "$LKMDIR" 2>/dev/null
  _k="$LKMDIR/kernel.tmp"
  _r=$(run_helper --kimg "$_img" "$_k")
  case "$(kv_of KIMG "$_r")" in
    ok) ;;
    nokernel) rm -f "$_k"; echo "TAPAKAR_MAKE=no-kernel"; return 1 ;;
    readfail) rm -f "$_k"; echo "TAPAKAR_MAKE=read-failed"; return 1 ;;
    *) rm -f "$_k"; echo "TAPAKAR_MAKE=not-boot"; return 1 ;;
  esac
  if [ "$(kv_of KIMG_COMP "$_r")" = gzip ]; then
    if gz_cat "$_k" > "$_k.raw" && [ -s "$_k.raw" ]; then mv -f "$_k.raw" "$_k"; else rm -f "$_k" "$_k.raw"; echo "TAPAKAR_MAKE=unpack-failed"; return 1; fi
  fi
  _v=$(run_helper --kver "$_k"); rm -f "$_k"
  _rel=$(kv_of KVER_RELEASE "$_v"); _vm=$(kv_of KVER_VERMAGIC "$_v")
  [ -n "$_rel" ] || { echo "TAPAKAR_MAKE=no-version"; return 1; }
  echo "TAPAKAR_MAKE_RELEASE=$_rel"
  [ "$_rel" = "$(kernel_release)" ] || { echo "TAPAKAR_MAKE=other-kernel"; return 1; }
  _kmi=$(pinned_kmi); [ -n "$_kmi" ] || _kmi=$(kmi_of "$_rel")
  [ -n "$_kmi" ] || { echo "TAPAKAR_MAKE=pick-kmi"; return 1; }
  echo "TAPAKAR_MAKE_KMI=$_kmi"
  [ -f "$KODIR/$_kmi.ko" ] || { echo "TAPAKAR_MAKE=no-ko"; return 1; }
  if [ -n "$_vm" ]; then
    run_helper --ko-vermagic "$KODIR/$_kmi.ko" "$MADE_KO" "$_vm" 2>/dev/null | grep -q '^KOV=ok' || { echo "TAPAKAR_MAKE=write-failed"; return 1; }
    printf '%s\n' "$_vm" > "$MADE_VM"
  else
    rm -f "$MADE_VM" "$MADE_KO"
  fi
  echo "TAPAKAR_MAKE_VERMAGIC=$_vm"
  printf '%s\n' "$_label" > "$MADE_SRC"
  printf '%s\n' "$_kmi" > "$KMI_PICK"
  rm -f "$CUSTOM_KO" "$LKMDIR/custom.src"
  echo "TAPAKAR_MAKE=ok"
  cmd_load 0
}

gz_cat() {
  for _z in zcat "gzip -dc" "/data/adb/ksu/bin/busybox zcat" "/data/adb/ap/bin/busybox zcat" "/data/adb/magisk/busybox zcat"; do
    $_z "$1" 2>/dev/null && return 0
  done
  return 1
}
b64() {
  for _z in base64 "/data/adb/ksu/bin/busybox base64" "/data/adb/ap/bin/busybox base64" "/data/adb/magisk/busybox base64"; do
    $_z "$1" 2>/dev/null && return 0
  done
  return 1
}
prop() { [ -n "$TAPAKAR_TEST" ] && { printf 'test'; return; }; getprop "$1" 2>/dev/null; }

# dump: one text file in Download with what a fork needs to build a tapakar object
# for this kernel. Nothing that identifies the phone (no serial, IMEI, accounts).
# BLOCKERS lists what stops any object from loading here. TapAkar's object hooks
# the exec path, so the symbols that matter are kprobes + module loading (not RKP's
# hw-breakpoint).
cmd_dump() {
  _ks="${TAPAKAR_TEST_KALLSYMS:-/proc/kallsyms}"
  _cz="${TAPAKAR_TEST_CONFIGGZ:-/proc/config.gz}"
  _pm="${TAPAKAR_TEST_PROC_MODULES:-/proc/modules}"
  _se="${TAPAKAR_TEST_SIGENF:-/sys/module/module/parameters/sig_enforce}"
  mkdir -p "$DL_DIR" 2>/dev/null
  _out="$DL_DIR/$DUMP_NAME"
  _syms=" $(grep -oE ' (register_kprobe|register_kretprobe|kallsyms_lookup_name|for_each_kernel_tracepoint|tracepoint_probe_register|module_layout)$' "$_ks" 2>/dev/null | sort -u | tr -d ' ' | tr '\n' ' ')"
  _has() { case "$_syms" in *" $1 "*) echo y ;; *) echo n ;; esac; }
  _cfgs=""
  [ -f "$_cz" ] && _cfgs=$(gz_cat "$_cz" | grep -E '^CONFIG_(MODULES|MODULE_UNLOAD|MODVERSIONS|MODULE_SIG|MODULE_SIG_FORCE|KPROBES|KRETPROBES|TRACEPOINTS|KALLSYMS|KALLSYMS_ALL|LTO_CLANG|CFI_CLANG|TIMA_LKMAUTH|LOCALVERSION)=')
  _bl=""
  [ "$(machine)" = aarch64 ] || _bl="$_bl arch"
  [ -f "$_pm" ] || _bl="$_bl modules"
  [ "$(cat "$_se" 2>/dev/null)" = Y ] && _bl="$_bl signed-only"
  printf '%s\n' "$_cfgs" | grep -q '^CONFIG_TIMA_LKMAUTH=y' && _bl="$_bl lkmauth"
  if [ "$_syms" != " " ]; then
    if [ "$(_has register_kprobe)" = n ] && { [ "$(_has for_each_kernel_tracepoint)" = n ] || [ "$(_has tracepoint_probe_register)" = n ]; }; then
      _bl="$_bl hooks"
    fi
  fi
  _kmi=$(detect_kmi)
  _builtin=no; [ -n "$_kmi" ] && [ -f "$KODIR/$_kmi.ko" ] && _builtin=yes
  _donor=$(ls /vendor/lib/modules/*.ko /vendor_dlkm/lib/modules/*.ko /odm/lib/modules/*.ko /system/lib/modules/*.ko 2>/dev/null | head -n 1)
  {
    echo "# AkarZygisk TapAkar: this phone's kernel, for building your own tapakar.ko."
    echo "# Upload this file to the custom-lkm folder of your fork. No serial, IMEI or account is in it."
    echo "TAPAKAR_DUMP=1"
    echo "DATE=$(date '+%Y-%m-%dT%H:%M:%S%z' 2>/dev/null)"
    echo "MODULE=$(sed -n 's/^version=//p' "$MODDIR/module.prop" 2>/dev/null | head -n 1)"
    echo "RELEASE=$(kernel_release)"
    echo "VERSION=$(cat "${TAPAKAR_TEST_PROCVERSION:-/proc/version}" 2>/dev/null)"
    echo "MACHINE=$(machine)"
    echo "KMI=$_kmi"
    echo "BUILTIN=$_builtin"
    echo "MANUFACTURER=$(prop ro.product.vendor.manufacturer)"
    _v=$(prop ro.product.vendor.model); [ -n "$_v" ] || _v=$(prop ro.product.model); echo "MODEL=$_v"
    _v=$(prop ro.product.vendor.device); [ -n "$_v" ] || _v=$(prop ro.product.device); echo "DEVICE=$_v"
    echo "PLATFORM=$(prop ro.board.platform)"
    echo "ANDROID=$(prop ro.build.version.release)"
    echo "SDK=$(prop ro.build.version.sdk)"
    echo "HAS_KPROBES=$(_has register_kprobe)"
    echo "HAS_KRETPROBES=$(_has register_kretprobe)"
    echo "HAS_KALLSYMS_LOOKUP=$(_has kallsyms_lookup_name)"
    echo "HAS_TRACEPOINTS=$(_has for_each_kernel_tracepoint)"
    echo "HAS_MODVERSIONS=$(_has module_layout)"
    echo "SIG_ENFORCE=$(cat "$_se" 2>/dev/null)"
    echo "DONOR=$_donor"
    [ -n "$_donor" ] && echo "DONOR_VERMAGIC=$(ko_get "$_donor" VERMAGIC)"
    printf '%s\n' "$_cfgs" | sed -n 's/^CONFIG_/CFG_/p'
    echo "BLOCKERS=${_bl# }"
    if [ -f "$_cz" ] && b64 "$_cz" > "$_out.cfg" 2>/dev/null && [ -s "$_out.cfg" ]; then
      echo "CONFIG=gzip-base64"
      echo "-----BEGIN CONFIG-----"
      cat "$_out.cfg"
      echo "-----END CONFIG-----"
    else
      echo "CONFIG=none"
    fi
    rm -f "$_out.cfg"
  } > "$_out" 2>/dev/null || { echo "TAPAKAR_DUMP="; return 1; }
  echo "TAPAKAR_DUMP=$_out"
  echo "TAPAKAR_DUMP_BLOCKERS=${_bl# }"
  echo "TAPAKAR_DUMP_BUILTIN=$_builtin"
  [ -f "$_cz" ] && echo "TAPAKAR_DUMP_CONFIG=1" || echo "TAPAKAR_DUMP_CONFIG=0"
}

case "$1" in
  kmi)     detect_kmi ;;
  ready)   cmd_ready; exit $? ;;
  load)    cmd_load "$2" ;;
  boot)    cmd_boot ;;
  unload)  cmd_unload ;;
  status)  cmd_status ;;
  dump)    cmd_dump ;;
  install) cmd_install "$2" ;;
  remove)  cmd_remove ;;
  kmis)    echo "TAPAKAR_KMIS=$(builtin_kmis)"; echo "TAPAKAR_KMI_AUTO=$(detect_kmi)"; echo "TAPAKAR_KMI_PICK=$(pinned_kmi)" ;;
  setkmi)  cmd_setkmi "$2" ;;
  parts)   echo "TAPAKAR_SLOT=$(slot)"; list_parts | sed 's/^/TAPAKAR_PART=/' ;;
  make)    cmd_make "$2" ;;
  *) echo "usage: tapakar.sh kmi|ready|load [debug]|boot|unload|status|dump|install [file]|remove|kmis|setkmi <kmi|auto>|parts|make <part|file>" >&2; exit 2 ;;
esac
exit 0
