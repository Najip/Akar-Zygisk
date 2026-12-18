//! Who, if anyone, already hides module mounts from denylisted apps.
//!
//! Akar must not unmount the same app twice over, so the WebUI greys out its own
//! unmount switch whenever SUSFS or KernelSU's in-kernel umount is already doing it.

use crate::root_impl;
use std::path::Path;
use std::process::Command;

const SUSFS_TOOLS: &[&str] = &[
    "/data/adb/ksu/bin/ksu_susfs",
    "/data/adb/ap/bin/ksu_susfs",
    "/data/adb/magisk/ksu_susfs",
    "ksu_susfs",
];

/// What owns denylist unmounting on this device, for the status report and the WebUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UmountOwner {
    /// SUSFS is installed; it hides mounts its own way.
    Susfs,
    /// KernelSU's in-kernel per-app module umount is enabled.
    KernelKsu,
    /// Nothing else — Akar may own it if the user turns it on.
    None,
}

impl UmountOwner {
    pub fn as_str(self) -> &'static str {
        match self {
            UmountOwner::Susfs => "susfs",
            UmountOwner::KernelKsu => "ksu",
            UmountOwner::None => "none",
        }
    }
}

/// Best-effort SUSFS detection: its userspace tool, or a module that bundles it.
pub fn susfs_present() -> bool {
    if SUSFS_TOOLS.iter().any(|p| p.starts_with('/') && Path::new(p).exists()) {
        return true;
    }
    // A SUSFS module dropped under /data/adb/modules (e.g. susfs4ksu).
    if let Ok(dir) = std::fs::read_dir("/data/adb/modules") {
        for entry in dir.flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name.contains("susfs") {
                return true;
            }
        }
    }
    false
}

/// Who currently owns unmounting. SUSFS wins if present; otherwise KernelSU's kernel_umount
/// if it is on; otherwise nobody.
pub fn umount_owner() -> UmountOwner {
    if susfs_present() {
        return UmountOwner::Susfs;
    }
    if *root_impl::get_impl() == root_impl::RootImpl::KernelSU {
        if let Some((_supported, enabled)) = root_impl::kernel_umount_state() {
            if enabled {
                return UmountOwner::KernelKsu;
            }
        }
    }
    UmountOwner::None
}

/// SUSFS version string if its tool answers, e.g. "v1.5.9"; empty when present but silent.
pub fn susfs_version() -> Option<String> {
    for tool in SUSFS_TOOLS {
        if tool.starts_with('/') && !Path::new(tool).exists() {
            continue;
        }
        let out = Command::new(tool).arg("show").arg("version").output().ok();
        if let Some(out) = out {
            if out.status.success() {
                let v = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return Some(v);
            }
        }
    }
    None
}
