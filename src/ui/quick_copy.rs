use crate::domain::locale::{Locale, Text};
use eframe::egui;
use std::path::PathBuf;

/// 打开原生目录选择器。`frame` 为父窗口，`locale` 为标题语言。
pub(super) fn destination(frame: &eframe::Frame, locale: Locale) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_parent(frame)
        .set_title(locale.text(Text::CopyToFolder))
        .pick_folder()
}

/// 绘制快速复制按钮并返回选定目录。`ui` 为操作栏，`frame` 为父窗口，`locale` 为语言，`enabled` 表示可执行复制。
pub(super) fn button(
    ui: &mut egui::Ui,
    frame: &eframe::Frame,
    locale: Locale,
    enabled: bool,
) -> Option<PathBuf> {
    if ui
        .add_enabled(enabled, egui::Button::new(locale.text(Text::QuickCopy)))
        .on_hover_text(locale.text(Text::CopyToFolder))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        return destination(frame, locale);
    }
    None
}
