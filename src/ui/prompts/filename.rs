use crate::{
    app::{Dialog, PromptSaveForm, SkillsCeoApp},
    domain::locale::Text,
    ui::{dialog_buttons, widgets},
};
use eframe::egui;

/// 编辑文件名和描述。`app` 为应用状态，`ui` 为弹窗，`form` 为本次保存的表单。
pub(crate) fn show(app: &mut SkillsCeoApp, ui: &mut egui::Ui, mut form: PromptSaveForm) {
    let locale = app.preferences.locale;
    widgets::heading(ui, locale.text(Text::SavePromptFile));
    ui.add_space(8.0);
    ui.label(locale.text(Text::FileName));
    let escape = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let mut input = egui::TextEdit::singleline(&mut form.name)
        .id_salt("prompt_filename")
        .hint_text(locale.text(Text::FileNameHint))
        .desired_width(f32::INFINITY)
        .return_key(None)
        .show(ui);
    if form.focus {
        form.focus = false;
        input.response.request_focus();
        let stem_len = std::path::Path::new(&form.name)
            .file_stem()
            .and_then(|s| s.to_str())
            .map_or(0, |s| s.chars().count());
        input
            .state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(stem_len),
            )));
        input.state.store(ui.ctx(), input.response.id);
    }
    ui.add_space(8.0);
    ui.label(locale.text(Text::Description));
    let description = egui::ScrollArea::vertical()
        .id_salt("description_scroll")
        .max_height(86.0)
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut form.description)
                    .id_salt("file_description")
                    .desired_width(f32::INFINITY)
                    .desired_rows(2)
                    .return_key(egui::KeyboardShortcut::new(
                        egui::Modifiers::SHIFT,
                        egui::Key::Enter,
                    )),
            )
        })
        .inner;
    if input.response.changed() || description.changed() {
        form.error = None;
    }
    if let Some(message) = &form.error {
        ui.colored_label(ui.visuals().error_fg_color, message);
    }
    let enter = (input.response.has_focus() || description.has_focus())
        && dialog_buttons::take_enter(ui.ctx());
    ui.add_space(12.0);
    let (save, discard, cancel) = ui
        .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let save = ui
                .add_enabled_ui(!form.name.trim().is_empty(), |ui| {
                    widgets::primary(ui, locale.text(Text::Save))
                })
                .inner;
            (
                dialog_buttons::default_clicked(save.on_hover_text("Enter")),
                form.after.is_some() && ui.button(locale.text(Text::DiscardChanges)).clicked(),
                dialog_buttons::cancel_clicked(ui, locale.text(Text::Cancel)),
            )
        })
        .inner;
    if cancel || escape {
        app.dialog = None;
        return;
    }
    if discard && let Some(next) = form.after {
        app.switch_prompt(next, ui.ctx());
        return;
    }
    if save || enter && !form.name.trim().is_empty() {
        match app.save_named_prompt(&form, ui.ctx()) {
            Ok(()) => return,
            Err(message) => form.error = Some(message),
        }
    }
    app.dialog = Some(Dialog::PromptName(form));
}
