//! A tiny stderr logger. `NF_LOG=debug` (or `trace`, `warn`, ...) sets the
//! level; the default is `info` for NotFinder's crates and `warn` for others.

use log::{Level, LevelFilter, Log, Metadata, Record};

struct Logger {
    level: LevelFilter,
}

impl Log for Logger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        let ours =
            metadata.target().starts_with("notfinder") || metadata.target().starts_with("nf_");
        let limit = if ours {
            self.level
        } else {
            self.level.min(LevelFilter::Warn)
        };
        metadata.level() <= limit
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let level = match record.level() {
            Level::Error => "ERROR",
            Level::Warn => "WARN ",
            Level::Info => "INFO ",
            Level::Debug => "DEBUG",
            Level::Trace => "TRACE",
        };
        let time = chrono::Local::now().format("%H:%M:%S%.3f");
        eprintln!("{time} {level} [{}] {}", record.target(), record.args());
    }

    fn flush(&self) {}
}

pub fn init() {
    let level = std::env::var("NF_LOG")
        .ok()
        .and_then(|v| v.parse::<LevelFilter>().ok())
        .unwrap_or(LevelFilter::Info);
    let logger = Box::leak(Box::new(Logger { level }));
    if log::set_logger(logger).is_ok() {
        log::set_max_level(level);
    }
}
