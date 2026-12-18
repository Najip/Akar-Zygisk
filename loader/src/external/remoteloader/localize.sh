#!/bin/sh
# Rename every globally-defined symbol in the static lib to an rl_ prefix, except the single
# public API (rl_inject_loader). Consistent across all members, so the lib's own cross-object
# calls still resolve, while none of its helpers collide with the ptracer's identically-named
# utils (read_proc, remote_call, get_regs, ...).
set -e
NM="$1"; OBJCOPY="$2"; RANLIB="$3"; AR="$4"
MAP="$(dirname "$AR")/rl_redefine.txt"
"$NM" --defined-only --extern-only "$AR" 2>/dev/null \
  | awk 'NF==3 && $2 ~ /^[A-Za-z]$/ {print $3}' \
  | sort -u | grep -vx rl_inject_loader \
  | awk '{print $1" rl_"$1}' > "$MAP"
"$OBJCOPY" --redefine-syms="$MAP" "$AR"
"$RANLIB" "$AR" 2>/dev/null || true
echo "remoteloader: renamed $(wc -l < "$MAP") symbols to rl_ prefix"
