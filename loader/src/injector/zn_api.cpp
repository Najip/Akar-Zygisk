#include "zn_api.hpp"

#include "elf_util.h"
#include "logging.h"
#include "zygisk_next_api.h"

#include <lsplt.hpp>

#include <cstddef>
#include <cstdint>

using namespace znn;

// Opaque symbol-resolver handle, matching the forward declaration in zygisk_next_api.h.
struct ZnSymbolResolver {
    znn::ElfImage* image = nullptr;
};

namespace zn {

namespace {

// --- Hook API ---------------------------------------------------------------

// pltHook is by (base address, symbol); lsplt hooks by (dev, inode, symbol), so map
// the base address to the dev/inode of the library mapped there via /proc/self/maps.
// Z1: a single RegisterHook + CommitHook per call (not the chained multi-module form).
int api_pltHook(void* base, const char* symbol, void* hook, void** original) {
    if (!base || !symbol || !hook) return ZN_FAILED;
    auto maps = znn::parseMaps("self");
    uintptr_t b = reinterpret_cast<uintptr_t>(base);
    dev_t dev = 0;
    ino_t inode = 0;
    for (const auto& m : maps) {
        if (b >= m.start && b < m.end && m.inode != 0) {
            dev = m.dev;
            inode = m.inode;
            break;
        }
    }
    if (inode == 0) {
        LOGW("ZN pltHook: no file mapping at %p", base);
        return ZN_FAILED;
    }
    void* backup = nullptr;
    if (lsplt::RegisterHook(dev, inode, symbol, hook, &backup) && lsplt::CommitHook()) {
        if (original) *original = backup;
        return ZN_SUCCESS;
    }
    return ZN_FAILED;
}

// inlineHook needs an inline-hook engine (Dobby), not yet vendored in AkarZygisk.
// Fails closed until that milestone; PLT-hook-only ZN modules still work.
int api_inlineHook(void* /*target*/, void* /*addr*/, void** /*original*/) {
    LOGW("ZN inlineHook: not available yet (no inline-hook engine in this build)");
    return ZN_FAILED;
}

int api_inlineUnhook(void* /*target*/) {
    return ZN_FAILED;
}

// --- Symbol resolver (elf_util) --------------------------------------------

ZnSymbolResolver* api_newSymbolResolver(const char* path, void* base) {
    if (!path) return nullptr;
    auto* resolver = new ZnSymbolResolver();
    resolver->image = new ElfImage(path, reinterpret_cast<uintptr_t>(base));
    if (!resolver->image->valid()) {
        LOGW("ZN newSymbolResolver %s: invalid", path);
        delete resolver->image;
        delete resolver;
        return nullptr;
    }
    return resolver;
}

void api_freeSymbolResolver(ZnSymbolResolver* resolver) {
    if (!resolver) return;
    delete resolver->image;
    delete resolver;
}

void* api_getBaseAddress(ZnSymbolResolver* resolver) {
    if (!resolver || !resolver->image) return nullptr;
    return reinterpret_cast<void*>(resolver->image->base());
}

void* api_symbolLookup(ZnSymbolResolver* resolver, const char* name, bool prefix, size_t* size) {
    if (!resolver || !resolver->image || !name) return nullptr;
    const SymbolInfo* s = resolver->image->lookup(name, prefix);
    if (s) {
        if (size) *size = s->size;
        return reinterpret_cast<void*>(s->addr);
    }
    if (!prefix) {
        uintptr_t a = resolver->image->runtimeLookup(name, size);
        if (a) return reinterpret_cast<void*>(a);
    }
    return nullptr;
}

void api_forEachSymbols(ZnSymbolResolver* resolver,
                        bool (*callback)(const char* name, void* addr, size_t size, void* data),
                        void* data) {
    if (!resolver || !resolver->image || !callback) return;
    resolver->image->forEach([&](const char* name, uintptr_t addr, size_t size) {
        return callback(name, reinterpret_cast<void*>(addr), size, data);
    });
}

// --- Companion / Runtime (later milestones) --------------------------------

int api_connectCompanion(void* /*handle*/) {
    LOGW("ZN connectCompanion: not available yet (companion protocol pending)");
    return -1;
}

const ZygiskNextRuntime* api_getRuntime() {
    // HYOS runtime is a later milestone.
    return nullptr;
}

// Stubs for modules that predate the symbol resolver (API < 2).
struct ZnSymbolResolver* api_symbolResolverUnavailable(const char*, void*) {
    LOGE("ZN: symbol resolver requires module API version >= 2");
    return nullptr;
}
void api_freeSymbolResolverUnavailable(struct ZnSymbolResolver*) {}
void* api_getBaseAddressUnavailable(struct ZnSymbolResolver*) { return nullptr; }
void* api_symbolLookupUnavailable(struct ZnSymbolResolver*, const char*, bool, size_t*) {
    return nullptr;
}
void api_forEachSymbolsUnavailable(struct ZnSymbolResolver*,
                                   bool (*)(const char*, void*, size_t, void*), void*) {}

const ZygiskNextAPI kApiFull = {
    api_pltHook,           api_inlineHook,         api_inlineUnhook,
    api_newSymbolResolver, api_freeSymbolResolver, api_getBaseAddress,
    api_symbolLookup,      api_forEachSymbols,
    api_connectCompanion,
    api_getRuntime,
};

const ZygiskNextAPI kApiNoSymbolResolver = {
    api_pltHook,                   api_inlineHook,                    api_inlineUnhook,
    api_symbolResolverUnavailable, api_freeSymbolResolverUnavailable, api_getBaseAddressUnavailable,
    api_symbolLookupUnavailable,   api_forEachSymbolsUnavailable,
    api_connectCompanion,
    api_getRuntime,
};

}  // namespace

const ZygiskNextAPI* getApiForVersion(int target_api_version) {
    if (target_api_version >= 2) return &kApiFull;
    return &kApiNoSymbolResolver;
}

}  // namespace zn
