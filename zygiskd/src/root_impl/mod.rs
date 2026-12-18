mod kernelsu;
mod magisk;

use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootImpl {
    None,
    TooOld,
    Multiple,
    KernelSU,
    Magisk,
}

static ROOT_IMPL: OnceLock<RootImpl> = OnceLock::new();

fn detect() -> RootImpl {
    let ksu_version = kernelsu::get_kernel_su();
    let magisk_version = magisk::get_magisk();

    match (ksu_version, magisk_version) {
        (None, None) => RootImpl::None,
        (Some(_), Some(_)) => RootImpl::Multiple,
        (Some(kernelsu::Version::Supported), None) => RootImpl::KernelSU,
        (Some(kernelsu::Version::TooOld), None) => RootImpl::TooOld,
        (None, Some(magisk::Version::Supported)) => RootImpl::Magisk,
        (None, Some(magisk::Version::TooOld)) => RootImpl::TooOld,
    }
}

pub fn setup() {
    ROOT_IMPL.get_or_init(detect);
}

pub fn get_impl() -> &'static RootImpl {
    ROOT_IMPL.get_or_init(detect)
}

/// One line for the status: which root, its version and how we reach it.
pub fn describe() -> String {
    match get_impl() {
        RootImpl::KernelSU => format!("KernelSU {}", kernelsu::describe()),
        RootImpl::Magisk => format!("Magisk {}", magisk::describe()),
        RootImpl::TooOld => {
            if kernelsu::get_kernel_su().is_some() {
                format!("KernelSU {} (too old)", kernelsu::describe())
            } else {
                format!("Magisk {} (too old)", magisk::describe())
            }
        }
        RootImpl::Multiple => "KernelSU and Magisk both present".to_string(),
        RootImpl::None => "no supported root found".to_string(),
    }
}

// The queries below answer "no" for an unsupported root instead of failing: a daemon that
// cannot see root must keep serving modules and report the problem, not abort.

pub fn uid_granted_root(uid: i32) -> bool {
    match get_impl() {
        RootImpl::KernelSU => kernelsu::uid_granted_root(uid),
        RootImpl::Magisk => magisk::uid_granted_root(uid),
        _ => false,
    }
}

pub fn uid_should_umount(uid: i32) -> bool {
    match get_impl() {
        RootImpl::KernelSU => kernelsu::uid_should_umount(uid),
        RootImpl::Magisk => magisk::uid_should_umount(uid),
        _ => false,
    }
}

pub fn uid_is_manager(uid: i32) -> bool {
    match get_impl() {
        RootImpl::KernelSU => kernelsu::uid_is_manager(uid),
        RootImpl::Magisk => magisk::uid_is_manager(uid),
        _ => false,
    }
}

/// KernelSU's in-kernel per-app umount: (supported, enabled). None for any other root.
pub fn kernel_umount_state() -> Option<(bool, bool)> {
    match get_impl() {
        RootImpl::KernelSU => kernelsu::kernel_umount_state(),
        _ => None,
    }
}

/// KernelSU integration mode: Some(true)=LKM, Some(false)=built-in, None=unknown/other root.
pub fn ksu_is_lkm() -> Option<bool> {
    match get_impl() {
        RootImpl::KernelSU => kernelsu::is_lkm(),
        _ => None,
    }
}
