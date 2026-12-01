mod details;
mod instructions;
pub(super) use instructions::edit as edit_instructions;

use super::{dialog_buttons, theme::metrics, widgets};
use crate::{
    app::{Dialog, SkillsCeoApp},
    domain::locale::Text,
    infrastructure::directories,
};
use eframe::egui::{self, Button};
use std::path::PathBuf;

/// 绘制项目管理页。`app` 提供项目状态，`ui` 为页面容器，`frame` 为目录选择器父窗口。
pub fn render(app: &mut SkillsCeoApp, ui: &mut egui::Ui, frame: &eframe::Frame) {
    let locale = app.preferences.locale;
    super::chrome::page_header(ui, locale.text(Text::Projects), |ui| {
        if widgets::primary(ui, locale.text(Text::AddDirectory))
            .on_hover_text(locale.text(Text::ChooseProjectRoot))
            .clicked()
            && let Some(root) = directories::choose(frame, locale.text(Text::ChooseProjectRoot))
            && let Err(error) = app.add_project_root(&root, ui.ctx())
        {
            app.notify(error, true);
        }
        if ui.button(locale.text(Text::CreateFolder)).clicked()
            && let Some(parent) = directories::choose(frame, locale.text(Text::ChooseParent))
        {
            app.dialog = Some(Dialog::NewProjectFolder {
                parent,
                name: String::new(),
                error: None,
            });
        }
    });
    ui.add_space(4.0);
    if app.preferences.projects.is_empty() {
        widgets::empty(
            ui,
            "▱",
            locale.text(Text::EmptyProjects),
            locale.text(Text::SelectProject),
        );
        return;
    }
    let width = (ui.available_width() * 0.23).clamp(180.0, 252.0);
    super::chrome::index_pane(ui, "project_index", width, |ui| folder_list(app, ui));
    ui.vertical(|ui| {
        widgets::card(ui).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            details::show(app, ui);
        });
    });
}

/// 列出已登记的项目目录。`app` 提供项目和当前选择，`ui` 为左栏。
fn folder_list(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    let mut clicked = None;

    widgets::card_title(ui, app.text(Text::ProjectFolders));
    ui.separator();
    egui::ScrollArea::vertical()
        .id_salt("project_folders")
        .show(ui, |ui| {
            for (index, project) in app.preferences.projects.iter().enumerate() {
                let selected = app
                    .selected_project
                    .as_ref()
                    .is_some_and(|p| p.root == project.root);
                let row = Button::selectable(selected, &project.name)
                    .truncate()
                    .min_size(egui::vec2(ui.available_width(), metrics::CONTROL_HEIGHT));
                if ui
                    .add(row)
                    .on_hover_text(project.root.display().to_string())
                    .clicked()
                {
                    clicked = Some(index);
                }
            }
        });
    if let Some(index) = clicked {
        app.select_project(index, ui.ctx());
    }
}

/// 输入并创建文件夹。`app` 接收结果，`ui` 为弹窗，`parent` 为父路径，`name` 为名称，`error` 为校验提示。
pub fn new_folder(
    app: &mut SkillsCeoApp,
    ui: &mut egui::Ui,
    parent: PathBuf,
    mut name: String,
    mut error: Option<String>,
) {
    widgets::heading(ui, app.text(Text::CreateFolder));
    ui.label(parent.display().to_string());
    let input = ui.add(
        egui::TextEdit::singleline(&mut name)
            .hint_text(app.text(Text::FolderName))
            .desired_width(f32::INFINITY),
    );
    if ui.memory(|m| m.focused().is_none()) && !input.lost_focus() {
        input.request_focus();
    }
    if input.changed() {
        error = None;
    }
    if let Some(error) = &error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    let (create, cancel) = ui
        .horizontal(|ui| {
            let create =
                ui.add_enabled(!name.trim().is_empty(), Button::new(app.text(Text::Create)));
            (
                dialog_buttons::default_clicked(create.on_hover_text("Enter")),
                dialog_buttons::cancel_clicked(ui, app.text(Text::Cancel)),
            )
        })
        .inner;
    if cancel {
        app.dialog = None;
        return;
    }
    if create {
        match app.create_project_folder(&parent, &name, ui.ctx()) {
            Ok(()) => {
                app.dialog = None;
                return;
            }
            Err(message) => error = Some(message),
        }
    }
    app.dialog = Some(Dialog::NewProjectFolder {
        parent,
        name,
        error,
    });
}
