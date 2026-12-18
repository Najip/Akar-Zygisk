MODDIR=${0%/*}/..

export TMP_PATH=/data/adb/akar-zygisk-tmp

exec $MODDIR/bin/zygisk-ptrace64 ctl $*
