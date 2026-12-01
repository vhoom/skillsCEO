use super::{
    collection_menu::{self, Target},
    theme::{Palette, metrics},
    widgets,
};
use crate::{
    app::{AgentAction, CollectionKind, Dialog, SkillsCeoApp},
    domain::{catalog::Skill, locale::Text},
};
use eframe::egui;
use std::ops::Range;

const GAP: f32 = 6.0;
const ACTIONS: [(Text, Option<Target>); 5] = [
    (Text::Details, None),
    (
        Text::AddGroup,
        Some(Target::Collection(CollectionKind::Group)),
    ),
    (Text::SetTags, Some(Target::Collection(CollectionKind::Tag))),
    (Text::AddProject, Some(Target::Project)),
    (Text::Delete, None),
];

/// 按当前宽度预先计算按钮行，保持虚拟列表行高一致。
pub struct ActionLayout {
    /// 单项操作按钮宽度。
    action_widths: Vec<f32>,
    /// 各 agent 按钮宽度。
    agent_widths: Vec<f32>,
    /// 每行展示的 agent 范围。
    agent_rows: Vec<Range<usize>>,
}

impl ActionLayout {
    /// 计算按钮布局。`app` 提供语言与 agent，`ui` 提供字体，`width` 为卡片内容宽度。
    pub fn new(app: &SkillsCeoApp, ui: &egui::Ui, width: f32) -> Self {
        let action_widths: Vec<_> = ACTIONS
            .iter()
            .map(|(key, target)| {
                widgets::button_width(ui, app.text(*key))
                    + if target.is_some() {
                        collection_menu::ARROW_SPACE
                    } else {
                        0.0
                    }
            })
            .collect();
        let agent_widths: Vec<_> = app
            .preferences
            .agent_directories
            .iter()
            .map(|agent| super::agent_button::width(ui, &agent.name))
            .collect();
        let mut agent_rows = Vec::new();
        let mut start = 0;
        let mut used = 0.0;
        for (index, &button_width) in agent_widths.iter().enumerate() {
            if index > start && used + GAP + button_width > width {
                agent_rows.push(start..index);
                start = index;
                used = 0.0;
            }
            used += if index > start { GAP } else { 0.0 };
            used += button_width;
        }
        if start < agent_widths.len() {
            agent_rows.push(start..agent_widths.len());
        }
        Self {
            action_widths,
            agent_widths,
            agent_rows,
        }
    }

    /// 返回收藏及常用操作在标题行中占用的宽度。
    pub fn width(&self) -> f32 {
        metrics::CONTROL_HEIGHT + GAP + total_width(&self.action_widths)
    }

    /// 返回正文和操作区共同占用的固定行高。
    pub fn content_height(&self) -> f32 {
        metrics::CONTROL_HEIGHT
            + metrics::VERTICAL_GAP
            + metrics::DESCRIPTION_HEIGHT
            + self.agent_rows.len() as f32 * (metrics::CONTROL_HEIGHT + metrics::VERTICAL_GAP)
    }

    /// 绘制按钮并返回展开区域。`app` 为状态，`ui` 为容器，`skill` 为当前技能。
    pub fn render(
        &self,
        app: &mut SkillsCeoApp,
        ui: &mut egui::Ui,
        skill: &Skill,
    ) -> Option<egui::Rect> {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - self.width()).max(0.0));
                favorite(app, ui, skill);
                let mut expanded_menu = None;
                for (index, &(key, kind)) in ACTIONS.iter().enumerate() {
                    let width = self.action_widths[index];
                    if let Some(kind) = kind {
                        if let Some(rect) =
                            collection_menu::render(app, ui, skill, kind, key, width)
                        {
                            expanded_menu = Some(rect);
                        }
                    } else if ui
                        .add_sized(
                            [width, metrics::CONTROL_HEIGHT],
                            egui::Button::new(app.text(key))
                                .small()
                                .frame_when_inactive(false),
                        )
                        .clicked()
                    {
                        if matches!(key, Text::Delete) {
                            app.delete_skill(&skill.path);
                        } else {
                            app.dialog = Some(Dialog::Details(skill.id.clone()));
                        }
                    }
                }
                expanded_menu
            })
            .inner
        })
        .inner
    }

    /// 在卡片底部按完整宽度绘制 agent。`app` 为状态，`ui` 为容器，`skill` 为源技能。
    pub fn render_agents(&self, app: &mut SkillsCeoApp, ui: &mut egui::Ui, skill: &Skill) {
        let height =
            self.agent_rows.len() as f32 * (metrics::CONTROL_HEIGHT + metrics::VERTICAL_GAP);
        let (_, area) = ui.allocate_space(egui::vec2(ui.available_width(), height));
        let mut buttons = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("agent_buttons", &skill.id))
                .max_rect(area)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        buttons.spacing_mut().item_spacing = egui::vec2(GAP, metrics::VERTICAL_GAP);
        for range in &self.agent_rows {
            buttons.horizontal(|ui| self.agents(app, ui, skill, range.clone()));
        }
    }

    /// 右对齐一行 agent 按钮。`app` 为状态，`ui` 为行，`skill` 为源，`range` 为 agent 范围。
    fn agents(
        &self,
        app: &mut SkillsCeoApp,
        ui: &mut egui::Ui,
        skill: &Skill,
        range: Range<usize>,
    ) {
        ui.add_space(
            (ui.available_width() - total_width(&self.agent_widths[range.clone()])).max(0.0),
        );
        let mut selected = None;
        for index in range {
            let agent = &app.preferences.agent_directories[index];
            let state = app.agent_add_state(&[skill], agent);
            if super::agent_button::show(
                ui,
                agent,
                self.agent_widths[index],
                state,
                app.preferences.locale,
            )
            .clicked()
            {
                selected = Some((agent.clone(), state));
            }
        }
        if let Some((agent, state)) = selected {
            app.add_skill_documents(
                vec![skill.path.clone()],
                &agent,
                state,
                AgentAction::Toggle,
                ui.ctx(),
            );
        }
    }
}

/// 切换当前技能的收藏状态。`app` 保存收藏，`ui` 为操作行，`skill` 标识技能。
fn favorite(app: &mut SkillsCeoApp, ui: &mut egui::Ui, skill: &Skill) {
    let saved = app.preferences.favorites.contains(&skill.hash);
    let label = app.text(if saved {
        Text::Unfavorite
    } else {
        Text::Favorite
    });
    let p = Palette::of(ui);
    let response = ui.add_sized(
        egui::Vec2::splat(metrics::CONTROL_HEIGHT),
        egui::Button::new("").frame_when_inactive(false),
    );
    super::icons::paint(
        ui.painter(),
        response.rect.center(),
        "star",
        24.0,
        if saved { p.accent } else { p.muted },
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), saved, label)
    });
    if response.on_hover_text(label).clicked() {
        if saved {
            app.preferences.favorites.retain(|id| id != &skill.hash);
        } else {
            app.preferences.favorites.push(skill.hash.clone());
        }
        app.save();
    }
}

/// 合计按钮行宽。`widths` 为按钮宽度，包含按钮之间的间隔。
fn total_width(widths: &[f32]) -> f32 {
    widths.iter().sum::<f32>() + widths.len().saturating_sub(1) as f32 * GAP
}
