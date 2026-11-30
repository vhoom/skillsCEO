use super::{icons, theme::Palette};
use crate::domain::locale::Locale;
use eframe::egui::{self, Stroke};

pub(super) const CONTROLS_WIDTH: f32 = 132.0;

/// 响应标题区域拖动和双击。`response` 为可拖动区域的交互状态。
pub(super) fn drag(response: egui::Response) {
    if response.double_clicked() {
        toggle_maximized(&response.ctx);
    } else if response.drag_started() {
        response
            .ctx
            .send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}

/// 切换最大化和还原。`context` 为当前窗口上下文。
fn toggle_maximized(context: &egui::Context) {
    let maximized = context.input(|input| input.viewport().maximized.unwrap_or(false));
    context.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
}

/// 绘制三个窗口操作。`ui` 为标题栏，`locale` 为提示文字语言。
pub(super) fn controls(ui: &mut egui::Ui, locale: Locale) {
    let maximized = ui.input(|input| input.viewport().maximized.unwrap_or(false));
    let labels = match locale {
        Locale::ZhCn => ["最小化", if maximized { "还原" } else { "最大化" }, "关闭"],
        Locale::EnUs => [
            "Minimize",
            if maximized { "Restore" } else { "Maximize" },
            "Close",
        ],
    };
    ui.spacing_mut().item_spacing.x = 0.0;
    if button(ui, "window_minimize", labels[0], false).clicked() {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }
    let symbol = if maximized {
        "window_restore"
    } else {
        "window_maximize"
    };
    if button(ui, symbol, labels[1], false).clicked() {
        toggle_maximized(ui.ctx());
    }
    if button(ui, "close", labels[2], true).clicked() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

/// 绘制窗口按钮。`ui` 为容器，`symbol` 为图标，`label` 为辅助名称，`close` 标记关闭操作。
fn button(ui: &mut egui::Ui, symbol: &str, label: &str, close: bool) -> egui::Response {
    let palette = Palette::of(ui);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(44.0, 60.0), egui::Sense::click());
    let hovered = response.hovered() || response.is_pointer_button_down_on();
    let color = if close && hovered {
        egui::Color32::WHITE
    } else {
        palette.muted
    };
    if hovered {
        let fill = if close {
            egui::Color32::from_rgb(196, 49, 57)
        } else {
            palette.inset
        };
        ui.painter().rect_filled(rect, 0, fill);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(3.0),
            4,
            Stroke::new(1.5_f32, palette.accent),
            egui::StrokeKind::Inside,
        );
    }
    icons::paint(ui.painter(), rect.center(), symbol, 16.0, color);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    response
        .on_hover_text(label)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}
