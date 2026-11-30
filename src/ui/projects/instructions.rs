use crate::{
    app::{Dialog, ProjectInstructionsForm, SkillsCeoApp},
    domain::locale::Text,
    ui::{theme::metrics, widgets},
};
use eframe::egui;

/// 绘制项目指令编辑弹窗。`app` 为应用，`ui` 为弹窗，`form` 为草稿。
pub(crate) fn edit(app: &mut SkillsCeoApp, ui: &mut egui::Ui, mut form: ProjectInstructionsForm) {
    widgets::heading(
        ui,
        &format!(
            "{} AGENTS.md{}",
            app.text(Text::Edit),
            if form.dirty() { " *" } else { "" }
        ),
    );
    ui.add(egui::Label::new(form.root.join("AGENTS.md").display().to_string()).wrap());
    let height = (ui.ctx().content_rect().height() * 0.48).max(160.0);
    egui::ScrollArea::vertical()
        .id_salt("project_instructions_editor")
        .max_height(height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut form.body)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(f32::INFINITY)
                    .min_size(egui::vec2(0.0, height))
                    .margin(metrics::CARD_PADDING),
            );
        });
    if let Some(error) = &form.error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    let shortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
    let (save, cancel) = ui
        .horizontal(|ui| {
            let save = widgets::primary(ui, app.text(Text::Save)).clicked()
                || ui.input_mut(|input| input.consume_shortcut(&shortcut));
            if ui.button(app.text(Text::Copy)).clicked() {
                ui.ctx().copy_text(form.body.clone());
            }
            (save, ui.button(app.text(Text::Cancel)).clicked())
        })
        .inner;
    if cancel {
        app.dialog = None;
        return;
    }
    if save {
        match app.save_project_instructions(&form, ui.ctx()) {
            Ok(()) => {
                app.dialog = None;
                return;
            }
            Err(error) => form.error = Some(error),
        }
    }
    app.dialog = Some(Dialog::ProjectInstructions(form));
}
