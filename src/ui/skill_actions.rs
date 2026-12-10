use super::{
    agent_button,
    collection_menu::{self, AgentSelection},
    quick_copy,
    theme::{Palette, metrics},
    widgets,
};
use crate::{
    app::{AgentAction, CollectionKind, SkillsCeoApp},
    domain::{
        catalog::Skill,
        locale::{Locale, Text},
    },
};
use eframe::egui;

const GAP: f32 = 6.0;
const MENUS: [(Text, CollectionKind); 2] = [
    (Text::AddGroup, CollectionKind::Group),
    (Text::SetTags, CollectionKind::Tag),
];

/// 标题、两行摘要与底部工具栏的固定高度。
pub(super) const CARD_CONTENT_HEIGHT: f32 =
    metrics::CONTROL_HEIGHT * 2.0 + metrics::DESCRIPTION_HEIGHT + metrics::VERTICAL_GAP * 2.0;

/// 同一帧内所有技能卡片共用的按钮尺寸。
pub(super) struct ActionLayout {
    menu_widths: [f32; MENUS.len()],
    agent_widths: Vec<f32>,
    agent_span: f32,
}

impl ActionLayout {
    /// 测量当前语言和 Agent 名称。`app` 提供配置，`ui` 提供字体与按钮内距。
    pub(super) fn new(app: &SkillsCeoApp, ui: &egui::Ui) -> Self {
        let menu_widths = MENUS.map(|(key, _)| {
            widgets::button_width(ui, app.text(key)) + collection_menu::ARROW_SPACE
        });
        let agent_widths: Vec<_> = app
            .preferences
            .agent_directories
            .iter()
            .map(|agent| agent_button::width(ui, &agent.name))
            .collect();
        let agent_span = widgets::button_width(ui, "Agents")
            + agent_widths.iter().sum::<f32>()
            + GAP * agent_widths.len() as f32;
        Self {
            menu_widths,
            agent_widths,
            agent_span,
        }
    }

    /// 绘制技能操作栏。`app` 接收操作，`ui` 为卡片，`skill` 为技能，`frame` 为目录选择器父窗口。
    pub(super) fn footer(
        &self,
        app: &mut SkillsCeoApp,
        ui: &mut egui::Ui,
        skill: &Skill,
        frame: &eframe::Frame,
    ) -> Option<egui::Rect> {
        let locale = app.preferences.locale;
        let enabled = !app.is_busy();
        let (expanded, delete) = egui::Sides::new()
            .height(metrics::CONTROL_HEIGHT)
            .shrink_left()
            .show(
                ui,
                |ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    let mut expanded = None;
                    for ((key, target), width) in MENUS.into_iter().zip(self.menu_widths) {
                        if let Some(rect) =
                            collection_menu::render(app, ui, skill, target, key, width)
                        {
                            expanded = Some(rect);
                        }
                    }
                    if let Some(root) = quick_copy::button(ui, frame, locale, enabled) {
                        app.copy_to_folder(root, vec![skill.path.clone()], ui.ctx());
                    }
                    if !self.agent_widths.is_empty() {
                        ui.separator();
                        if let Some(selection) = self.agents(app, ui, skill) {
                            app.add_skill_documents(
                                vec![skill.path.clone()],
                                &selection.agent,
                                selection.state,
                                selection.action,
                                ui.ctx(),
                            );
                        }
                    }
                    expanded
                },
                |ui| {
                    ui.add_enabled_ui(enabled, |ui| {
                        widgets::icon_button(ui, "trash", locale.text(Text::Delete))
                    })
                    .inner
                    .clicked()
                },
            );
        if delete {
            app.delete_skill(&skill.path);
        }
        expanded
    }

    /// 显示可放下的整排 Agent 按钮或目标菜单。`app` 提供安装状态，`ui` 为操作行，`skill` 为源技能。
    fn agents(
        &self,
        app: &SkillsCeoApp,
        ui: &mut egui::Ui,
        skill: &Skill,
    ) -> Option<AgentSelection> {
        if self.agent_span > ui.available_width() {
            return ui
                .menu_button(app.text(Text::ApplyToAgents), |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(250.0)
                        .show(ui, |ui| collection_menu::agent_targets(app, ui, &[skill]))
                        .inner
                })
                .inner
                .flatten();
        }
        ui.weak("Agents");
        let mut selected = None;
        for (agent, &width) in app
            .preferences
            .agent_directories
            .iter()
            .zip(&self.agent_widths)
        {
            let state = app.agent_add_state(&[skill], agent);
            if agent_button::show(ui, agent, width, state, app.preferences.locale).clicked() {
                selected = Some(AgentSelection {
                    agent: agent.clone(),
                    state,
                    action: AgentAction::Toggle,
                });
            }
        }
        selected
    }
}

/// 绘制收藏按钮。`ui` 为标题栏，`locale` 为语言，`saved` 表示是否已收藏。
pub(super) fn favorite(ui: &mut egui::Ui, locale: Locale, saved: bool) -> bool {
    let label = locale.text(if saved {
        Text::Unfavorite
    } else {
        Text::Favorite
    });
    let palette = Palette::of(ui);
    let response = ui.add_sized(
        egui::Vec2::splat(metrics::CONTROL_HEIGHT),
        egui::Button::new("")
            .selected(saved)
            .frame_when_inactive(false),
    );
    super::icons::paint(
        ui.painter(),
        response.rect.center(),
        "star",
        22.0,
        if saved { palette.accent } else { palette.muted },
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), saved, label)
    });
    response
        .on_hover_text(label)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
