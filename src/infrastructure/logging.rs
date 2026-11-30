use flexi_logger::{
    Cleanup, Criterion, Duplicate, FileSpec, FlexiLoggerError, LogSpecification, Logger,
    LoggerHandle, Naming,
};
use log::LevelFilter;
use std::{backtrace::Backtrace, panic};

/// 启用当前构建的滚动日志与 panic 记录，返回进程存续期间的日志句柄。
pub fn init() -> Option<LoggerHandle> {
    let level = if cfg!(debug_assertions) {
        LevelFilter::Debug
    } else {
        LevelFilter::Info
    };
    let spec = LogSpecification::builder()
        .default(LevelFilter::Warn)
        .module(env!("CARGO_CRATE_NAME"), level)
        .build();
    let handle = file_logger(&spec).or_else(|error| {
        eprintln!("Could not start file logging: {error}");
        Logger::with(spec).format(flexi_logger::with_thread).start()
    });
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        log::error!("{info}\n{}", Backtrace::force_capture());
        previous(info);
    }));
    handle.ok()
}

/// 将日志追加到数据目录并按大小轮转。 `spec` 为应用和依赖的级别过滤条件。
fn file_logger(spec: &LogSpecification) -> Result<LoggerHandle, FlexiLoggerError> {
    let files = FileSpec::default()
        .directory(super::paths::data_directory()?.join("logs"))
        .basename("skillsceo");
    Logger::with(spec.clone())
        .log_to_file(files)
        .format(flexi_logger::with_thread)
        .duplicate_to_stderr(if cfg!(debug_assertions) {
            Duplicate::Debug
        } else {
            Duplicate::None
        })
        .append()
        .rotate(
            Criterion::Size(2 * 1024 * 1024),
            Naming::Numbers,
            Cleanup::KeepLogFiles(3),
        )
        .start()
}
