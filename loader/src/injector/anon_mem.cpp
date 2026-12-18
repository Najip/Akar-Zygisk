#include <sys/mman.h>
#include <string>
#include <vector>

#include <lsplt.hpp>

#include "logging.h"
#include "anon_mem.hpp"

// Anonymous-memory option (experimental, off by default).
//
// A module library is handed to zygote as a memfd and mapped from it, so each of its
// mappings keeps a "/memfd:jit-cache" pathname in /proc/<pid>/maps. This replaces those
// file-backed mappings with plain anonymous ones holding the same bytes, so the loaded
// module no longer shows a backing file.
//
// Scope is deliberately narrow: only mappings whose path marks them as the module memfd
// are touched. The loader's own library is left exactly as it is.

namespace {
    constexpr char MEMFD_MARK[] = "jit-cache";

    bool is_module_mapping(const lsplt::MapInfo &map) {
        // Named, private, and backed by our module memfd.
        return map.path.find(MEMFD_MARK) != std::string::npos;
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
