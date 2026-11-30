//! 正文占主栏，文件名标明当前草稿，文件列表辅助导航。保存为唯一主操作。
//! 间距与字号沿用 metrics，正文、辅助信息和选中状态分别使用 text、muted 和 accent。

use crate::{
    app::{Dialog, PromptRoute, SkillsCeoApp},
    domain::locale::Text,
    ui::{
        chrome,
        theme::{Palette, metrics},
        widgets,
    },
};
use eframe::egui;

/// 绘制共用的新建与编辑工作区。`app` 提供当前草稿，`ui` 为页面。
pub(super) fn show(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    let locale = app.preferences.locale;
    let title = app
        .prompts
        .original()
        .and_then(|file| file.path.file_name())
        .and_then(|name| name.to_str())
        .unwrap_or(locale.text(Text::UntitledPrompt))
        .to_owned();
    chrome::page_header(ui, &title, |ui| {
        let shortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
        let save = widgets::primary(ui, locale.text(Text::Save))
            .on_hover_text(ui.ctx().format_shortcut(&shortcut));
        if save.clicked()
            || (app.dialog.is_none()
                && !egui::Popup::is_any_open(ui.ctx())
                && ui.input_mut(|i| i.consume_shortcut(&shortcut)))
        {
            app.name_prompt(None);
        }
        if ui.button(locale.text(Text::BackToPrompts)).clicked() {
            app.navigate_prompt(PromptRoute::Browse, ui.ctx());
        }
    });
    if app.prompts.editor.is_none() {
        return;
    }
    let mut next = chrome::index_pane(ui, "prompt_index", 248.0, |ui| {
        super::files::sidebar(app, ui)
    });
    ui.push_id(app.prompts.edit_session, |ui| {
        let palette = Palette::of(ui);
        egui::Frame::new()
            .fill(palette.surface)
            .corner_radius(metrics::RADIUS)
            .inner_margin(metrics::GUTTER)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let (_, load) = egui::Sides::new().shrink_left().show(
                    ui,
                    |ui| {
                        widgets::card_title(ui, locale.text(Text::PromptContent));
                    },
                    |ui| super::files::template_picker(app, ui),
                );
                if load.is_some() {
                    next = load;
                }
                let Some(editor) = &mut app.prompts.editor else {
                    return;
                };
                ui.add_space(metrics::ROW_INSET.into());
                text_area(ui, &mut editor.body, locale.text(Text::PromptBody));
                ui.add_space(metrics::ROW_INSET.into());
                let mut marked = editor.is_template;
                let (changed, delete) = egui::Sides::new().shrink_left().show(
                    ui,
                    |ui| template_checkbox(ui, &mut marked, locale.text(Text::SetAsTemplate)),
                    |ui| {
                        app.prompts.original().is_some()
                            && ui
                                .add(
                                    egui::Button::new(locale.text(Text::Delete))
                                        .frame_when_inactive(false),
                                )
                                .clicked()
                    },
                );
                if changed && let Err(error) = app.prompts.set_template(marked) {
                    app.notify(app.prompt_error(&error), true);
                }
                if delete {
                    app.dialog = Some(Dialog::RemovePrompt);
                }
            });
    });
    if let Some(route) = next {
        app.navigate_prompt(route, ui.ctx());
    }
}

/// 绘制多行纯文本输入并为底部操作留出空间。`ui` 为正文区域，`body` 为草稿，`hint` 为空文档提示。
fn text_area(ui: &mut egui::Ui, body: &mut String, hint: &str) {
    let remaining = ui.available_height()
        - metrics::CONTROL_HEIGHT
        - f32::from(metrics::CARD_PADDING)
        - ui.spacing().item_spacing.y * 2.0;
    let height = remaining.max(72.0);
    egui::ScrollArea::vertical()
        .id_salt("text_scroll")
        .max_height(height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(body)
                    .id_salt("body")
                    .hint_text(hint)
                    .desired_width(f32::INFINITY)
                    .desired_rows(1)
                    .min_size(egui::vec2(0.0, height))
                    .margin(egui::Margin::same(metrics::CARD_PADDING)),
            );
        });
}

/// 绘制可勾选的文件属性。`ui` 为工具栏，`marked` 为模板标记，`label` 为属性名称。
fn template_checkbox(ui: &mut egui::Ui, marked: &mut bool, label: &str) -> bool {
    let palette = Palette::of(ui);
    ui.scope(|ui| {
        let states = &mut ui.visuals_mut().widgets;
        for state in [
            &mut states.inactive,
            &mut states.hovered,
            &mut states.active,
        ] {
            state.corner_radius = (metrics::RADIUS / 2).into();
            state.bg_stroke = egui::Stroke::new(1.0_f32, palette.muted);
            if *marked {
                state.bg_fill = palette.accent;
                state.fg_stroke.color = palette.on_accent;
            }
        }
        ui.checkbox(marked, egui::RichText::new(label).color(palette.text))
            .changed()
    })
    .inner
}
