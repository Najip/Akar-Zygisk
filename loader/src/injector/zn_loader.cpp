#include "zn_loader.hpp"

#include "akar_cso.h"
#include "daemon.h"
#include "logging.h"
#include "zn_api.hpp"
#include "zygisk_next_api.h"

#include <cstdio>
#include <cstring>

namespace zn {

// The ZN runtime is incomplete: inline hooks, companion and the HYOS runtime are still
// stubs, and the self-unmap is not yet held off for resident ZN modules. Auto-loading a
// real ZN module that needs those (e.g. the LSPosed ZN build) makes it run against a
// half-vtable and crashes apps. So ship the foundation DORMANT: load nothing unless
// `zn_runtime=1` is set in /data/adb/akar-zygisk/config. Flip it on only once the runtime
// is complete enough to support the module in question.
static bool zn_runtime_enabled() {
    FILE* f = fopen("/data/adb/akar-zygisk/config", "re");
    if (!f) return false;
    char line[128];
    bool on = false;
    while (fgets(line, sizeof(line), f)) {
        if (strncmp(line, "zn_runtime=1", 12) == 0 &&
            (line[12] == '\0' || line[12] == '\n' || line[12] == '\r')) {
            on = true;
            break;
        }
    }
    fclose(f);
    return on;
}

void loadAllModules() {
    if (!zn_runtime_enabled()) return;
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
