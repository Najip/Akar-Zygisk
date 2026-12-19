use crate::constants::{DaemonSocketAction, ProcessFlags};
use crate::utils::{check_unix_socket, LateInit, UnixStreamExt};
use crate::{constants, env_detect, logfile, lp_select, root_impl, settings, utils, zn};
use anyhow::{bail, Result};
use log::{debug, error, info, trace, warn};
use passfd::FdPassingExt;
use rustix::fs::{fcntl_setfd, FdFlags};
use std::fs;
use std::io::Error;
use std::ops::Deref;
use std::os::fd::{AsFd, OwnedFd, RawFd};
use std::os::unix::process::CommandExt;
use std::os::unix::{
    net::{UnixListener, UnixStream},
    prelude::AsRawFd,
};
use std::path::PathBuf;
use std::process::{exit, Command};
use std::sync::{Arc, Mutex};
use std::thread;

struct Module {
    name: String,
    lib_fd: OwnedFd,
    companion: Mutex<Option<Option<UnixStream>>>,
}

struct Context {
    modules: Vec<Module>,
    zn_modules: Vec<zn::ZnModule>,
}

static TMP_PATH: LateInit<String> = LateInit::new();
static CONTROLLER_SOCKET: LateInit<String> = LateInit::new();
static PATH_CP_NAME: LateInit<String> = LateInit::new();

// Append one boot-stage line to the persistent trace (best-effort). The timestamp is seconds
// since boot, so the last line before a bootloop shows how far boot got.
pub fn boot_trace(msg: &str) {
    use std::io::Write;
    let up = std::fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next().map(str::to_string))
        .unwrap_or_else(|| "?".into());
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(constants::BOOT_TRACE_FILE)
    {
        let _ = writeln!(f, "[{up:>8}] {msg}");
    }
}

pub fn main() -> Result<()> {
    info!("Welcome to Akar Zygisk ({}) !", constants::ZKSU_VERSION);
    boot_trace("daemon: start");

    TMP_PATH.init(std::env::var("TMP_PATH")?);
    CONTROLLER_SOCKET.init(format!("{}/init_monitor", TMP_PATH.deref()));
    PATH_CP_NAME.init(format!(
        "{}/{}",
        TMP_PATH.deref(),
        lp_select!("/cp32.sock", "/cp64.sock")
    ));

    let arch = get_arch()?;
    debug!("Daemon architecture: {arch}");
    let modules = load_modules(arch)?;
    boot_trace(&format!("daemon: loaded {} modules", modules.len()));
    let zn_modules = zn::scan(constants::PATH_MODULES_DIR);
    for m in &zn_modules {
        info!(
            "  ZN API module `{}` found (targets: {}{}; {} zygote lib(s))",
            m.name,
            m.targets.join(" "),
            if m.companion { ", companion" } else { "" },
            m.zygote_libs.len()
        );
    }
    write_report(&modules, &zn_modules);

    {
        let mut msg = Vec::<u8>::new();
        let root_ok = matches!(
            root_impl::get_impl(),
            root_impl::RootImpl::KernelSU | root_impl::RootImpl::Magisk
        );
        let module_names: Vec<_> = modules.iter().map(|m| m.name.as_str()).collect();
        let mut info = format!(
            "{}, {} module{}{}{}",
            root_impl::describe(),
            modules.len(),
            if modules.len() == 1 { "" } else { "s" },
            if module_names.is_empty() { "" } else { ": " },
            module_names.join(", ")
        );
        if !zn_modules.is_empty() {
            info += &format!(", {} ZN API", zn_modules.len());
        }
        if root_ok {
            msg.extend_from_slice(&constants::DAEMON_SET_INFO.to_le_bytes());
        } else {
            // Modules are still served; root-dependent features (grants, unmount list) are off.
            error!("Root not usable: {}", root_impl::describe());
            msg.extend_from_slice(&constants::DAEMON_SET_ERROR_INFO.to_le_bytes());
            info = format!("root problem: {}", info);
        }
        msg.extend_from_slice(&(info.len() as u32 + 1).to_le_bytes());
        msg.extend_from_slice(info.as_bytes());
        msg.extend_from_slice(&[0u8]);
        if let Err(e) = utils::unix_datagram_sendto(&CONTROLLER_SOCKET, msg.as_slice()) {
            warn!("Failed to send daemon info to the monitor: {}", e);
        }
    }

    let context = Context { modules, zn_modules };
    let context = Arc::new(context);
    let listener = create_daemon_socket()?;
    boot_trace("daemon: ready, listening");
    for stream in listener.incoming() {
        let mut stream = stream?;
        let context = Arc::clone(&context);
        let action = stream.read_u8()?;
        let action = DaemonSocketAction::try_from(action)?;
        trace!("New daemon action {:?}", action);
        match action {
            DaemonSocketAction::PingHeartbeat => {
                let value = constants::ZYGOTE_INJECTED;
                utils::unix_datagram_sendto(&CONTROLLER_SOCKET, &value.to_le_bytes())?;
            }
            DaemonSocketAction::ZygoteRestart => {
                info!("Zygote restarted, clean up companions");
                for module in &context.modules {
                    let mut companion = module.companion.lock().unwrap();
                    companion.take();
                }
            }
            DaemonSocketAction::SystemServerStarted => {
                let value = constants::SYSTEM_SERVER_STARTED;
                utils::unix_datagram_sendto(&CONTROLLER_SOCKET, &value.to_le_bytes())?;
            }
            _ => {
                thread::spawn(move || {
                    if let Err(e) = handle_daemon_action(action, stream, &context) {
                        warn!("Error handling daemon action: {}\n{}", e, e.backtrace());
                    }
                });
            }
        }
    }

    Ok(())
}

/// What this daemon serves, for the WebUI: `/data/adb/akar-zygisk/modules64` (or `32`).
fn write_report(modules: &[Module], zn_modules: &[zn::ZnModule]) {
    let mut text = String::new();
    text += &format!("version={}\n", constants::ZKSU_VERSION);
    text += &format!("root={}\n", root_impl::describe());
    text += &format!(
        "root_ok={}\n",
        matches!(root_impl::get_impl(), root_impl::RootImpl::KernelSU | root_impl::RootImpl::Magisk) as u8
    );
    text += &format!("umount_owner={}\n", env_detect::umount_owner().as_str());
    if let Some(lkm) = root_impl::ksu_is_lkm() {
        text += &format!("ksu_mode={}\n", if lkm { "lkm" } else { "builtin" });
    }
    if env_detect::susfs_present() {
        text += "susfs=1\n";
        text += &format!("susfs_version={}\n", env_detect::susfs_version().unwrap_or_default());
    }
    for m in modules {
        text += &format!("zygisk={}\n", m.name);
    }
    for m in zn_modules {
        text += &format!("zn={}|{}|{}\n", m.name, m.targets.join(" "), m.companion as u8);
    }
    let path = format!("{}{}", constants::MODULES_REPORT_PREFIX, lp_select!("32", "64"));
    let _ = fs::create_dir_all(constants::DATA_DIR);
    if let Err(e) = fs::write(&path, text) {
        warn!("Failed to write {}: {}", path, e);
    }
}

fn get_arch() -> Result<&'static str> {
    let system_arch = utils::get_property("ro.product.cpu.abi")?;
    if system_arch.contains("arm") {
        return Ok(lp_select!("armeabi-v7a", "arm64-v8a"));
    }
    if system_arch.contains("x86") {
        return Ok(lp_select!("x86", "x86_64"));
    }
    bail!("Unsupported system architecture: {}", system_arch);
}

fn load_modules(arch: &str) -> Result<Vec<Module>> {
    let mut modules = Vec::new();
    let dir = match fs::read_dir(constants::PATH_MODULES_DIR) {
        Ok(dir) => dir,
        Err(e) => {
            warn!("Failed reading modules directory: {}", e);
            return Ok(modules);
        }
    };
    for entry in dir.into_iter() {
        let entry = entry?;
        let name = entry.file_name().into_string().unwrap();
        let so_path = entry.path().join(format!("zygisk/{arch}.so"));
        let disabled = entry.path().join("disable");
        if !so_path.exists() || disabled.exists() {
            continue;
        }
        info!("  Loading module `{name}`...");
        let lib_fd = match create_library_fd(&so_path) {
            Ok(fd) => fd,
            Err(e) => {
                warn!("  Failed to create memfd for `{name}`: {e}");
                continue;
            }
        };
        let companion = Mutex::new(None);
        let module = Module {
            name,
            lib_fd,
            companion,
        };
        modules.push(module);
    }

    Ok(modules)
}

fn create_library_fd(so_path: &PathBuf) -> Result<OwnedFd> {
    let opts = memfd::MemfdOptions::default().allow_sealing(true);
    let memfd = opts.create("jit-cache")?;
    let file = fs::File::open(so_path)?;
    let mut reader = std::io::BufReader::new(file);
    let mut writer = memfd.as_file();
    std::io::copy(&mut reader, &mut writer)?;

    // Seals keep the library from being changed after it is handed out. Some older or
    // custom kernels refuse them; the library still works without, so only warn.
    let mut seals = memfd::SealsHashSet::new();
    seals.insert(memfd::FileSeal::SealShrink);
    seals.insert(memfd::FileSeal::SealGrow);
    seals.insert(memfd::FileSeal::SealWrite);
    seals.insert(memfd::FileSeal::SealSeal);
    if let Err(e) = memfd.add_seals(&seals) {
        warn!("  Could not seal {}: {}", so_path.display(), e);
    }

    Ok(OwnedFd::from(memfd.into_file()))
}

fn create_daemon_socket() -> Result<UnixListener> {
    utils::set_socket_create_context("u:r:zygote:s0")?;
    let listener = utils::unix_listener_from_path(&PATH_CP_NAME)?;
    Ok(listener)
}

fn spawn_companion(name: &str, lib_fd: RawFd) -> Result<Option<UnixStream>> {
    let (mut daemon, companion) = UnixStream::pair()?;

    // FIXME: avoid getting self path from arg0
    let process = std::env::args().next().unwrap();
    let nice_name = process.split('/').last().unwrap();

    unsafe {
        let pid = libc::fork();
        if pid < 0 {
            bail!(Error::last_os_error());
        } else if pid > 0 {
            drop(companion);
            let mut status: libc::c_int = 0;
            libc::waitpid(pid, &mut status, 0);
            if libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0 {
                daemon.write_string(name)?;
                daemon.send_fd(lib_fd)?;
                return match daemon.read_u8()? {
                    0 => Ok(None),
                    1 => Ok(Some(daemon)),
                    _ => bail!("Invalid companion response"),
                };
            } else {
                bail!("exited with status {}", status);
            }
        } else {
            // Remove FD_CLOEXEC flag
            fcntl_setfd(companion.as_fd(), FdFlags::empty())?;
        }
    }

    Command::new(&process)
        .arg0(format!("{}-{}", nice_name, name))
        .arg("companion")
        .arg(format!("{}", companion.as_raw_fd()))
        .spawn()?;
    exit(0)
}

fn handle_daemon_action(
    action: DaemonSocketAction,
    mut stream: UnixStream,
    context: &Context,
) -> Result<()> {
    match action {
        DaemonSocketAction::RequestLogcatFd => loop {
            let level = match stream.read_u8() {
                Ok(level) => level,
                Err(_) => break,
            };
            let tag = stream.read_string()?;
            let message = stream.read_string()?;
            utils::log_raw(level as i32, &tag, &message)?;
            logfile::append_raw(level as i32, &tag, &message);
        },
        DaemonSocketAction::GetProcessFlags => {
            let uid = stream.read_u32()? as i32;
            let mut flags = ProcessFlags::empty();
            if root_impl::uid_is_manager(uid) {
                flags |= ProcessFlags::PROCESS_IS_MANAGER;
            } else {
                if root_impl::uid_granted_root(uid) {
                    flags |= ProcessFlags::PROCESS_GRANTED_ROOT;
                }
                if root_impl::uid_should_umount(uid) {
                    flags |= ProcessFlags::PROCESS_ON_DENYLIST;
                }
            }
            match root_impl::get_impl() {
                root_impl::RootImpl::KernelSU => flags |= ProcessFlags::PROCESS_ROOT_IS_KSU,
                root_impl::RootImpl::Magisk => flags |= ProcessFlags::PROCESS_ROOT_IS_MAGISK,
                // No usable root: no root flags, modules still load.
                _ => {}
            }
            trace!(
                "Uid {} granted root: {}",
                uid,
                flags.contains(ProcessFlags::PROCESS_GRANTED_ROOT)
            );
            trace!(
                "Uid {} on denylist: {}",
                uid,
                flags.contains(ProcessFlags::PROCESS_ON_DENYLIST)
            );
            stream.write_u32(flags.bits())?;
        }
        DaemonSocketAction::ReadModules => {
            stream.write_usize(context.modules.len())?;
            for module in context.modules.iter() {
                stream.write_string(&module.name)?;
                stream.send_fd(module.lib_fd.as_raw_fd())?;
            }
        }
        DaemonSocketAction::ReadZnModules => {
            // Open every zygote-target ZN module library and hand its fd to the loader,
            // mirroring ReadModules. The injector loads it with CSOLoader via /proc/self/fd.
            let mut items: Vec<(&str, fs::File, bool)> = Vec::new();
            for m in context.zn_modules.iter() {
                for lib in m.zygote_libs.iter() {
                    match fs::File::open(lib) {
                        Ok(f) => items.push((m.name.as_str(), f, m.companion)),
                        Err(e) => warn!("ZN: cannot open lib {} for `{}`: {}", lib, m.name, e),
                    }
                }
            }
            stream.write_usize(items.len())?;
            for (name, file, companion) in &items {
                stream.write_string(name)?;
                stream.send_fd(file.as_raw_fd())?;
                stream.write_u8(*companion as u8)?;
            }
        }
        DaemonSocketAction::RequestCompanionSocket => {
            let index = stream.read_usize()?;
            let Some(module) = context.modules.get(index) else {
                stream.write_u8(0)?;
                bail!("companion request for unknown module index {index}");
            };
            let mut companion = module.companion.lock().unwrap();
            if let Some(Some(sock)) = companion.as_ref() {
                if !check_unix_socket(sock, false) {
                    error!("Poll companion for module `{}` crashed", module.name);
                    companion.take();
                }
            }
            if companion.is_none() {
                match spawn_companion(&module.name, module.lib_fd.as_raw_fd()) {
                    Ok(c) => {
                        if c.is_some() {
                            trace!("  Spawned companion for `{}`", module.name);
                        } else {
                            trace!(
                                "  No companion spawned for `{}` because it has not entry",
                                module.name
                            );
                        }
                        *companion = Some(c);
                    }
                    Err(e) => {
                        warn!("  Failed to spawn companion for `{}`: {}", module.name, e);
                    }
                };
            }
            match companion.as_ref() {
                Some(Some(sock)) => {
                    if let Err(e) = sock.send_fd(stream.as_raw_fd()) {
                        error!(
                            "Failed to send companion fd socket of module `{}`: {}",
                            module.name, e
                        );
                        stream.write_u8(0)?;
                    }
                    // Ok: Send by companion
                }
                _ => {
                    stream.write_u8(0)?;
                }
            }
        }
        DaemonSocketAction::GetModuleDir => {
            let index = stream.read_usize()?;
            let Some(module) = context.modules.get(index) else {
                bail!("module dir request for unknown module index {index}");
            };
            let dir = format!("{}/{}", constants::PATH_MODULES_DIR, module.name);
            let dir = fs::File::open(dir)?;
            stream.send_fd(dir.as_raw_fd())?;
        }
        DaemonSocketAction::GetSettings => {
            let mut flags = settings::flags();
            // Never run our own unmount when SUSFS or KernelSU's kernel_umount already owns it.
            if env_detect::umount_owner() != env_detect::UmountOwner::None {
                flags.remove(crate::constants::SettingFlags::MODULE_UMOUNT);
            }
            stream.write_u32(flags.bits())?;
        }
        DaemonSocketAction::WriteBootTrace => {
            let msg = stream.read_string()?;
            boot_trace(&msg);
        }
        _ => {}
    }
    Ok(())
}
