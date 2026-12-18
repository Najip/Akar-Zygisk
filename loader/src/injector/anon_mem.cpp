#include <sys/mman.h>
#include <dlfcn.h>
#include <link.h>
#include <string>
#include <vector>
#include <tuple>
#include <utility>
#include <cstring>

#include <lsplt.hpp>

#include "logging.h"
#include "anon_mem.hpp"

// Anonymous-memory option (experimental, off by default).
//
// A module library is handed to zygote as a memfd named "jit-cache" and mapped from it, so
// its mappings show "/memfd:jit-cache" in /proc/<pid>/maps. This replaces those file-backed
// mappings with plain anonymous ones holding the same bytes, so the loaded module no longer
// shows a backing file.
//
// IMPORTANT: ART's own JIT code cache is ALSO a memfd named "jit-cache", so the name alone
// can not tell a module apart from the runtime's live JIT. Matching by name would replace
// ART's cache and crash the app. Instead each module's exact load range is recorded when it
// is dlopen'd (register_module_range), and only mappings inside one of those ranges are
// touched. The name is kept as a cheap secondary check.

namespace {
    constexpr uintptr_t PAGE = 0x1000;

    // Load ranges of our own modules, captured at dlopen time (page-aligned, per process).
    std::vector<std::pair<uintptr_t, uintptr_t>> g_module_ranges;

    struct RangeFind {
        uintptr_t base;
        uintptr_t lo;
        uintptr_t hi;
    };

    int phdr_cb(struct dl_phdr_info *info, size_t, void *data) {
        auto *f = reinterpret_cast<RangeFind *>(data);
        if (static_cast<uintptr_t>(info->dlpi_addr) != f->base) return 0;  // not our object
        for (int i = 0; i < info->dlpi_phnum; i++) {
            const auto &ph = info->dlpi_phdr[i];
            if (ph.p_type != PT_LOAD) continue;
            uintptr_t s = static_cast<uintptr_t>(info->dlpi_addr) + ph.p_vaddr;
            uintptr_t e = s + ph.p_memsz;
            if (f->lo == 0 || s < f->lo) f->lo = s;
            if (e > f->hi) f->hi = e;
        }
        return 1;  // found it, stop iterating
    }

    bool within_a_module(uintptr_t start, uintptr_t end) {
        for (const auto &[lo, hi] : g_module_ranges) {
            if (start >= lo && end <= hi) return true;
        }
        return false;
    }

    bool is_module_mapping(const lsplt::MapInfo &map) {
        // Backed by a jit-cache memfd AND inside a range recorded for one of our modules.
        // The name check alone is not enough: ART's JIT cache carries the very same name.
        return map.path.find("jit-cache") != std::string::npos
               && within_a_module(map.start, map.end);
    }

    // Replace one mapping [start,end) with an anonymous copy of its bytes.
    bool anonymize_one(uintptr_t start, uintptr_t end, uint8_t perms) {
        size_t size = end - start;
        if (size == 0) return false;

        // The copy needs to read the original. Add PROT_READ while copying if it is missing
        // (execute-only pages), then restore the real permissions on the new mapping.
        bool added_read = (perms & PROT_READ) == 0;
        if (added_read && mprotect(reinterpret_cast<void *>(start), size, (perms | PROT_READ)) != 0) {
            PLOGE("anon: mprotect +r %zx", start);
            return false;
        }

        void *copy = mmap(nullptr, size, PROT_READ | PROT_WRITE,
                          MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
        if (copy == MAP_FAILED) {
            PLOGE("anon: mmap %zu", size);
            if (added_read) mprotect(reinterpret_cast<void *>(start), size, perms);
            return false;
        }

        memcpy(copy, reinterpret_cast<void *>(start), size);

        // Move the anonymous copy onto the original address, replacing the file-backed mapping.
        void *moved = mremap(copy, size, size,
                             MREMAP_MAYMOVE | MREMAP_FIXED, reinterpret_cast<void *>(start));
        if (moved == MAP_FAILED) {
            PLOGE("anon: mremap -> %zx", start);
            munmap(copy, size);
            return false;
        }

        // Restore the original protections (read may have been added above).
        int prot = ((perms & PROT_READ) ? PROT_READ : 0) |
                   ((perms & PROT_WRITE) ? PROT_WRITE : 0) |
                   ((perms & PROT_EXEC) ? PROT_EXEC : 0);
        if (mprotect(reinterpret_cast<void *>(start), size, prot) != 0) {
            PLOGE("anon: mprotect restore %zx", start);
        }
        return true;
    }
}

// Record the load range of a just-dlopen'd module, found from its entry symbol. Called once
// per module before anonymize_module_mappings runs.
void register_module_range(void *module_entry) {
    if (module_entry == nullptr) return;
    Dl_info di{};
    if (dladdr(module_entry, &di) == 0 || di.dli_fbase == nullptr) {
        LOGW("anon: dladdr failed for module entry %p", module_entry);
        return;
    }
    RangeFind f{reinterpret_cast<uintptr_t>(di.dli_fbase), 0, 0};
    dl_iterate_phdr(phdr_cb, &f);
    if (f.hi <= f.lo) return;
    // Round outward to page bounds so a page-rounded mapping still counts as inside.
    uintptr_t lo = f.lo & ~(PAGE - 1);
    uintptr_t hi = (f.hi + PAGE - 1) & ~(PAGE - 1);
    g_module_ranges.emplace_back(lo, hi);
    LOGD("anon: recorded module range %zx-%zx", lo, hi);
}

void anonymize_module_mappings() {
    int done = 0;
    // Snapshot first: mremap changes the map, so do not iterate it live.
    std::vector<std::tuple<uintptr_t, uintptr_t, uint8_t>> targets;
    for (auto &map : lsplt::MapInfo::Scan()) {
        if (is_module_mapping(map)) {
            targets.emplace_back(map.start, map.end, map.perms);
        }
    }
    for (auto &[start, end, perms] : targets) {
        if (anonymize_one(start, end, perms)) done++;
    }
    if (done) LOGI("anonymized %d module mapping(s)", done);
}
