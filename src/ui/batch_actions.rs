use super::{
    collection_menu::{self, Target},
    widgets,
};
use crate::{
    app::{AgentAction, AgentAddState, CollectionKind, SkillsCeoApp},
    domain::locale::Text,
};
use eframe::egui;

const MENUS: [(Text, Option<Target>); 4] = [
    (
        Text::BatchTags,
        Some(Target::Collection(CollectionKind::Tag)),
    ),
    (
        Text::BatchGroups,
        Some(Target::Collection(CollectionKind::Group)),
    ),
    (Text::BatchProjects, Some(Target::Project)),
    (Text::BatchAgent, None),
];

/// 计算文字、内距和下拉箭头占用的宽度。`ui` 为工具栏，`label` 为菜单标题。
fn menu_width(ui: &egui::Ui, label: &str) -> f32 {
    (widgets::button_width(ui, label) + ui.spacing().icon_spacing + ui.spacing().icon_width).ceil()
}

/// 绘制可自动换行的批量操作。`app` 为选择和目标集合，`ui` 为工具栏。
pub(super) fn toolbar(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    if app.duplicate_view.is_some() {
        let enabled = !app.is_scanning()
            && !app.is_file_operation_running()
            && app.selected_junctions().next().is_some();
        if ui
            .add_enabled(enabled, egui::Button::new(app.text(Text::DeleteJunctions)))
            .clicked()
        {
            app.confirm_junction_removals();
        }
        return;
    }
    let enabled = !app.is_busy();
    let movable = enabled
        && app.selected_skills().iter().any(|skill| {
            !matches!(
                skill.source,
                crate::domain::catalog::SkillSource::Repository
            )
        });
    if ui
        .add_enabled(movable, egui::Button::new(app.text(Text::MoveToRepository)))
        .clicked()
    {
        app.move_selected_to_repository(ui.ctx());
    }
    if ui
        .add_enabled(enabled, egui::Button::new(app.text(Text::BatchDelete)))
        .clicked()
    {
        app.delete_selected_skills();
    }
    for (label, kind) in MENUS {
        let width = menu_width(ui, app.text(label));
        if ui.available_size_before_wrap().x < width {
            ui.end_row();
        }
        egui::ComboBox::from_id_salt(("batch_menu", kind))
            .selected_text(app.text(label))
            .width(width)
            .truncate()
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| match kind {
                Some(Target::Collection(kind)) => collection_targets(app, ui, kind),
                Some(Target::Project) => {
                    if let Some(index) = collection_menu::project_targets(
                        ui,
                        &app.preferences.projects,
                        app.preferences.locale,
                        !app.is_busy(),
                    ) {
                        let documents = app
                            .selected_skills()
                            .iter()
                            .map(|skill| skill.path.clone())
                            .collect();
                        app.add_to_project(index, documents, ui.ctx());
                    }
                }
                None => agent_targets(app, ui),
            });
    }
}

/// 列出可批量关联的集合。`app` 为所选技能，`ui` 为下拉列表，`kind` 为集合类型。
fn collection_targets(app: &mut SkillsCeoApp, ui: &mut egui::Ui, kind: CollectionKind) {
    if app.collections(kind).is_empty() {
        ui.weak(app.text(Text::NothingAdded));
        return;
    }
    let mut hashes: Vec<_> = app
        .selected_skills()
        .iter()
        .map(|skill| skill.hash.clone())
        .collect();
    hashes.sort_unstable();
    hashes.dedup();
    ui.add_enabled_ui(!hashes.is_empty(), |ui| {
        collection_menu::entries(app, ui, &hashes, kind)
    });
}

/// 列出已配置的 agent 并提交所选技能；部分已添加时改用添加和删除按钮。`app` 为添加策略与选择，`ui` 为下拉列表。
fn agent_targets(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    if app.preferences.agent_directories.is_empty() {
        ui.weak(app.text(Text::NoAgents));
        return;
    }
    let skills = app.selected_skills();
    let locale = app.preferences.locale;
    let add = locale.text(Text::AgentBatchAdd);
    let remove = locale.text(Text::AgentBatchRemove);
    let actions_width = widgets::button_width(ui, add)
        + widgets::button_width(ui, remove)
        + ui.spacing().item_spacing.x * 2.0;
    ui.set_min_width(160.0 + actions_width);
    let mut chosen = None;
    for agent in &app.preferences.agent_directories {
        let state = app.agent_add_state(&skills, agent);
        let mixed = matches!(state, AgentAddState::Mixed);
        ui.horizontal(|ui| {
            let width = if mixed {
                ui.available_width() - actions_width
            } else {
                ui.available_width()
            };
            if super::agent_button::show(ui, agent, width, state, locale).clicked() && !mixed {
                chosen = Some((agent.clone(), state, AgentAction::Toggle));
            }
            if mixed {
                if ui.button(add).clicked() {
                    chosen = Some((agent.clone(), state, AgentAction::Add));
                }
                if ui.button(remove).clicked() {
                    chosen = Some((agent.clone(), state, AgentAction::Remove));
                }
            }
        });
    }
    if let Some((agent, state, action)) = chosen {
        ui.close();
        let documents = skills.iter().map(|skill| skill.path.clone()).collect();
        app.add_skill_documents(documents, &agent, state, action, ui.ctx());
    }
}
