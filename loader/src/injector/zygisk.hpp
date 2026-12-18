#pragma once

#include <stdint.h>
#include <jni.h>
#include <vector>

extern void *self_handle;

void hook_functions();

// Settings bits from the daemon, read once at injection (see daemon.h SettingFlag).
void set_zygisk_settings(uint32_t flags);

void revert_unmount_ksu();

void revert_unmount_magisk();

