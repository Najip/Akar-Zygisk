//! Detection of Zygisk Next API modules.
//!
//! A ZN API module declares its libraries in `<module>/zn_modules.txt`, one per line:
//!
//! ```text
//! <target> [flags...] <library>     # target: zygote | zygote64 | name=<process> | path=<exe>
//! ```
//!
//! `companion` among the flags asks for a root companion. The library path is relative to
//! the module folder unless it starts with `/`.
//!
//! Akar currently detects and reports these modules; loading them needs the ZN API runtime
//! (see docs/roadmap.md).

use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct ZnModule {
    pub name: String,
    pub targets: Vec<String>,
    pub companion: bool,
    /// Absolute paths of this module's libraries whose target is zygote / zygote64.
    pub zygote_libs: Vec<String>,
}

fn parse(text: &str, module_dir: &Path) -> (Vec<String>, bool, Vec<String>) {
    let mut targets = Vec::new();
    let mut companion = false;
    let mut zygote_libs = Vec::new();
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 2 {
            continue;
        }
        let target = tokens[0];
        let lib = tokens[tokens.len() - 1];
        targets.push(target.to_string());
        if tokens[1..tokens.len() - 1].contains(&"companion") {
            companion = true;
        }
        // Library path is relative to the module folder unless it starts with '/'.
        if target == "zygote" || target == "zygote64" {
            let abs = if lib.starts_with('/') {
                std::path::PathBuf::from(lib)
            } else {
                module_dir.join(lib)
            };
            zygote_libs.push(abs.to_string_lossy().into_owned());
        }
    }
    (targets, companion, zygote_libs)
}

/// Enabled modules (no `disable` / `remove` marker) that ship a `zn_modules.txt`.
pub fn scan(modules_dir: &str) -> Vec<ZnModule> {
    let mut found = Vec::new();
    let Ok(dir) = fs::read_dir(modules_dir) else {
        return found;
    };
    for entry in dir.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || !path.is_dir() || is_off(&path) {
            continue;
        }
        if let Ok(text) = fs::read_to_string(path.join("zn_modules.txt")) {
            let (targets, companion, zygote_libs) = parse(&text, &path);
            if !targets.is_empty() {
                found.push(ZnModule { name, targets, companion, zygote_libs });
            }
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

fn is_off(dir: &Path) -> bool {
    dir.join("disable").exists() || dir.join("remove").exists()
}

