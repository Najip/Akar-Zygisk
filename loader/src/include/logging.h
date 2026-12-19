#pragma once

#include <android/log.h>
#include <errno.h>
#include <string.h>

#ifndef LOG_TAG
#if defined(__LP64__)
# define LOG_TAG "zygisk-core64"
#else
# define LOG_TAG "zygisk-core32"
#endif
#endif

// Release builds are deliberately silent. Nothing is written to logcat (so a
// detector cannot read our zygisk-core* lines) and no daemon log socket is opened
// in entry() -- that socket fd was inherited by every forked app and a later log
// write to it crashed hardened/detection apps (the post-build-26 release
// regression). Debug builds keep full logging to logcat. The `if (false)` form
// keeps every log argument type-checked and "used", so stripping the calls can
// never introduce unused-variable build failures; the call is dead-code-eliminated.
#ifndef NDEBUG
#define LOGD(...)  logging::log(ANDROID_LOG_DEBUG, LOG_TAG, __VA_ARGS__)
#define LOGV(...)  logging::log(ANDROID_LOG_VERBOSE, LOG_TAG, __VA_ARGS__)
#define LOGI(...)  logging::log(ANDROID_LOG_INFO, LOG_TAG, __VA_ARGS__)
#define LOGW(...)  logging::log(ANDROID_LOG_WARN, LOG_TAG, __VA_ARGS__)
#define LOGE(...)  logging::log(ANDROID_LOG_ERROR, LOG_TAG, __VA_ARGS__)
#define LOGF(...)  logging::log(ANDROID_LOG_FATAL, LOG_TAG, __VA_ARGS__)
#define PLOGE(fmt, args...) LOGE(fmt " failed with %d: %s", ##args, errno, strerror(errno))
#else
#define LOGD(...)  do {} while (0)
#define LOGV(...)  do {} while (0)
#define LOGI(...)  do { if (false) logging::log(ANDROID_LOG_INFO, LOG_TAG, __VA_ARGS__); } while (0)
#define LOGW(...)  do { if (false) logging::log(ANDROID_LOG_WARN, LOG_TAG, __VA_ARGS__); } while (0)
#define LOGE(...)  do { if (false) logging::log(ANDROID_LOG_ERROR, LOG_TAG, __VA_ARGS__); } while (0)
#define LOGF(...)  do { if (false) logging::log(ANDROID_LOG_FATAL, LOG_TAG, __VA_ARGS__); } while (0)
#define PLOGE(fmt, args...) do { if (false) logging::log(ANDROID_LOG_ERROR, LOG_TAG, fmt " failed with %d: %s", ##args, errno, strerror(errno)); } while (0)
#endif

namespace logging {
    void setfd(int fd);

    int getfd();

    [[gnu::format(printf, 3, 4)]]
    void log(int prio, const char* tag, const char* fmt, ...);
}
