//! Logging to logcat and to a persistent, size-capped file.
//!
//! logcat loses early-boot lines quickly, so every line also goes to
//! `/data/adb/akar-zygisk/logs/<daemon>.log` (root only). When a file passes
//! `MAX_LOG_BYTES` it is renamed to `.old` and a new one starts, so at most two files
//! per daemon stay on disk. The WebUI exports them (redacted) to Download.

use crate::constants::{LOG_DIR, MAX_LOG_LEVEL};
use android_logger::{AndroidLogger, Config};
use log::{Level, LevelFilter, Log, Metadata, Record};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::sync::Mutex;
use std::sync::OnceLock;

const MAX_LOG_BYTES: u64 = 256 * 1024;

struct FileSink {
    path: String,
    file: Option<File>,
    written: u64,
}

impl FileSink {
    fn open(path: &str) -> FileSink {
        let _ = fs::create_dir_all(LOG_DIR);
        let _ = fs::set_permissions(LOG_DIR, fs::Permissions::from_mode(0o700));
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(path)
            .ok();
        let written = file
            .as_ref()
            .and_then(|f| f.metadata().ok())
            .map(|m| m.len())
            .unwrap_or(0);
        FileSink { path: path.to_string(), file, written }
    }

    fn write_line(&mut self, line: &str) {
        if self.written > MAX_LOG_BYTES {
            let _ = fs::rename(&self.path, format!("{}.old", self.path));
            *self = FileSink::open(&self.path);
        }
        if let Some(file) = self.file.as_mut() {
            if file.write_all(line.as_bytes()).is_ok() {
                self.written += line.len() as u64;
            }
        }
    }
}

struct TeeLogger {
    android: AndroidLogger,
    tag: String,
    sink: Mutex<FileSink>,
}

static SINK_FOR_RAW: OnceLock<&'static TeeLogger> = OnceLock::new();

fn level_char(level: Level) -> char {
    match level {
        Level::Error => 'E',
        Level::Warn => 'W',
        Level::Info => 'I',
        Level::Debug => 'D',
        Level::Trace => 'V',
    }
}

fn android_prio_char(prio: i32) -> char {
    match prio {
        2 => 'V',
        3 => 'D',
        4 => 'I',
        5 => 'W',
        6 => 'E',
        7 => 'F',
        _ => '?',
    }
}

/// "12-18 20:55:01.123" in local time.
fn timestamp() -> String {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: plain libc calls with valid out-pointers.
    unsafe {
        libc::clock_gettime(libc::CLOCK_REALTIME, &mut ts);
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&ts.tv_sec, &mut tm);
        format!(
            "{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
            tm.tm_mon + 1,
            tm.tm_mday,
            tm.tm_hour,
            tm.tm_min,
            tm.tm_sec,
            ts.tv_nsec / 1_000_000
        )
    }
}

impl TeeLogger {
    fn append(&self, level: char, tag: &str, msg: &str) {
        let line = format!(
            "{} {:>5} {} {}: {}\n",
            timestamp(),
            std::process::id(),
            level,
            tag,
            msg
        );
        if let Ok(mut sink) = self.sink.lock() {
            sink.write_line(&line);
        }
    }
}

impl Log for TeeLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= MAX_LOG_LEVEL
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        self.android.log(record);
        self.append(level_char(record.level()), &self.tag, &record.args().to_string());
    }

    fn flush(&self) {}
}

/// Start logging for this process. `name` is argv[0]'s file name, e.g. `zygiskd64` or
/// `zygiskd64-<module>` for a companion; companions share their daemon's file.
pub fn init(name: &str) {
    let file_stem = name.split('-').next().unwrap_or(name);
    let path = format!("{}/{}.log", LOG_DIR, file_stem);
    let logger: &'static TeeLogger = Box::leak(Box::new(TeeLogger {
        android: AndroidLogger::new(Config::default().with_max_level(MAX_LOG_LEVEL).with_tag(name)),
        tag: name.to_string(),
        sink: Mutex::new(FileSink::open(&path)),
    }));
    if log::set_logger(logger).is_ok() {
        log::set_max_level(MAX_LOG_LEVEL);
        let _ = SINK_FOR_RAW.set(logger);
    } else {
        // Someone set a logger first; keep logcat working at least.
        log::set_max_level(LevelFilter::Info);
    }
}

/// Lines that injected processes send to the daemon (they cannot write files themselves).
pub fn append_raw(prio: i32, tag: &str, msg: &str) {
    if let Some(logger) = SINK_FOR_RAW.get() {
        logger.append(android_prio_char(prio), tag, msg);
    }
}
