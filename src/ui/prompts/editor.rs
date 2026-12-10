//! 文件导航、提示词表单与正文编辑区。

use crate::{
    app::{PromptLibrary, PromptRoute, SkillsCeoApp},
    domain::locale::{Locale, Text},
    ui::{
        chrome,
        theme::{Palette, metrics},
        widgets,
    },
};
use eframe::egui;

/// 标签栏触发的文档操作。
enum EditorAction {
    Copy,
    Duplicate,
    OpenFolder,
    Save,
    Back,
}

/// 绘制共用的新建与编辑工作区。`app` 提供当前草稿，`ui` 为页面。
pub(super) fn show(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    let Some(editor) = app.prompts.editor.as_ref() else {
        return;
    };
    let locale = app.preferences.locale;
    let mut action = None;
    let saved = editor.original.is_some();
    let title = if saved {
        Text::EditPrompt
    } else if editor.is_template {
        Text::NewTemplate
    } else {
        Text::NewPrompt
    };
    let name_error = editor.name_error();
    chrome::page_header(ui, locale.text(title), |ui| {
        action = tools(ui, locale, saved, name_error);
    });
    let index_width = (ui.available_width() * 0.21).clamp(180.0, 240.0);
    let mut next = chrome::index_pane(ui, "prompt_index", index_width, |ui| {
        super::files::sidebar(app, ui)
    });
    let active = app.dialog.is_none();
    let body_id = ui.make_persistent_id(("prompt_body", app.prompts.edit_session));
    ui.push_id(app.prompts.edit_session, |ui| {
        widgets::card(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let editor = app.prompts.editor.as_mut().unwrap();
            super::form::fields(ui, editor, locale, active, body_id);
            ui.separator();
            let mut marked = editor.is_template;
            let (label, (load, changed)) = egui::Sides::new().shrink_left().show(
                ui,
                |ui| ui.strong(locale.text(Text::PromptContent)),
                |ui| {
                    if widgets::icon_button(ui, "copy", locale.text(Text::CopyPromptBody)).clicked()
                    {
                        action = Some(EditorAction::Copy);
                    }
                    let changed = ui
                        .checkbox(&mut marked, locale.text(Text::SetAsTemplate))
                        .changed();
                    let load = super::files::template_picker(app, ui);
                    (load, changed)
                },
            );
            if load.is_some() {
                next = load;
            }
            if changed && let Err(error) = app.prompts.set_template(marked) {
                app.notify(app.prompt_error(&error), true);
            }
            let Some(editor) = &mut app.prompts.editor else {
                return;
            };
            text_area(
                ui,
                &mut editor.body,
                locale.text(Text::PromptBody),
                body_id,
                label.id,
            );
            status(ui, locale, &app.prompts);
        });
    });
    let shortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
    if ui.is_enabled()
        && app.dialog.is_none()
        && !egui::Popup::is_any_open(ui.ctx())
        && ui.input_mut(|i| i.consume_shortcut(&shortcut))
    {
        action = Some(EditorAction::Save);
    }
    match action {
        Some(EditorAction::Copy) => app.copy_prompt_draft(ui.ctx()),
        Some(EditorAction::Duplicate) => app.duplicate_prompt(),
        Some(EditorAction::OpenFolder) => app.open_prompt_folder(),
        Some(EditorAction::Save) => app.save_prompt(None, ui.ctx()),
        Some(EditorAction::Back) => next = Some(PromptRoute::Browse),
        None => {}
    }
    if let Some(route) = next {
        app.navigate_prompt(route, ui.ctx());
    }
}

/// 绘制保存、返回和文件操作。`ui` 为页头，`locale` 为语言，`saved` 表示已有原文件，`name_error` 为名称校验结果。
fn tools(
    ui: &mut egui::Ui,
    locale: Locale,
    saved: bool,
    name_error: Option<Text>,
) -> Option<EditorAction> {
    let mut action = None;
    let shortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
    if ui
        .add_enabled_ui(name_error.is_none(), |ui| {
            widgets::primary(ui, locale.text(Text::Save))
        })
        .inner
        .on_disabled_hover_text(name_error.map_or("", |key| locale.text(key)))
        .on_hover_text(ui.ctx().format_shortcut(&shortcut))
        .clicked()
    {
        action = Some(EditorAction::Save);
    }
    if ui.button(locale.text(Text::BackToPrompts)).clicked() {
        action = Some(EditorAction::Back);
    }
    let more = widgets::icon_button(ui, "more", locale.text(Text::MoreActions));
    egui::Popup::menu(&more).show(|ui| {
        ui.set_min_width(150.0);
        if ui.button(locale.text(Text::DuplicatePrompt)).clicked() {
            action = Some(EditorAction::Duplicate);
        }
        if ui
            .add_enabled(
                saved,
                egui::Button::new(locale.text(Text::OpenPromptFolder)),
            )
            .clicked()
        {
            action = Some(EditorAction::OpenFolder);
        }
    });
    action
}

/// 显示字数、行数和保存状态。`ui` 为状态栏，`locale` 为语言，`library` 提供草稿和文件快照。
fn status(ui: &mut egui::Ui, locale: Locale, library: &PromptLibrary) {
    let Some(editor) = &library.editor else {
        return;
    };
    let palette = Palette::of(ui);
    let stats = locale.prompt_stats(
        editor.body.chars().count(),
        editor.body.bytes().filter(|&b| b == b'\n').count() + 1,
    );
    let (state, color) = if library.dirty() {
        (Text::PromptUnsaved, palette.warning)
    } else if editor.original.is_some() {
        (Text::PromptSaved, palette.muted)
    } else {
        (Text::PromptNewDraft, palette.muted)
    };
    egui::Sides::new().shrink_left().show(
        ui,
        |ui| {
            ui.label(egui::RichText::new(stats).small().color(palette.muted));
        },
        |ui| {
            ui.label(egui::RichText::new(locale.text(state)).small().color(color));
        },
    );
}

/// 绘制纯文本输入。`ui` 为正文区域，`body` 为草稿，`hint` 为空文档提示，`id` 为控件标识，`label` 为标签标识。
fn text_area(ui: &mut egui::Ui, body: &mut String, hint: &str, id: egui::Id, label: egui::Id) {
    let height =
        (ui.available_height() - metrics::CONTROL_HEIGHT - ui.spacing().item_spacing.y).max(72.0);
    let area = egui::ScrollArea::vertical()
        .id_salt("text_scroll")
        .max_height(height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(body)
                    .id(id)
                    .frame(false)
                    .hint_text(hint)
                    .desired_width(f32::INFINITY)
                    .desired_rows(1)
                    .min_size(egui::vec2(0.0, height))
                    .margin(egui::Margin::same(metrics::CARD_PADDING)),
            )
            .labelled_by(label);
        });
    let palette = Palette::of(ui);
    let border = if ui.memory(|m| m.has_focus(id)) {
        palette.accent
    } else {
        palette.border
    };
    ui.painter().rect_stroke(
        area.inner_rect,
        metrics::RADIUS,
        egui::Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );
}
