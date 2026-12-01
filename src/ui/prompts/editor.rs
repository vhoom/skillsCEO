//! 左侧资源管理器，右侧标签栏、正文和状态栏。

use crate::{
    app::{PromptRoute, SkillsCeoApp},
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
    if app.prompts.editor.is_none() {
        return;
    }
    let locale = app.preferences.locale;
    let mut next = chrome::index_pane(ui, "prompt_index", 248.0, |ui| {
        super::files::sidebar(app, ui)
    });
    let mut action = None;
    ui.push_id(app.prompts.edit_session, |ui| {
        let palette = Palette::of(ui);
        egui::Frame::new()
            .fill(palette.surface)
            .corner_radius(metrics::RADIUS)
            .inner_margin(metrics::CARD_PADDING)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let saved = app.prompts.original().is_some();
                let dirty = app.prompts.dirty();
                let title = app
                    .prompts
                    .original()
                    .and_then(|file| file.path.file_name())
                    .and_then(|name| name.to_str())
                    .unwrap_or(locale.text(Text::UntitledPrompt))
                    .to_owned();
                let mut marked = app.prompts.editor.as_ref().is_some_and(|e| e.is_template);
                let (_, (load, changed, tool)) = egui::Sides::new().shrink_left().show(
                    ui,
                    |ui| tab(ui, &title, dirty),
                    |ui| {
                        let tool = tools(ui, locale, saved);
                        let changed =
                            template_checkbox(ui, &mut marked, locale.text(Text::SetAsTemplate));
                        ui.add_space(metrics::ROW_INSET.into());
                        let load = super::files::template_picker(app, ui);
                        (load, changed, tool)
                    },
                );
                if load.is_some() {
                    next = load;
                }
                action = tool;
                if changed && let Err(error) = app.prompts.set_template(marked) {
                    app.notify(app.prompt_error(&error), true);
                }
                let Some(editor) = &mut app.prompts.editor else {
                    return;
                };
                ui.separator();
                text_area(ui, &mut editor.body, locale.text(Text::PromptBody));
                ui.separator();
                status(ui, locale, &editor.body, saved, dirty);
            });
    });
    let shortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
    if app.dialog.is_none()
        && !egui::Popup::is_any_open(ui.ctx())
        && ui.input_mut(|i| i.consume_shortcut(&shortcut))
    {
        action = Some(EditorAction::Save);
    }
    match action {
        Some(EditorAction::Copy) => app.copy_prompt_draft(ui.ctx()),
        Some(EditorAction::Duplicate) => app.duplicate_prompt(),
        Some(EditorAction::OpenFolder) => app.open_prompt_folder(),
        Some(EditorAction::Save) => app.name_prompt(None),
        Some(EditorAction::Back) => next = Some(PromptRoute::Browse),
        None => {}
    }
    if let Some(route) = next {
        app.navigate_prompt(route, ui.ctx());
    }
}

/// 绘制当前文件的标签，未保存时附加圆点。`ui` 为标签栏，`title` 为文件名，`dirty` 表示有未保存修改。
fn tab(ui: &mut egui::Ui, title: &str, dirty: bool) {
    let palette = Palette::of(ui);
    ui.add(egui::Label::new(egui::RichText::new(title).strong().color(palette.text)).truncate());
    if dirty {
        ui.label(egui::RichText::new("●").small().color(palette.warning));
    }
}

/// 从右向左绘制保存、返回、更多和复制。`ui` 为标签栏右侧，`locale` 为语言，`saved` 表示草稿已有原文件。
fn tools(ui: &mut egui::Ui, locale: Locale, saved: bool) -> Option<EditorAction> {
    let mut action = None;
    let shortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
    if widgets::primary(ui, locale.text(Text::Save))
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
    if widgets::icon_button(ui, "copy", locale.text(Text::CopyPromptBody)).clicked() {
        action = Some(EditorAction::Copy);
    }
    action
}

/// 显示字数、行数和保存状态。`ui` 为状态栏，`locale` 为语言，`body` 为正文，`saved` 表示已有原文件，`dirty` 表示有未保存修改。
fn status(ui: &mut egui::Ui, locale: Locale, body: &str, saved: bool, dirty: bool) {
    let palette = Palette::of(ui);
    let stats = locale
        .text(Text::PromptStats)
        .replace("{chars}", &body.chars().count().to_string())
        .replace("{lines}", &body.lines().count().max(1).to_string());
    let (state, color) = if dirty {
        (Text::PromptUnsaved, palette.warning)
    } else if saved {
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

/// 绘制多行纯文本输入并为状态栏留出空间。`ui` 为正文区域，`body` 为草稿，`hint` 为空文档提示。
fn text_area(ui: &mut egui::Ui, body: &mut String, hint: &str) {
    let remaining = ui.available_height()
        - ui.text_style_height(&egui::TextStyle::Small)
        - f32::from(metrics::CARD_PADDING)
        - ui.spacing().item_spacing.y * 4.0
        - 6.0;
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
                    .min_size(egui::vec2(0.0, height - 2.0))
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
