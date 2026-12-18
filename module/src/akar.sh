#!/system/bin/sh
# Akar Zygisk WebUI helper. Prints plain key=value lines the WebUI parses; also
# collects a redacted log to the Download folder. Kept out of the WebUI's shell logic
# so a change here does not touch the page.
#
# Usage: sh akar.sh status | log

MODDIR=${0%/*}
DATA=/data/adb/akar-zygisk
CONFIG="$DATA/config"
LOGDIR="$DATA/logs"
PROP="$MODDIR/module.prop"

# Strip e-mail addresses and account identifiers from any text. The debug log must never
# carry a Google account name or e-mail address off the device.
redact() {
  sed -E \
    -e 's/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/<EMAIL>/g' \
    -e 's/(account[nN]ame|account|owner|user[nN]ame)[=: ]+[^ ,;]+/\1=<REDACTED>/g'
}

status() {
  echo "@@DEVICE@@"
  echo "model=$(getprop ro.product.model)"
  echo "android=$(getprop ro.build.version.release)"
  echo "abi=$(getprop ro.product.cpu.abi)"

  # Live monitor/zygote/daemon state, written clean by the monitor.
  echo "@@MONITOR@@"
  [ -f "$DATA/monitor_status" ] && cat "$DATA/monitor_status"

  # What each daemon reports (root, version, modules) — one or both ABIs.
  for abi in 64 32; do
    f="$DATA/modules$abi"
    [ -f "$f" ] || continue
    echo "@@ABI$abi@@"
    cat "$f"
  done
  echo "@@CONFIG@@"
  [ -f "$CONFIG" ] && cat "$CONFIG"
  echo "@@END@@"
}

collect_log() {
  mkdir -p "$DATA" 2>/dev/null
  out="/sdcard/Download/akar-zygisk-log-$(date +%Y%m%d-%H%M%S).txt"
  {
    echo "# Akar Zygisk log"
    echo "# $(date)"
    echo "# device: $(getprop ro.product.model) / Android $(getprop ro.build.version.release) / $(getprop ro.product.cpu.abi)"
    echo
    echo "=== module.prop ==="
    cat "$PROP" 2>/dev/null
    echo
    for abi in 64 32; do
      [ -f "$DATA/modules$abi" ] || continue
      echo "=== daemon$abi report ==="
      cat "$DATA/modules$abi"
      echo
    done
    for f in "$LOGDIR"/*.log "$LOGDIR"/*.log.old; do
      [ -f "$f" ] || continue
      echo "=== ${f##*/} ==="
      cat "$f"
      echo
    done
    echo "=== recent logcat (zygisk tags) ==="
    logcat -d -t 500 -s zygisk-core64 zygisk-core32 zygisk-ptrace64 zygisk-ptrace32 zygiskd64 zygiskd32 2>/dev/null
  } | redact > "$out" 2>/dev/null
  chmod 644 "$out" 2>/dev/null
  echo "LOG=$out"
}

case "$1" in
  status) status ;;
  log) collect_log ;;
  *) echo "usage: $0 status|log" >&2; (exit 2) ;;
esac
