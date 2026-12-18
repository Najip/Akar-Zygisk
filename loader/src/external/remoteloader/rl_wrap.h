#ifndef RL_WRAP_H
#define RL_WRAP_H
#include <stdbool.h>
#include <sys/ptrace.h>
#if defined(__arm__)
#define user_regs_struct user_regs
#endif
#include <sys/user.h>
#ifdef __cplusplus
extern "C" {
#endif
/* Map libzygisk.so into the stopped zygote via a custom remote ELF loader (no dlopen,
 * so no soinfo in the linker's solist), resolve its "entry" export, and call entry(base,size).
 * regs must be the zygote's registers at a linker-ready stop; it is left usable for restore. */
bool rl_inject_loader(int pid, struct user_regs_struct *regs, const char *lib_path);
#ifdef __cplusplus
}
#endif
#endif
