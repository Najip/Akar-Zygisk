#!/system/bin/sh

MODDIR=${0%/*}

# Boot trace: truncated here each boot, appended to by the monitor, daemon and injector.
# Survives a KSU safe-mode boot, so a bootloop is diagnosable on a device with no recovery.
DATADIR=/data/adb/akar-zygisk
BT="$DATADIR/boot-trace.log"
mkdir -p "$DATADIR" 2>/dev/null
: > "$BT" 2>/dev/null
bt() { echo "[  script] $*" >> "$BT" 2>/dev/null; }
bt "post-fs-data: start $(date)"

if [ "$ZYGISK_ENABLED" ]; then
  exit 0
fi

cd "$MODDIR"

if [ "$(which magisk)" ]; then
  for file in ../*; do
    if [ -d "$file" ] && [ -d "$file/zygisk" ] && ! [ -f "$file/disable" ]; then
      if [ -f "$file/post-fs-data.sh" ]; then
        cd "$file"
        log -p i -t "zygisk-sh" "Manually trigger post-fs-data.sh for $file"
        sh "$(realpath ./post-fs-data.sh)"
        cd "$MODDIR"
      fi
    fi
  done
fi

create_sys_perm() {
  mkdir -p $1
  chmod 555 $1
  chcon u:object_r:akar_file:s0 $1
}

# KernelSU has no writable tmpfs at /sbin or /debug_ramdisk (both are read-only), so the
# working dir lives under /data/adb, which is always writable. It is relabelled akar_file
# (see sepolicy.rule) so zygote can reach the daemon socket and the injected library.
export TMP_PATH=/data/adb/akar-zygisk-tmp
rm -rf "$TMP_PATH"

create_sys_perm $TMP_PATH
bt "post-fs-data: tmp ready ($TMP_PATH)"

if [ -f $MODDIR/lib64/libzygisk.so ];then
  create_sys_perm $TMP_PATH/lib64
  cp $MODDIR/lib64/libzygisk.so $TMP_PATH/lib64/libzygisk.so
  chcon u:object_r:akar_file:s0 $TMP_PATH/lib64/libzygisk.so
fi

if [ -f $MODDIR/lib/libzygisk.so ];then
  create_sys_perm $TMP_PATH/lib
  cp $MODDIR/lib/libzygisk.so $TMP_PATH/lib/libzygisk.so
  chcon u:object_r:akar_file:s0 $TMP_PATH/lib/libzygisk.so
fi

[ "$DEBUG" = true ] && export RUST_BACKTRACE=1

# --- injection mode: TapAkar (LKM) or the legacy ptrace monitor ---
# inject_mode in $DATADIR/config: auto (default) | lkm | ptrace. "auto" and "lkm"
# try the TapAkar kernel object when a usable one exists for this kernel (the
# no-ptrace, Taproot-style path); otherwise, and for "ptrace", the monitor runs.
# A bootloop while loading the object leaves a guard that forces ptrace and blocks
# the LKM path until the user clears it (see tapakar.sh, cmd_boot).
inject_mode=auto
[ -r "$DATADIR/config" ] && inject_mode=$(sed -n 's/^inject_mode=//p' "$DATADIR/config" | head -n 1)
case "$inject_mode" in lkm|ptrace|auto) ;; *) inject_mode=auto ;; esac
bt "post-fs-data: inject_mode=$inject_mode"

use_lkm=0
if [ "$inject_mode" != ptrace ] && [ ! -f "$DATADIR/lkm.blocked" ] && sh "$MODDIR/tapakar.sh" ready; then
  _st=$(sh "$MODDIR/tapakar.sh" boot | sed -n 's/^TAPAKAR_STATE=//p' | head -n 1)
  bt "post-fs-data: TapAkar boot -> ${_st:-?}"
  case "$_st" in loaded|loaded-insmod) use_lkm=1 ;; esac
fi

if [ "$use_lkm" = 1 ]; then
  bt "post-fs-data: injection = TapAkar (lkm); ptrace monitor skipped"
else
  bt "post-fs-data: injection = ptrace; launching monitor"
  ./bin/zygisk-ptrace64 monitor &
fi
