use super::{
    icons,
    theme::{self, Palette, metrics},
    widgets,
};
use crate::domain::locale::{Locale, Text};
use eframe::egui::{self, RichText};

/// 绘制工作区左侧索引并为正文留出余宽。`ui` 为工作区，`id` 为面板标识，`width` 为宽度，`body` 绘制索引项。
pub(super) fn index_pane<R>(
    ui: &mut egui::Ui,
    id: &str,
    width: f32,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let p = Palette::of(ui);
    let frame = egui::Frame::new()
        .fill(p.surface)
        .stroke(egui::Stroke::new(1.0_f32, p.border))
        .corner_radius(metrics::RADIUS)
        .inner_margin(metrics::CARD_PADDING)
        .outer_margin(egui::Margin {
            right: metrics::CARD_PADDING,
            ..Default::default()
        });
    egui::SidePanel::left(ui.make_persistent_id(id))
        .exact_width(width)
        .resizable(false)
        .show_separator_line(false)
        .frame(frame)
        .show_inside(ui, |ui| {
            ui.set_width((width - frame.total_margin().sum().x).max(1.0));
            body(ui)
        })
        .inner
}

/// 绘制页面标题和右对齐的主操作。`ui` 为页面，`title` 为标题，`actions` 绘制工具。
pub(super) fn page_header(ui: &mut egui::Ui, title: &str, actions: impl FnOnce(&mut egui::Ui)) {
    egui::Sides::new().height(40.0).shrink_left().show(
        ui,
        |ui| {
            ui.add(
                egui::Label::new(RichText::new(title).font(theme::display(metrics::PAGE_TITLE)))
                    .truncate(),
            );
        },
        actions,
    );
    ui.add_space(14.0);
}

/// 在空状态下提供继续操作的入口。`ui` 为内容区，`label` 为操作名称。
pub(super) fn empty_action(ui: &mut egui::Ui, label: &str) -> bool {
    ui.vertical_centered(|ui| widgets::primary(ui, label).clicked())
        .inner
}

/// 绘制支持快捷键和清空的搜索框。`ui` 为工具栏，`query` 为查询文字，`hint` 为提示，`width` 为总宽，`locale` 为语言，`shortcuts` 指示是否接收页面快捷键。
pub(super) fn search(
    ui: &mut egui::Ui,
    query: &mut String,
    hint: &str,
    width: f32,
    locale: Locale,
    shortcuts: bool,
) -> bool {
    let id = ui.make_persistent_id("search_input");
    let find = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::F);
    let active = shortcuts && !egui::Popup::is_any_open(ui.ctx());
    if active && ui.input_mut(|input| input.consume_shortcut(&find)) {
        ui.memory_mut(|memory| memory.request_focus(id));
    }
    let was_focused = ui.memory(|memory| {
        memory.has_focus(id) || (memory.focused().is_none() && memory.had_focus_last_frame(id))
    });
    let mut cleared = active
        && was_focused
        && !query.is_empty()
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    if cleared {
        query.clear();
        ui.memory_mut(|memory| memory.request_focus(id));
    }
    let focused = ui.memory(|memory| memory.has_focus(id));
    let palette = Palette::of(ui);
    let frame = egui::Frame::new()
        .fill(palette.surface)
        .corner_radius(metrics::RADIUS)
        .inner_margin(egui::Margin::symmetric(8, 2))
        .stroke(egui::Stroke::new(
            if focused { 1.5_f32 } else { 1.0_f32 },
            if focused {
                palette.accent
            } else {
                palette.border
            },
        ));
    let inside = (width - frame.total_margin().sum().x).max(64.0);
    frame
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(inside, metrics::CONTROL_HEIGHT - 6.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let (rect, _) =
                        ui.allocate_exact_size(egui::Vec2::splat(24.0), egui::Sense::hover());
                    icons::paint(ui.painter(), rect.center(), "⌕", 24.0, palette.muted);
                    let shortcut = ui.ctx().format_shortcut(&find);
                    let show_key = query.is_empty() && !focused && inside >= 220.0;
                    let suffix = if show_key { 42.0 } else { 24.0 };
                    let edit_width = (inside - 24.0 - suffix - 8.0).max(10.0);
                    let edit = ui
                        .add(
                            egui::TextEdit::singleline(query)
                                .id(id)
                                .frame(false)
                                .margin(egui::Margin::ZERO)
                                .hint_text(hint)
                                .desired_width(edit_width),
                        )
                        .on_hover_text(&shortcut);
                    if edit.gained_focus() {
                        log::debug!("Search field focused");
                    }
                    if show_key {
                        ui.label(
                            RichText::new(shortcut)
                                .monospace()
                                .size(10.0)
                                .color(palette.muted),
                        );
                    }
                    if !query.is_empty()
                        && widgets::icon_button(ui, "close", locale.text(Text::ClearSearch))
                            .clicked()
                    {
                        query.clear();
                        edit.request_focus();
                        cleared = true;
                    }
                    edit.changed() || cleared
                },
            )
            .inner
        })
        .inner
}
