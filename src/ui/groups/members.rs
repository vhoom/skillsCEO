use super::{Action, inline_title, summary};
use crate::{
    app::SkillsCeoApp,
    domain::{
        catalog::{Collection, Skill},
        locale::{Locale, Text},
    },
    ui::{
        theme::{Palette, metrics},
        widgets,
    },
};
use eframe::egui;
use std::{collections::HashMap, path::PathBuf};

/// 技能组成员的只读视图。
pub(super) struct MemberList<'a> {
    skills: HashMap<&'a str, &'a Skill>,
    tags: &'a [Collection],
    locale: Locale,
    missing: &'static str,
}

impl<'a> MemberList<'a> {
    /// 索引已扫描技能。`app` 提供技能、标签和扫描状态。
    pub(super) fn new(app: &'a SkillsCeoApp) -> Self {
        let mut skills: HashMap<&str, &Skill> = HashMap::new();
        for skill in &app.skills {
            let member = skills.entry(&skill.hash).or_insert(skill);
            if (&skill.source, &skill.path) < (&member.source, &member.path) {
                *member = skill;
            }
        }
        Self {
            skills,
            tags: &app.preferences.tags,
            locale: app.preferences.locale,
            missing: app.text(if app.is_scanning() {
                Text::Loading
            } else {
                Text::SkillUnavailable
            }),
        }
    }

    /// 解析整组复制所需的文档路径。`ids` 为成员哈希，无法读取时返回对应标识。
    pub(super) fn documents<'b>(&self, ids: &'b [String]) -> Result<Vec<PathBuf>, &'b str> {
        ids.iter()
            .map(|id| {
                self.skills
                    .get(id.as_str())
                    .map(|skill| skill.path.clone())
                    .ok_or(id.as_str())
            })
            .collect()
    }

    /// 绘制可见成员，返回点击的操作。`ui` 为组卡片，`ids` 为有序成员标识。
    pub(super) fn show(&self, ui: &mut egui::Ui, ids: &[String]) -> Option<Action> {
        let frame = egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 6));
        let gap = ui.spacing().item_spacing.y;
        let height = frame.total_margin().sum().y
            + ui.spacing().interact_size.y
            + gap
            + ui.text_style_height(&egui::TextStyle::Body);
        let stride = height + gap;
        let (_, area) = ui.allocate_space(egui::vec2(
            ui.available_width(),
            stride * ids.len() as f32 - gap,
        ));
        let visible = area.intersect(ui.clip_rect());
        if !visible.is_positive() {
            return None;
        }
        let first = ((visible.top() - area.top()) / stride) as usize;
        let end = (((visible.bottom() - area.top()) / stride).ceil() as usize).min(ids.len());
        let mut action = None;
        for (offset, id) in ids[first..end].iter().enumerate() {
            let top = area.top() + (first + offset) as f32 * stride;
            if first + offset > 0 {
                ui.painter().hline(
                    (area.left() + 12.0)..=(area.right() - 12.0),
                    top - gap * 0.5,
                    egui::Stroke::new(metrics::CARD_BORDER, Palette::of(ui).border),
                );
            }
            let rect = egui::Rect::from_min_size(
                egui::pos2(area.left(), top),
                egui::vec2(area.width(), height),
            );
            let mut row = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(rect));
            let result = frame.show(&mut row, |ui| self.card(ui, id)).inner;
            if result.is_some() {
                action = result;
            }
        }
        action
    }

    /// 绘制成员摘要和操作按钮。`ui` 为成员卡片，`id` 为技能标识。
    fn card(&self, ui: &mut egui::Ui, id: &str) -> Option<Action> {
        ui.set_min_width(ui.available_width());
        let skill = self.skills.get(id);
        let (_, action) = egui::Sides::new().shrink_left().show(
            ui,
            |ui| {
                inline_title(ui, skill.map_or(self.missing, |skill| &skill.name), 0.7);
                self.tag_badges(ui, id);
            },
            |ui| {
                let remove = ui.add(
                    egui::Button::new(
                        egui::RichText::new(self.locale.text(Text::RemoveFromGroup))
                            .color(Palette::of(ui).muted),
                    )
                    .frame_when_inactive(false),
                );
                let details = ui.add_enabled(
                    skill.is_some(),
                    egui::Button::new(self.locale.text(Text::Details)),
                );
                if details.clicked()
                    && let Some(skill) = skill
                {
                    Some(Action::Details(skill.id.clone()))
                } else if remove.clicked() {
                    Some(Action::RemoveMember(id.into()))
                } else {
                    None
                }
            },
        );
        summary(ui, skill.map_or(id, |skill| &skill.description));
        action
    }

    /// 显示首个用户标签和其余标签的数量。`ui` 为摘要行，`id` 为技能标识。
    fn tag_badges(&self, ui: &mut egui::Ui, id: &str) {
        let mut names = self
            .tags
            .iter()
            .filter(|tag| tag.skill_ids.iter().any(|member| member == id))
            .map(|tag| tag.name.as_str());
        if let Some(first) = names.next() {
            let width = (ui.available_width() * 0.3).min(160.0);
            ui.scope(|ui| {
                ui.set_max_width(width);
                widgets::skill_badge(ui, first, widgets::SkillBadge::UserTag);
            });
            let rest: Vec<_> = names.collect();
            if !rest.is_empty() {
                ui.weak(format!("+{}", rest.len()))
                    .on_hover_text(rest.join("\n"));
            }
        }
    }
}
