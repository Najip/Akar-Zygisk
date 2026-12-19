use crate::lp_select;
use bitflags::bitflags;
use konst::primitive::parse_i32;
use konst::unwrap_ctx;
use log::LevelFilter;
use num_enum::TryFromPrimitive;

pub const MIN_KSU_VERSION: i32 = unwrap_ctx!(parse_i32(env!("MIN_KSU_VERSION")));
pub const MIN_MAGISK_VERSION: i32 = unwrap_ctx!(parse_i32(env!("MIN_MAGISK_VERSION")));
pub const ZKSU_VERSION: &str = env!("ZKSU_VERSION");

#[cfg(debug_assertions)]
pub const MAX_LOG_LEVEL: LevelFilter = LevelFilter::Trace;
#[cfg(not(debug_assertions))]
pub const MAX_LOG_LEVEL: LevelFilter = LevelFilter::Info;

pub const PATH_MODULES_DIR: &str = "..";

/// Akar's own folder for settings, status and logs (root only, survives module updates).
pub const DATA_DIR: &str = "/data/adb/akar-zygisk";
/// `key=value` settings written by the WebUI (see `settings.rs`).
pub const CONFIG_FILE: &str = "/data/adb/akar-zygisk/config";
/// Persistent logs, rotated by size.
pub const LOG_DIR: &str = "/data/adb/akar-zygisk/logs";
/// Per-daemon module report the WebUI reads (`modules64` / `modules32`).
pub const MODULES_REPORT_PREFIX: &str = "/data/adb/akar-zygisk/modules";
/// Boot-stage trace, truncated by post-fs-data.sh each boot. Survives a KSU safe-mode boot,
/// so a bootloop can be diagnosed on a device with no custom recovery.
pub const BOOT_TRACE_FILE: &str = "/data/adb/akar-zygisk/boot-trace.log";

pub const ZYGOTE_INJECTED: i32 = lp_select!(5, 4);
pub const DAEMON_SET_INFO: i32 = lp_select!(7, 6);
pub const DAEMON_SET_ERROR_INFO: i32 = lp_select!(9, 8);
pub const SYSTEM_SERVER_STARTED: i32 = 10;

#[derive(Debug, Eq, PartialEq, TryFromPrimitive)]
#[repr(u8)]
pub enum DaemonSocketAction {
    PingHeartbeat,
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
}

// Zygisk process flags
bitflags! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct ProcessFlags: u32 {
        const PROCESS_GRANTED_ROOT = 1 << 0;
        const PROCESS_ON_DENYLIST = 1 << 1;
        const PROCESS_IS_MANAGER = 1 << 28;
        const PROCESS_ROOT_IS_KSU = 1 << 29;
        const PROCESS_ROOT_IS_MAGISK = 1 << 30;
        const PROCESS_IS_SYSUI = 1 << 31;
    }
}

// Settings the loader asks for with `GetSettings` (keep in sync with loader/src/include/daemon.h).
bitflags! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct SettingFlags: u32 {
        /// After specialization, move module code out of its memfd into anonymous memory.
        const ANONYMOUS_MEMORY = 1 << 0;
        /// Let Akar run its own denylist unmount for hidden apps (only when nothing else owns it).
        const MODULE_UMOUNT = 1 << 1;
    }
}
