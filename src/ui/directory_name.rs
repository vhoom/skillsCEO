use super::{dialog_buttons, theme::Palette, widgets};
use crate::{
    app::{Dialog, DirectoryNameForm, DirectoryNameTarget, SkillsCeoApp, directory_name_error},
    domain::{directory::DirectoryRole, locale::Text},
};
use eframe::egui::{self, RichText};

/// 编辑并保存目录名称。`app` 为应用状态，`ui` 为模态容器，`form` 为本帧表单快照。
pub fn render(app: &mut SkillsCeoApp, ui: &mut egui::Ui, mut form: DirectoryNameForm) {
    let locale = app.preferences.locale;
    let title = match form.target {
        DirectoryNameTarget::Add(_) => Text::AddAgentDirectory,
        DirectoryNameTarget::Rename(_) => Text::RenameDirectory,
    };
    widgets::heading(ui, locale.text(title));
    let path = match &form.target {
        DirectoryNameTarget::Add(path) => path.to_string_lossy(),
        DirectoryNameTarget::Rename(path) => path.as_str().into(),
    };
    ui.label(
        RichText::new(path)
            .small()
            .monospace()
            .color(Palette::of(ui).muted),
    );
    ui.add_space(8.0);
    let limit = form.role.name_limit();
    ui.horizontal(|ui| {
        let label = match form.role {
            DirectoryRole::Skills => Text::SkillDirectoryName,
            DirectoryRole::Agents => Text::AgentDirectoryName,
        };
        ui.label(RichText::new(locale.text(label)).strong());
        widgets::right_label(ui, &format!("{}/{limit}", form.name.chars().count()));
    });
    let input = ui.add(
        egui::TextEdit::singleline(&mut form.name)
            .id_salt("directory_name")
            .char_limit(limit)
            .desired_width(f32::INFINITY)
            .margin(egui::Margin::symmetric(6, 5)),
    );
    if form.focus_name {
        input.request_focus();
        form.focus_name = false;
    }
    if input.changed() {
        form.error = None;
    }
    if let Some(error) = form.error {
        ui.label(
            RichText::new(directory_name_error(locale, error))
                .small()
                .color(ui.visuals().error_fg_color),
        );
    }
    ui.add_space(8.0);
    let (save, cancel) = ui
        .horizontal(|ui| {
            let save = ui
                .add_enabled_ui(!app.is_file_operation_running(), |ui| {
                    widgets::primary(ui, locale.text(Text::Save))
                })
                .inner;
            (
                dialog_buttons::default_clicked(save.on_hover_text("Enter")),
                dialog_buttons::cancel_clicked(ui, locale.text(Text::Cancel)),
            )
        })
        .inner;
    if cancel {
        app.dialog = None;
        return;
    }
    if save {
        match form.role.validate_name(&form.name) {
            Err(error) => form.error = Some(error),
            Ok(name) => {
                let saved = match &form.target {
                    DirectoryNameTarget::Add(path) => {
                        app.add_directory(form.role, path, Some(&name), ui.ctx())
                    }
                    DirectoryNameTarget::Rename(path) => {
                        app.rename_directory(form.role, path, &name, ui.ctx())
                    }
                };
                if saved {
                    app.dialog = None;
                    return;
                }
            }
        }
    }
    app.dialog = Some(Dialog::DirectoryName(form));
}
