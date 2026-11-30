#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod domain;
mod infrastructure;
#[cfg(feature = "ui-preview")]
mod preview;
mod ui;

/// 启动原生窗口，返回图形后端或窗口创建错误。
fn main() -> eframe::Result {
    let _logger = infrastructure::logging::init();
    log::info!(
        "Starting SkillsCEO {} ({})",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::ARCH
    );
    let result = eframe::run_native(
        domain::APP_NAME,
        ui::window::options(),
        Box::new(|creation_context| Ok(Box::new(app::SkillsCeoApp::new(creation_context)?))),
    );
    match &result {
        Ok(()) => log::info!("SkillsCEO closed"),
        Err(error) => log::error!("Window or application initialization failed: {error}"),
    }
    result
}
