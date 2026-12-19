#include <sys/ptrace.h>
#include <unistd.h>
#include <sys/uio.h>
#include <sys/auxv.h>
#include <elf.h>
#include <link.h>
#include <vector>
#include <string>
#include <sys/mman.h>
#include <sys/wait.h>
#include <cstdlib>
#include <cstdio>
#include <dlfcn.h>
#include <signal.h>
#include <sys/system_properties.h>
#include <string>
#include <cinttypes>

#include "utils.hpp"
#include "rl_wrap.h"

// Persistent tracer-side markers: a remote-loader failure here would otherwise only hit logcat,
// which is lost across a bootloop. These land in the same boot-trace the daemon/injector use.
static void bt(const char *msg) {
    FILE *f = fopen("/data/adb/akar-zygisk/boot-trace.log", "a");
    if (f == nullptr) return;
    fprintf(f, "[ tracer ] %s\n", msg);
    fclose(f);
}

bool inject_on_main(int pid, const char *lib_path) {
    LOGI("injecting %s to zygote %d", lib_path, pid);
    // parsing KernelArgumentBlock
    // https://cs.android.com/android/platform/superproject/main/+/main:bionic/libc/private/KernelArgumentBlock.h;l=30;drc=6d1ee77ee32220e4202c3066f7e1f69572967ad8
    struct user_regs_struct regs{}, backup{};
    auto map = MapInfo::Scan(std::to_string(pid));
    if (!get_regs(pid, regs)) return false;
    auto arg = static_cast<uintptr_t>(regs.REG_SP);
    LOGV("kernel argument %" PRIxPTR " %s", arg, get_addr_mem_region(map, arg).c_str());
    int argc;
    auto argv = reinterpret_cast<char **>(reinterpret_cast<uintptr_t *>(arg) + 1);
    LOGV("argv %p", argv);
    read_proc(pid, arg, &argc, sizeof(argc));
    LOGV("argc %d", argc);
    auto envp = argv + argc + 1;
    LOGV("envp %p", envp);
    auto p = envp;
    while (true) {
        uintptr_t *buf;
        read_proc(pid, (uintptr_t) p, &buf, sizeof(buf));
        if (buf != nullptr) ++p;
        else break;
    }
    ++p;
    auto auxv = reinterpret_cast<ElfW(auxv_t) *>(p);
    LOGV("auxv %p %s", auxv, get_addr_mem_region(map, (uintptr_t) auxv).c_str());
    auto v = auxv;
    uintptr_t entry_addr = 0;
    uintptr_t addr_of_entry_addr = 0;
    while (true) {
        ElfW(auxv_t) buf;
        read_proc(pid, (uintptr_t) v, &buf, sizeof(buf));
        if (buf.a_type == AT_ENTRY) {
            entry_addr = (uintptr_t) buf.a_un.a_val;
            addr_of_entry_addr = (uintptr_t) v + offsetof(ElfW(auxv_t), a_un);
            LOGV("entry address %" PRIxPTR " %s (entry=%" PRIxPTR ", entry_addr=%" PRIxPTR ")", entry_addr,
                 get_addr_mem_region(map, entry_addr).c_str(), (uintptr_t) v, addr_of_entry_addr);
            break;
        }
        if (buf.a_type == AT_NULL) break;
        v++;
    }
    if (entry_addr == 0) {
        LOGE("failed to get entry");
        return false;
    }

    // Replace the program entry with an invalid address
    // For arm32 compatibility, we set the last bit to the same as the entry address
    uintptr_t break_addr = (-0x05ec1cff & ~1) | ((uintptr_t) entry_addr & 1);
    if (!write_proc(pid, (uintptr_t) addr_of_entry_addr, &break_addr, sizeof(break_addr))) return false;
    ptrace(PTRACE_CONT, pid, 0, 0);
    int status;
    wait_for_trace(pid, &status, __WALL);
    if (WIFSTOPPED(status) && WSTOPSIG(status) == SIGSEGV) {
        if (!get_regs(pid, regs)) return false;
        if (static_cast<uintptr_t>(regs.REG_IP & ~1) != (break_addr & ~1)) {
            LOGE("stopped at unknown addr %p", (void *) regs.REG_IP);
            return false;
        }
        // The linker has been initialized now, we can do dlopen
        LOGD("stopped at entry");

        // restore entry address
        if (!write_proc(pid, (uintptr_t) addr_of_entry_addr, &entry_addr, sizeof(entry_addr))) return false;

        // backup registers for restore after injection
        memcpy(&backup, &regs, sizeof(regs));

        // Map libzygisk.so into zygote via the custom remote ELF loader instead of dlopen, so
        // the loader never gets a soinfo in the linker's solist. It resolves and calls
        // entry(base, size); the loader uses the fixed TMP_PATH to reach the daemon socket.
        bt("tracer: remote-mapping libzygisk.so into zygote");
        if (!rl_inject_loader(pid, &regs, lib_path)) {
            LOGE("remote loader injection failed");
            bt("tracer: remote map FAILED");
            return false;
        }
        bt("tracer: remote map + entry() ok");

        // reset pc to entry
        backup.REG_IP = (long) entry_addr;
        LOGD("invoke entry");
        // restore registers
        if (!set_regs(pid, backup)) return false;

        return true;
    } else {
        LOGE("stopped by other reason: %s", parse_status(status).c_str());
    }
    return false;
}

#define STOPPED_WITH(sig, event) (WIFSTOPPED(status) && WSTOPSIG(status) == (sig) && (status >> 16) == (event))

bool trace_zygote(int pid) {
    LOGI("start tracing %d", pid);
#define WAIT_OR_DIE wait_for_trace(pid, &status, __WALL);
#define CONT_OR_DIE \
    if (ptrace(PTRACE_CONT, pid, 0, 0) == -1) { \
        PLOGE("cont"); \
        return false; \
    }
    int status;
    LOGI("tracing %d (tracer %d)", pid, getpid());
    if (ptrace(PTRACE_SEIZE, pid, 0, PTRACE_O_EXITKILL) == -1) {
        PLOGE("seize");
        return false;
    }
    WAIT_OR_DIE
    if (STOPPED_WITH(SIGSTOP, PTRACE_EVENT_STOP)) {
        std::string lib_path = zygiskd::GetTmpPath();
        lib_path += "/lib" LP_SELECT("", "64") "/libzygisk.so";
        if (!inject_on_main(pid, lib_path.c_str())) {
            LOGE("failed to inject");
            return false;
        }
        LOGD("inject done, continue process");
        if (kill(pid, SIGCONT)) {
            PLOGE("kill");
            return false;
        }
        CONT_OR_DIE
        WAIT_OR_DIE
        if (STOPPED_WITH(SIGTRAP, PTRACE_EVENT_STOP)) {
            CONT_OR_DIE
            WAIT_OR_DIE
            if (STOPPED_WITH(SIGCONT, 0)) {
                LOGD("received SIGCONT");
                // Scrub zygote's leftover PTRACE_EVENT_FORK message before releasing it. Otherwise
                // zygote's ptrace_message (its own pid) is inherited by every forked app, and a
                // ptrace-Zygisk detector can fork a child, PTRACE_ATTACH its parent and read that pid
                // back with PTRACE_GETEVENTMSG (ReZygisk issue #171). Resuming zygote into one
                // syscall-stop resets ptrace_message to 0, so apps forked afterwards carry nothing.
                //
                // First tried in build 31 under -flto, which miscompiled the loader (and this
                // ptracer) and crashed apps -- the crash was the LTO, not this scrub, and the
                // miscompile is also why the detector stayed red. Release now builds without -flto
                // (build 34), so this is retried on a clean build.
                if (ptrace(PTRACE_SYSCALL, pid, 0, SIGCONT) != -1) {
                    WAIT_OR_DIE
                    ptrace(PTRACE_DETACH, pid, 0, 0);
                } else {
                    PLOGE("syscall-stop to scrub event message");
                    ptrace(PTRACE_DETACH, pid, 0, SIGCONT);
                }
            }
        } else {
            LOGE("unknown state %s, not SIGTRAP + EVENT_STOP", parse_status(status).c_str());
            ptrace(PTRACE_DETACH, pid, 0, 0);
            return false;
        }
    } else {
        LOGE("unknown state %s, not SIGSTOP + EVENT_STOP", parse_status(status).c_str());
        ptrace(PTRACE_DETACH, pid, 0, 0);
        return false;
    }
    return true;
}
