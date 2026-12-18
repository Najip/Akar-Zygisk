#include <stdio.h>
#include <stdint.h>
#include <stddef.h>

#include "utils.h"
#include "misc.h"
#include "remote_csoloader.h"
#include "rl_wrap.h"

bool rl_inject_loader(int pid, struct user_regs_struct *regs, const char *lib_path) {
  char pidstr[16];
  snprintf(pidstr, sizeof(pidstr), "%d", pid);

  struct maps_info *rmap = parse_maps(pidstr);
  if (!rmap) { LOGE("rl: parse remote maps failed"); return false; }
  struct maps_info *lmap = parse_maps("self");
  if (!lmap) { LOGE("rl: parse local maps failed"); free_maps(rmap); return false; }

  void *libc_ret = find_module_return_addr(rmap, "libc.so");

  uintptr_t base = 0, entry = 0;
  size_t size = 0;
  bool ok = remote_csoloader_load_and_resolve_entry(pid, regs, rmap, lmap, lib_path, &base, &size, &entry);

  free_maps(lmap);
  free_maps(rmap);

  if (!ok) { LOGE("rl: remote map failed"); return false; }

  LOGD("rl: loader mapped at %p size %zu entry %p", (void *)base, size, (void *)entry);

  long args[2] = { (long)base, (long)size };
  remote_call(pid, regs, entry, (uintptr_t)libc_ret, args, 2);
  return true;
}
