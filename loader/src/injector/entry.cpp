#include <cstddef>
#include "daemon.h"
#include "logging.h"
#include "zygisk.hpp"
#include "module.hpp"

using namespace std;

void *self_handle = nullptr;

extern "C" [[gnu::visibility("default")]]
void entry(void* addr, size_t size) {
    LOGI("Zygisk library injected, version %s", ZKSU_VERSION);
    (void) addr; (void) size;  // base/size of our own remote mapping, for a later self-unmap
    zygiskd::Init("/data/adb/akar-zygisk-tmp");

    if (!zygiskd::PingHeartbeat()) {
        LOGE("Zygisk daemon is not running");
        return;
    }

#ifdef NDEBUG
    logging::setfd(zygiskd::RequestLogcatFd());
#endif

    set_zygisk_settings(zygiskd::GetSettings());

    LOGI("Start hooking");
    hook_functions();
}
