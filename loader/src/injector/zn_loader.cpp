#include "zn_loader.hpp"

#include "akar_cso.h"
#include "daemon.h"
#include "logging.h"
#include "zn_api.hpp"
#include "zygisk_next_api.h"

#include <cstdio>

namespace zn {

void loadAllModules() {
    auto mods = zygiskd::ReadZnModules();
    if (mods.empty()) return;
    LOGI("ZN: %zu module lib(s) to load", mods.size());

    for (auto& m : mods) {
        // ZN module libs arrive as fds, loaded with CSOLoader (no soinfo) via
        // /proc/self/fd, exactly like the standard Zygisk module path.
        char fdpath[64];
        snprintf(fdpath, sizeof(fdpath), "/proc/self/fd/%d", (int) m.memfd);
        void* handle = akar_cso_load(fdpath);
        if (!handle) {
            LOGE("ZN: load '%s' failed", m.name.c_str());
            continue;
        }
        auto* zm = reinterpret_cast<ZygiskNextModule*>(akar_cso_sym(handle, "zn_module"));
        if (!zm || !zm->onModuleLoaded) {
            LOGE("ZN: '%s' does not export zn_module", m.name.c_str());
            akar_cso_unload(handle);
            continue;
        }
        if (zm->target_api_version < 1 || zm->target_api_version > ZYGISK_NEXT_API_VERSION) {
            LOGW("ZN: '%s' targets API %d (supported 1..%d), skipping", m.name.c_str(),
                 zm->target_api_version, ZYGISK_NEXT_API_VERSION);
            akar_cso_unload(handle);
            continue;
        }

        auto* h = new ZnModuleHandle();
        h->name = m.name;
        h->companion = m.companion;
        h->target_api_version = zm->target_api_version;

        const ZygiskNextAPI* api = getApiForVersion(zm->target_api_version);
        LOGI("ZN: loading '%s' (api=%d)", m.name.c_str(), zm->target_api_version);
        // Stays resident: the module may keep the api pointer and call back from a
        // thread later, so the handle and library are intentionally not freed.
        zm->onModuleLoaded(h, api);
    }
}

}  // namespace zn
