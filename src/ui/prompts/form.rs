use crate::{
    app::{PromptEditor, PromptRoute, SkillsCeoApp},
    domain::locale::{Locale, Text},
    ui::{dialog_buttons, widgets},
};
use eframe::egui;

/// 绘制文件名和可选描述。`ui` 为表单，`editor` 为草稿，`locale` 为语言，`active` 控制键盘焦点，`body` 为正文控件。
pub(super) fn fields(
    ui: &mut egui::Ui,
    editor: &mut PromptEditor,
    locale: Locale,
    active: bool,
    body: egui::Id,
) {
    let name = if ui.available_width() >= 620.0 {
        ui.columns(2, |cols| {
            let name = filename(&mut cols[0], editor, locale, active);
            description(&mut cols[1], editor, locale);
            name
        })
    } else {
        let name = filename(ui, editor, locale, active);
        description(ui, editor, locale);
        name
    };
    if active && name.has_focus() && dialog_buttons::take_enter(ui.ctx()) {
        ui.memory_mut(|memory| memory.request_focus(body));
    }
    error(ui, editor, locale);
}

/// 绘制必填文件名。`ui` 为字段容器，`editor` 为草稿，`locale` 为语言，`active` 表示允许请求焦点。
fn filename(
    ui: &mut egui::Ui,
    editor: &mut PromptEditor,
    locale: Locale,
    active: bool,
) -> egui::Response {
    let label = ui.strong(format!("{} *", locale.text(Text::FileName)));
    let input = ui
        .add(
            egui::TextEdit::singleline(&mut editor.name)
                .id_salt("prompt_name")
                .return_key(None)
                .desired_width(f32::INFINITY)
                .margin(egui::Margin::symmetric(8, 6))
                .hint_text(locale.text(Text::FileNameHint)),
        )
        .labelled_by(label.id);
    if active && std::mem::take(&mut editor.focus_name) {
        input.request_focus();
    }
    if input.changed() {
        editor.error = None;
    }
    input
}

/// 绘制多行描述。`ui` 为字段容器，`editor` 为草稿，`locale` 为语言。
fn description(ui: &mut egui::Ui, editor: &mut PromptEditor, locale: Locale) {
    let label = ui.strong(locale.text(Text::OptionalDescription));
    egui::ScrollArea::vertical()
        .id_salt("prompt_description_scroll")
        .max_height(65.0)
        .show(ui, |ui| {
            if ui
                .add(
                    egui::TextEdit::multiline(&mut editor.description)
                        .id_salt("prompt_description")
                        .desired_width(f32::INFINITY)
                        .desired_rows(1)
                        .margin(egui::Margin::symmetric(8, 6)),
                )
                .labelled_by(label.id)
                .changed()
            {
                editor.error = None;
            }
        });
}

/// 显示校验或保存错误。`ui` 为反馈区域，`editor` 为草稿，`locale` 为语言。
fn error(ui: &mut egui::Ui, editor: &PromptEditor, locale: Locale) {
    let invalid = editor
        .name_error()
        .filter(|_| !editor.name.is_empty())
        .map(|key| locale.text(key));
    if let Some(message) = editor.error.as_deref().or(invalid) {
        ui.colored_label(ui.visuals().error_fg_color, message);
    }
}

/// 确认离开有修改的提示词。`app` 保存草稿，`ui` 为弹窗，`next` 为保存或放弃后的目标。
pub(crate) fn unsaved(app: &mut SkillsCeoApp, ui: &mut egui::Ui, next: PromptRoute) {
    let locale = app.preferences.locale;
    let Some(editor) = &mut app.prompts.editor else {
        app.dialog = None;
        return;
    };
    widgets::heading(ui, locale.text(Text::SavePromptChanges));
    let name = filename(ui, editor, locale, true);
    error(ui, editor, locale);
    let valid = editor.name_error().is_none();
    let enter = name.has_focus() && valid && dialog_buttons::take_enter(ui.ctx());
    ui.add_space(10.0);
    let (save, discard, cancel) = ui
        .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let save = ui
                .add_enabled_ui(valid, |ui| widgets::primary(ui, locale.text(Text::Save)))
                .inner;
            (
                dialog_buttons::default_clicked(save),
                ui.button(locale.text(Text::DiscardChanges)).clicked(),
                dialog_buttons::cancel_clicked(ui, locale.text(Text::Cancel)),
            )
        })
        .inner;
    if cancel {
        app.dialog = None;
    } else if discard {
        app.switch_prompt(next, ui.ctx());
    } else if save || enter {
        app.save_prompt(Some(next), ui.ctx());
    }
}
