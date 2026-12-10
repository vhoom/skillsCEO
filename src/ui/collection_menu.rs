use super::{theme::metrics, widgets};
use crate::{
    app::{AgentAction, AgentAddState, CollectionKind, SkillsCeoApp},
    domain::{
        catalog::Skill,
        directory::DirectoryEntry,
        locale::{Locale, Text},
        preferences::Project,
    },
};
use eframe::egui;

const POPUP_GAP: f32 = 4.0;
const POPUP_WIDTH: f32 = 216.0;
const MAX_LIST_HEIGHT: f32 = 260.0;
pub(super) const ARROW_SPACE: f32 = 16.0;

/// Agent 菜单选定的目标与操作。
pub(super) struct AgentSelection {
    pub agent: DirectoryEntry,
    pub state: AgentAddState,
    pub action: AgentAction,
}

/// 列出技能集合在各 Agent 的安装状态并返回所选操作。`app` 为应用快照，`ui` 为菜单，`skills` 为完整技能集合。
pub(super) fn agent_targets(
    app: &SkillsCeoApp,
    ui: &mut egui::Ui,
    skills: &[&Skill],
) -> Option<AgentSelection> {
    if app.preferences.agent_directories.is_empty() {
        ui.weak(app.text(Text::NoAgents));
        return None;
    }
    let locale = app.preferences.locale;
    let add = locale.text(Text::AgentBatchAdd);
    let remove = locale.text(Text::AgentBatchRemove);
    ui.set_min_width(272.0);
    let mut chosen = None;
    for agent in &app.preferences.agent_directories {
        let state = app.agent_add_state(skills, agent);
        let (_, action) = egui::Sides::new()
            .height(metrics::CONTROL_HEIGHT)
            .shrink_left()
            .show(
                ui,
                |ui| {
                    ui.add(widgets::truncated_label(&agent.name))
                        .on_hover_text(&agent.path);
                },
                |ui| {
                    let mixed = matches!(state, AgentAddState::Mixed);
                    let applied = matches!(state, AgentAddState::Added);
                    let mut action = None;
                    if (applied || mixed) && ui.button(remove).clicked() {
                        action = Some(AgentAction::Remove);
                    }
                    if !applied {
                        let enabled = mixed || matches!(state, AgentAddState::Ready);
                        let hint = state
                            .reason()
                            .map_or(agent.path.as_str(), |key| locale.text(key));
                        if ui
                            .add_enabled(enabled, egui::Button::new(add))
                            .on_hover_text(hint)
                            .on_disabled_hover_text(hint)
                            .clicked()
                        {
                            action = Some(AgentAction::Add);
                        }
                    }
                    action
                },
            );
        if let Some(action) = action {
            chosen = Some(AgentSelection {
                agent: agent.clone(),
                state,
                action,
            });
        }
    }
    if chosen.is_some() {
        ui.close();
    }
    chosen
}

/// 技能菜单可选的目标类型。
#[derive(Clone, Copy, Hash)]
pub(super) enum Target {
    Collection(CollectionKind),
    Project,
}

/// 列出已登记的项目并返回所选下标。`ui` 为菜单，`projects` 为项目列表，`locale` 为语言，`enabled` 指定能否复制。
pub(super) fn project_targets(
    ui: &mut egui::Ui,
    projects: &[Project],
    locale: Locale,
    enabled: bool,
) -> Option<usize> {
    if projects.is_empty() {
        ui.weak(locale.text(Text::EmptyProjects));
    }
    let mut chosen = None;
    for (index, project) in projects.iter().enumerate() {
        if ui
            .add_enabled(
                enabled,
                egui::Button::selectable(false, &project.name).truncate(),
            )
            .on_hover_text(project.root.display().to_string())
            .clicked()
        {
            chosen = Some(index);
            ui.close();
        }
    }
    chosen
}

/// 绘制技能关联下拉列表。`app` 提供集合，`ui` 为按钮行，`skill` 为当前技能，
/// `kind` 为集合类型，`label` 为按钮文案，`width` 为按钮宽度。展开时返回按钮和列表的范围。
pub fn render(
    app: &mut SkillsCeoApp,
    ui: &mut egui::Ui,
    skill: &Skill,
    kind: Target,
    label: Text,
    width: f32,
) -> Option<egui::Rect> {
    let id = ui.make_persistent_id(("skill_collections", &skill.id, kind));
    let button = ui.add_sized(
        [width, metrics::CONTROL_HEIGHT],
        egui::Button::new(app.text(label))
            .right_text(egui::Atom::custom(id.with("arrow"), egui::vec2(8.0, 8.0)))
            .small()
            .selected(egui::Popup::is_id_open(ui.ctx(), id)),
    );
    if !ui.is_rect_visible(button.rect) {
        return None;
    }

    let center = button.rect.right_center() - egui::vec2(ui.spacing().button_padding.x + 4.0, 0.0);
    ui.painter().add(egui::Shape::line(
        vec![
            center + egui::vec2(-3.0, -1.5),
            center + egui::vec2(0.0, 1.5),
            center + egui::vec2(3.0, -1.5),
        ],
        egui::Stroke::new(1.2_f32, super::theme::Palette::of(ui).muted),
    ));
    let frame = egui::Frame::popup(ui.style());
    let margin = frame.total_margin().sum();
    let max_height = (ui.clip_rect().height() - button.rect.height() - POPUP_GAP - margin.y)
        .clamp(0.0, MAX_LIST_HEIGHT);
    let popup = egui::Popup::menu(&button)
        .id(id)
        .align(egui::RectAlign::BOTTOM_START)
        .align_alternatives(&[egui::RectAlign::BOTTOM_END])
        .gap(POPUP_GAP)
        .width(POPUP_WIDTH + margin.x)
        .frame(frame)
        .style(egui::style::StyleModifier::default())
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(POPUP_WIDTH);
            ui.set_max_height(max_height);
            egui::ScrollArea::vertical()
                .max_height(max_height)
                .min_scrolled_height(0.0)
                .auto_shrink([false, true])
                .show(ui, |ui| match kind {
                    Target::Collection(kind) => {
                        entries(app, ui, std::slice::from_ref(&skill.hash), kind)
                    }
                    Target::Project => {
                        if let Some(index) = project_targets(
                            ui,
                            &app.preferences.projects,
                            app.preferences.locale,
                            !app.is_busy(),
                        ) {
                            app.add_to_project(index, vec![skill.path.clone()], ui.ctx());
                        }
                    }
                });
        })?;

    if popup.response.should_close() {
        return None;
    }
    let mut expanded = button.rect;
    expanded.max.y += POPUP_GAP + popup.response.rect.height();
    Some(expanded)
}

/// 绘制集合的全部、部分或未关联状态。`app` 保存勾选结果，`ui` 为列表，`hashes` 为互异的技能哈希，`kind` 为集合类型。
pub(super) fn entries(
    app: &mut SkillsCeoApp,
    ui: &mut egui::Ui,
    hashes: &[String],
    kind: CollectionKind,
) {
    if app.collections(kind).is_empty() {
        ui.weak(app.text(Text::NothingAdded));
        return;
    }
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
    let selected: std::collections::HashSet<_> = hashes.iter().collect();
    let mut change = None;
    for (index, collection) in app.collections(kind).iter().enumerate() {
        let matched = collection
            .skill_ids
            .iter()
            .filter(|hash| selected.contains(hash))
            .count();
        let mut member = matched > 0 && matched == selected.len();
        let partial = matched > 0 && !member;
        let row = ui
            .add(egui::Checkbox::new(&mut member, &collection.name).indeterminate(partial))
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if row.changed() {
            change = Some((index, member));
        }
    }
    if let Some((index, member)) = change {
        app.set_collection_members(kind, index, hashes, member);
        if !member {
            ui.close();
        }
    }
}
