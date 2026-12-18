//! User settings, stored as `key=value` lines in `/data/adb/akar-zygisk/config`.
//!
//! The WebUI writes the file; the daemon reads it on every request, so a change takes
//! effect for the next process that starts, without a reboot.
//!
//! Known keys:
//!   memory_type   = default | anonymous
//!   module_umount = default | on   (default = leave it to SUSFS / KernelSU)

use crate::constants::{SettingFlags, CONFIG_FILE};
use std::collections::BTreeMap;
use std::fs;

fn read_config() -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Ok(text) = fs::read_to_string(CONFIG_FILE) {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                map.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }
    map
}

pub fn flags() -> SettingFlags {
    let config = read_config();
    let mut flags = SettingFlags::empty();
    if config.get("memory_type").map(String::as_str) == Some("anonymous") {
        flags |= SettingFlags::ANONYMOUS_MEMORY;
    }
    if config.get("module_umount").map(String::as_str) == Some("on") {
        flags |= SettingFlags::MODULE_UMOUNT;
    }
    flags
}
