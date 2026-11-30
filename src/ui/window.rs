use eframe::egui;

pub const DEFAULT_SIZE: [f32; 2] = [1180.0, 680.0];
pub const MIN_SIZE: [f32; 2] = [920.0, 600.0];

/// 按完整窗口尺寸居中。`context` 为窗口状态和命令上下文。
pub fn center(context: &egui::Context) -> bool {
    let bounds = context.input(|input| {
        input
            .viewport()
            .monitor_size
            .zip(input.viewport().outer_rect)
    });
    let Some((monitor, window)) = bounds else {
        return false;
    };
    let position = egui::pos2(
        ((monitor.x - window.width()) / 2.0).max(0.0),
        ((monitor.y - window.height()) / 2.0).max(0.0),
    );
    context.send_viewport_cmd(egui::ViewportCommand::OuterPosition(position));
    true
}

/// 创建居中启动的原生窗口配置。
pub fn options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(crate::domain::APP_NAME)
            .with_icon(super::brand::icon())
            .with_decorations(false)
            .with_inner_size(DEFAULT_SIZE)
            .with_min_inner_size(MIN_SIZE),
        centered: true,
        persist_window: false,
        ..Default::default()
    }
}
