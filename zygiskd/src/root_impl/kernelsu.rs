//! KernelSU detection and per-uid queries.
//!
//! KernelSU has two ways to talk to it:
//!
//! * **Driver fd + ioctl** (current KernelSU, version code 30000+ and late 1.x builds).
//!   A process asks for a driver file descriptor with a `reboot()` "knock": magic
//!   `0xDEADBEEF` / `0xCAFEBABE`, and the kernel writes the new fd to the 4th argument.
//!   Commands are `_IOC(dir, 'K', nr, size)` ioctls on that fd
//!   (see `kernel/include/uapi/supercall.h` in tiann/KernelSU).
//! * **prctl** (older KernelSU): `prctl(0xDEADBEEF, cmd, ...)`. Current KernelSU no longer
//!   answers it at all, which is why a prctl-only daemon sees "no root" there.
//!
//! The driver is tried first, then prctl. The result is detected once and cached.

use crate::constants::MIN_KSU_VERSION;
use log::{info, warn};
use std::fs;
use std::os::fd::RawFd;
use std::sync::OnceLock;

/// How we talk to KernelSU.
#[derive(Clone, Copy, Debug)]
pub enum Channel {
    /// ioctl on a KernelSU driver fd.
    Driver(RawFd),
    /// legacy prctl interface.
    Prctl,
}

#[derive(Clone, Copy, Debug)]
pub enum Version {
    Supported,
    TooOld,
}

#[derive(Clone, Copy, Debug)]
struct Detected {
    channel: Channel,
    version_code: i32,
    version: Version,
    info_flags: u32,
}

static DETECTED: OnceLock<Option<Detected>> = OnceLock::new();

// ---- driver interface ----

const KSU_INSTALL_MAGIC1: u32 = 0xDEAD_BEEF;
const KSU_INSTALL_MAGIC2: u32 = 0xCAFE_BABE;

/// `_IOC(dir, 'K', nr, size)` as defined in `<asm-generic/ioctl.h>`.
const fn ksu_ioc(dir: u32, nr: u32, size: u32) -> u32 {
    (dir << 30) | (size << 16) | ((b'K' as u32) << 8) | nr
}
const IOC_WRITE: u32 = 1;
const IOC_READ: u32 = 2;

/// `_IOR('K', 2, struct ksu_get_info_cmd)`: 4 x u32 (uapi 2+).
const KSU_IOCTL_GET_INFO: u32 = ksu_ioc(IOC_READ, 2, 16);
/// `_IOC(_IOC_READ, 'K', 2, 0)`: the first driver builds (3 x u32 reply).
const KSU_IOCTL_GET_INFO_LEGACY: u32 = ksu_ioc(IOC_READ, 2, 0);
const KSU_IOCTL_UID_GRANTED_ROOT: u32 = ksu_ioc(IOC_READ | IOC_WRITE, 8, 0);
const KSU_IOCTL_UID_SHOULD_UMOUNT: u32 = ksu_ioc(IOC_READ | IOC_WRITE, 9, 0);
/// Returns the manager's app id (older builds returned the full uid; both compare by app id).
const KSU_IOCTL_GET_MANAGER_APPID: u32 = ksu_ioc(IOC_READ, 10, 0);
/// `_IOC(READ|WRITE,'K',13,0)` / `_IOC(WRITE,'K',14,0)`: read / set a kernel feature.
const KSU_IOCTL_GET_FEATURE: u32 = ksu_ioc(IOC_READ | IOC_WRITE, 13, 0);
#[allow(dead_code)]
const KSU_IOCTL_SET_FEATURE: u32 = ksu_ioc(IOC_WRITE, 14, 0);
/// Feature id of KernelSU's in-kernel per-app module unmount (`enum ksu_feature_id`).
const KSU_FEATURE_KERNEL_UMOUNT: u32 = 1;
const KSU_FEATURE_FLAG_SUPPORTED: u8 = 1 << 0;
/// GET_INFO flags: bit 0 set means KernelSU is running as a loadable module (LKM), not built in.
const KSU_INFO_FLAG_LKM: u32 = 1 << 0;

#[repr(C)]
#[derive(Default)]
struct GetInfoCmd {
    version: u32,
    flags: u32,
    features: u32,
    uapi_version: u32,
}

#[repr(C)]
#[derive(Default)]
struct UidQueryCmd {
    uid: u32,
    answer: u8,
}

#[repr(C)]
#[derive(Default)]
struct ManagerAppIdCmd {
    appid: u32,
}

// Mirrors `struct ksu_get_feature_cmd` (uapi/supercall.h). The 4-byte gap the C compiler
// inserts before the 8-byte-aligned `value` is reproduced by #[repr(C)], so it matches.
#[repr(C)]
#[derive(Default)]
struct GetFeatureCmd {
    feature_id: u32,
    value: u64,
    supported: u8,
}

#[allow(dead_code)]
#[repr(C)]
struct SetFeatureCmd {
    feature_id: u32,
    value: u64,
}

const PER_USER_RANGE: u32 = 100_000;

fn ioctl<T>(fd: RawFd, request: u32, arg: &mut T) -> bool {
    // SAFETY: `arg` is a valid #[repr(C)] struct the kernel reads and writes.
    unsafe { libc::ioctl(fd, request as _, arg as *mut T) >= 0 }
}

/// A driver fd we already hold (for example inherited), so no second knock is needed.
fn find_driver_fd() -> Option<RawFd> {
    for entry in fs::read_dir("/proc/self/fd").ok()?.flatten() {
        if let Ok(target) = fs::read_link(entry.path()) {
            let target = target.to_string_lossy();
            if target.ends_with("[ksu_driver]") {
                return entry.file_name().to_string_lossy().parse().ok();
            }
        }
    }
    None
}

/// Ask KernelSU for a driver fd. On a kernel without KernelSU, `reboot()` just fails
/// with EINVAL/EPERM: the magic numbers are not the real reboot magic.
fn knock_driver_fd() -> Option<RawFd> {
    let mut fd: libc::c_int = -1;
    // SAFETY: raw syscall; the kernel writes an int to the pointer we pass as the 4th arg.
    unsafe {
        libc::syscall(
            libc::SYS_reboot,
            KSU_INSTALL_MAGIC1 as libc::c_long,
            KSU_INSTALL_MAGIC2 as libc::c_long,
            0 as libc::c_long,
            &mut fd as *mut libc::c_int,
        );
    }
    (fd >= 0).then_some(fd)
}

fn driver_version(fd: RawFd) -> Option<(i32, u32)> {
    let mut cmd = GetInfoCmd::default();
    if ioctl(fd, KSU_IOCTL_GET_INFO, &mut cmd) || ioctl(fd, KSU_IOCTL_GET_INFO_LEGACY, &mut cmd) {
        let code = cmd.version as i32;
        if code > 0 {
            if cmd.uapi_version > 0 {
                info!("KernelSU driver: version {} uapi {}", code, cmd.uapi_version);
            } else {
                info!("KernelSU driver: version {}", code);
            }
            return Some((code, cmd.flags));
        }
    }
    None
}

// ---- legacy prctl interface ----

const KERNEL_SU_OPTION: i32 = 0xDEAD_BEEF_u32 as i32;
const CMD_GET_VERSION: usize = 2;
const CMD_UID_GRANTED_ROOT: usize = 12;
const CMD_UID_SHOULD_UMOUNT: usize = 13;
const CMD_GET_MANAGER_UID: usize = 16;

fn prctl_version() -> Option<i32> {
    let mut version: i32 = 0;
    // SAFETY: KernelSU writes the version to the pointer; other kernels ignore the call.
    unsafe {
        libc::prctl(
            KERNEL_SU_OPTION,
            CMD_GET_VERSION,
            &mut version as *mut i32,
            0usize,
            0usize,
        )
    };
    (version > 0).then_some(version)
}

/// prctl commands reply through two out-pointers: the answer and a "handled" marker that
/// KernelSU sets to its magic number.
fn prctl_query(cmd: usize, uid: i32) -> Option<bool> {
    // KernelSU writes a C bool (one byte) here; a u32 keeps any wider write in bounds.
    let mut answer: u32 = 0;
    let mut handled: u32 = 0;
    // SAFETY: both pointers are valid for the duration of the call.
    unsafe {
        libc::prctl(
            KERNEL_SU_OPTION,
            cmd,
            uid as usize,
            &mut answer as *mut u32 as usize,
            &mut handled as *mut u32 as usize,
        )
    };
    (handled == KERNEL_SU_OPTION as u32).then_some(answer & 0xff != 0)
}

// ---- detection ----

fn detect() -> Option<Detected> {
    let version_of = |code: i32| {
        if code >= MIN_KSU_VERSION {
            Version::Supported
        } else {
            Version::TooOld
        }
    };

    if let Some(fd) = find_driver_fd().or_else(knock_driver_fd) {
        if let Some((code, info_flags)) = driver_version(fd) {
            return Some(Detected {
                channel: Channel::Driver(fd),
                version_code: code,
                version: version_of(code),
                info_flags,
            });
        }
        // An fd that does not answer GET_INFO is useless; do not keep it open.
        // SAFETY: we own this fd.
        unsafe { libc::close(fd) };
        warn!("KernelSU driver fd did not answer GET_INFO, trying prctl");
    }

    let code = prctl_version()?;
    info!("KernelSU (prctl): version {}", code);
    Some(Detected {
        channel: Channel::Prctl,
        version_code: code,
        version: version_of(code),
        info_flags: 0,
    })
}

fn detected() -> Option<&'static Detected> {
    DETECTED.get_or_init(detect).as_ref()
}

pub fn get_kernel_su() -> Option<Version> {
    detected().map(|d| d.version)
}

/// "32145 (driver)" or "11986 (prctl)", for the status line and the WebUI.
pub fn describe() -> String {
    match detected() {
        Some(d) => format!(
            "{} ({})",
            d.version_code,
            match d.channel {
                Channel::Driver(_) => "driver",
                Channel::Prctl => "prctl",
            }
        ),
        None => "not found".to_string(),
    }
}

/// How KernelSU is integrated: Some(true) = LKM (late-loaded module), Some(false) = built into
/// the kernel, None = unknown (legacy prctl build does not report it).
pub fn is_lkm() -> Option<bool> {
    match detected() {
        Some(d) => match d.channel {
            Channel::Driver(_) => Some(d.info_flags & KSU_INFO_FLAG_LKM != 0),
            Channel::Prctl => None,
        },
        None => None,
    }
}

pub fn uid_granted_root(uid: i32) -> bool {
    match detected().map(|d| d.channel) {
        Some(Channel::Driver(fd)) => {
            let mut cmd = UidQueryCmd { uid: uid as u32, answer: 0 };
            ioctl(fd, KSU_IOCTL_UID_GRANTED_ROOT, &mut cmd) && cmd.answer != 0
        }
        Some(Channel::Prctl) => prctl_query(CMD_UID_GRANTED_ROOT, uid).unwrap_or_else(|| {
            warn!("uid_granted_root: KernelSU did not answer");
            false
        }),
        None => false,
    }
}

pub fn uid_should_umount(uid: i32) -> bool {
    match detected().map(|d| d.channel) {
        Some(Channel::Driver(fd)) => {
            let mut cmd = UidQueryCmd { uid: uid as u32, answer: 0 };
            ioctl(fd, KSU_IOCTL_UID_SHOULD_UMOUNT, &mut cmd) && cmd.answer != 0
        }
        Some(Channel::Prctl) => prctl_query(CMD_UID_SHOULD_UMOUNT, uid).unwrap_or_else(|| {
            warn!("uid_should_umount: KernelSU did not answer");
            false
        }),
        None => false,
    }
}

pub fn uid_is_manager(uid: i32) -> bool {
    let appid = (uid as u32) % PER_USER_RANGE;
    match detected().map(|d| d.channel) {
        Some(Channel::Driver(fd)) => {
            let mut cmd = ManagerAppIdCmd::default();
            if ioctl(fd, KSU_IOCTL_GET_MANAGER_APPID, &mut cmd) {
                return cmd.appid != 0 && cmd.appid % PER_USER_RANGE == appid;
            }
            manager_by_path(uid)
        }
        Some(Channel::Prctl) => {
            let mut manager_uid: u32 = 0;
            let mut handled: u32 = 0;
            // SAFETY: both pointers are valid for the duration of the call.
            unsafe {
                libc::prctl(
                    KERNEL_SU_OPTION,
                    CMD_GET_MANAGER_UID,
                    &mut manager_uid as *mut u32 as usize,
                    0usize,
                    &mut handled as *mut u32 as usize,
                )
            };
            if handled == KERNEL_SU_OPTION as u32 {
                return manager_uid % PER_USER_RANGE == appid;
            }
            manager_by_path(uid)
        }
        None => false,
    }
}

/// Fallback when the kernel cannot tell us: the managers' data folders are owned by their uid.
fn manager_by_path(uid: i32) -> bool {
    const MANAGERS: &[&str] = &[
        "/data/user_de/0/me.weishu.kernelsu",
        "/data/user_de/0/com.rifsxd.ksunext",
    ];
    MANAGERS.iter().any(|path| {
        rustix::fs::stat(*path)
            .map(|s| s.st_uid % PER_USER_RANGE == (uid as u32) % PER_USER_RANGE)
            .unwrap_or(false)
    })
}

/// KernelSU's in-kernel per-app module unmount: (supported, enabled). None if we can't ask
/// (prctl KernelSU, no root, or the feature ioctl is absent on this build).
pub fn kernel_umount_state() -> Option<(bool, bool)> {
    match detected().map(|d| d.channel) {
        Some(Channel::Driver(fd)) => {
            let mut cmd = GetFeatureCmd { feature_id: KSU_FEATURE_KERNEL_UMOUNT, ..Default::default() };
            if ioctl(fd, KSU_IOCTL_GET_FEATURE, &mut cmd) {
                let supported = cmd.supported & KSU_FEATURE_FLAG_SUPPORTED != 0;
                return Some((supported, supported && cmd.value != 0));
            }
            None
        }
        _ => None,
    }
}

/// Turn KernelSU's own kernel_umount on or off, so Akar can own unmounting without racing it.
/// Returns true on success; only modern (driver) KernelSU supports it. Kept for the roadmap
/// take-over mode; today the WebUI greys the toggle out instead.
#[allow(dead_code)]
pub fn set_kernel_umount(enabled: bool) -> bool {
    match detected().map(|d| d.channel) {
        Some(Channel::Driver(fd)) => {
            let mut cmd = SetFeatureCmd { feature_id: KSU_FEATURE_KERNEL_UMOUNT, value: enabled as u64 };
            ioctl(fd, KSU_IOCTL_SET_FEATURE, &mut cmd)
        }
        _ => false,
    }
}
