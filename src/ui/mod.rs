mod agent_button;
mod batch_actions;
mod brand;
mod chrome;
mod collection_menu;
mod dialog_buttons;
mod dialogs;
mod directory_name;
mod duplicates;
mod groups;
mod icons;
mod import_skills;
mod library;
mod managed_sources;
mod manual_import;
mod navigation;
mod projects;
mod prompts;
mod settings;
mod skill_actions;
mod skill_details;
mod skill_selection;
mod tag_manager;
pub mod theme;
mod title_bar;
mod widgets;
pub mod window;

use crate::app::{Dialog, Page, SkillsCeoApp};
use eframe::egui;

/// 绘制界面。`app` 为状态，`context` 为绘图上下文，`frame` 为父窗口。
pub fn render(app: &mut SkillsCeoApp, context: &egui::Context, frame: &eframe::Frame) {
    if app.dialog.is_none()
        && context.input(|input| {
            input.key_pressed(egui::Key::Escape) || input.viewport().close_requested()
        })
    {
        app.selected_paths.clear();
    }
    navigation::show(app, context);
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(theme::Palette::new(context.style().visuals.dark_mode).background)
                .inner_margin(egui::Margin::symmetric(theme::metrics::GUTTER, 16)),
        )
        .show(context, |ui| match app.page {
            Page::Library => library::render(app, ui),
            Page::ManualImport => manual_import::render(app, ui),
            Page::Groups => groups::render(app, ui, frame),
            Page::Projects => projects::render(app, ui, frame),
            Page::Import => import_skills::render(app, ui, frame),
            Page::Prompts => prompts::render(app, ui),
            Page::Settings => settings::render(app, ui, frame),
        });
    let keep_selection = matches!(
        &app.dialog,
        None | Some(
            Dialog::DeleteLocation(_)
                | Dialog::DeleteSkills(_)
                | Dialog::DeleteJunctions(_)
                | Dialog::RemovePreference(_)
                | Dialog::ConfirmAgentRemoval(_)
        )
    );
    if app.page != Page::Library || !keep_selection || app.tag_manager_open {
        app.selected_paths.clear();
    }
    dialogs::render(app, context);
}
