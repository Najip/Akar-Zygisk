#pragma once

#include <string_view>
#include <string>
#include <unistd.h>
#include <vector>

#if defined(__LP64__)
# define LP_SELECT(lp32, lp64) lp64
#else
# define LP_SELECT(lp32, lp64) lp32
#endif

constexpr auto kCPSocketName = "/" LP_SELECT("cp32", "cp64") ".sock";

class UniqueFd {
    using Fd = int;
public:
    UniqueFd() = default;

    UniqueFd(Fd fd) : fd_(fd) {}

    ~UniqueFd() { if (fd_ >= 0) close(fd_); }

    // Disallow copy
    UniqueFd(const UniqueFd&) = delete;

    UniqueFd& operator=(const UniqueFd&) = delete;

    // Allow move
    UniqueFd(UniqueFd&& other) { std::swap(fd_, other.fd_); }

    UniqueFd& operator=(UniqueFd&& other) {
        std::swap(fd_, other.fd_);
        return *this;
    }

    // Implict cast to Fd
    operator const Fd&() const { return fd_; }

private:
    Fd fd_ = -1;
};

namespace zygiskd {

    struct Module {
        std::string name;
        UniqueFd memfd;

        inline explicit Module(std::string name, int memfd) : name(name), memfd(memfd) {}
    };

    // A ZN (Zygisk Next) API module library handed over by the daemon: its fd (loaded
    // like a standard module) plus whether it declared a companion.
    struct ZnModule {
        std::string name;
        UniqueFd memfd;
        bool companion;

        inline ZnModule(std::string name, int memfd, bool companion)
            : name(name), memfd(memfd), companion(companion) {}
    };

    enum class SocketAction {
        PingHeartBeat,
        RequestLogcatFd,
        GetProcessFlags,
        ReadModules,
        RequestCompanionSocket,
        GetModuleDir,
        ZygoteRestart,
        SystemServerStarted,
        GetSettings,
        WriteBootTrace,
        ReadZnModules,
    };

    // Settings bits (keep in sync with zygiskd/src/constants.rs SettingFlags).
    enum SettingFlag : uint32_t {
        SETTING_ANONYMOUS_MEMORY = 1u << 0,
        SETTING_MODULE_UMOUNT    = 1u << 1,
    };

    void Init(const char *path);

    std::string GetTmpPath();

    // Append one line to the persistent boot-trace via the daemon (best-effort).
    void BootTrace(const char *msg);

    bool PingHeartbeat();

    int RequestLogcatFd();

    std::vector<Module> ReadModules();

    std::vector<ZnModule> ReadZnModules();

    uint32_t GetProcessFlags(uid_t uid);

    int ConnectCompanion(size_t index);

    int GetModuleDir(size_t index);

    void ZygoteRestart();

    void SystemServerStarted();

    uint32_t GetSettings();
}
