use super::{icons, theme::metrics, widgets};
use crate::{
    app::AgentAddState,
    domain::{
        directory::DirectoryEntry,
        locale::{Locale, Text},
    },
};
use eframe::egui::{self, Color32, FontId, Sense, Stroke};

const CHECK_SIZE: f32 = 16.0;
const CHECK_GAP: f32 = 4.0;

/// 三种状态在一个主题内共享的文字、边框与勾号颜色。
struct Colors {
    unavailable: Color32,
    available: Color32,
    added: Color32,
    border: Color32,
    hover_border: Color32,
    hover_fill: Color32,
    added_fill: Color32,
    check: Color32,
}

impl Colors {
    /// 获取当前主题的状态颜色。`dark` 表示深色外观。
    fn new(dark: bool) -> Self {
        let palette = super::theme::Palette::new(dark);
        Self {
            unavailable: palette.muted,
            available: palette.text,
            added: palette.accent,
            border: palette.border,
            hover_border: palette.accent,
            hover_fill: palette.inset,
            added_fill: palette.accent_soft,
            check: palette.accent,
        }
    }
}

/// 预留名称和勾号的宽度。`ui` 提供字体度量，`name` 为 agent 名称。
pub(super) fn width(ui: &egui::Ui, name: &str) -> f32 {
    (widgets::button_width(ui, name) + CHECK_SIZE + CHECK_GAP).clamp(48.0, 154.0)
}

/// 绘制单项或批量添加按钮。`ui` 为容器，`agent` 为目标，`width` 为行内宽度，`state` 为状态，`locale` 为语言。
pub(super) fn show(
    ui: &mut egui::Ui,
    agent: &DirectoryEntry,
    width: f32,
    state: AgentAddState,
    locale: Locale,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, metrics::CONTROL_HEIGHT), Sense::click());
    let colors = Colors::new(ui.visuals().dark_mode);
    let focused = response.has_focus();
    let hovered = response.hovered() || response.is_pointer_button_down_on();
    let checked = matches!(state, AgentAddState::Added);
    let (text_color, cursor) = match state {
        AgentAddState::Ready | AgentAddState::Mixed => {
            if hovered {
                ui.painter()
                    .rect_filled(rect, metrics::RADIUS, colors.hover_fill);
            }
            let border = if hovered {
                colors.hover_border
            } else {
                colors.border
            };
            ui.painter().rect_stroke(
                rect,
                metrics::RADIUS,
                Stroke::new(1.0_f32, border),
                egui::StrokeKind::Inside,
            );
            (colors.available, egui::CursorIcon::PointingHand)
        }
        AgentAddState::Added => {
            ui.painter().rect(
                rect,
                metrics::RADIUS,
                colors.added_fill,
                Stroke::new(1.0_f32, colors.border),
                egui::StrokeKind::Inside,
            );
            (colors.added, egui::CursorIcon::PointingHand)
        }
        _ => (colors.unavailable, egui::CursorIcon::NotAllowed),
    };
    if focused {
        ui.painter().rect_stroke(
            rect.expand(1.0),
            metrics::RADIUS,
            Stroke::new(1.5_f32, colors.check),
            egui::StrokeKind::Outside,
        );
    }
    let icon_space = if checked { CHECK_SIZE + CHECK_GAP } else { 0.0 };
    let mut job = egui::text::LayoutJob::simple(
        agent.name.clone(),
        FontId::proportional(metrics::SMALL),
        text_color,
        (width - 2.0 * ui.spacing().button_padding.x - icon_space).max(1.0),
    );
    job.wrap.max_rows = 1;
    let name = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let left = rect.center().x - (name.size().x + icon_space) * 0.5;
    if checked {
        icons::paint(
            ui.painter(),
            egui::pos2(left + CHECK_SIZE * 0.5, rect.center().y),
            "check",
            CHECK_SIZE,
            colors.check,
        );
    }
    ui.painter().galley(
        egui::pos2(left + icon_space, rect.center().y - name.size().y * 0.5),
        name,
        text_color,
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Button,
            ui.is_enabled(),
            checked,
            &agent.name,
        )
    });
    response.on_hover_cursor(cursor).on_hover_ui(|ui| {
        if matches!(state, AgentAddState::Mixed) {
            ui.label(&agent.name);
        } else {
            ui.label(format!(
                "{}{}",
                locale.text(if checked {
                    Text::RemoveSkillFromAgent
                } else {
                    Text::AddSkillToAgent
                }),
                agent.name
            ));
        }
        if let Some(reason) = state.reason() {
            ui.label(locale.text(reason));
        }
        ui.weak(&agent.path);
    })
}
