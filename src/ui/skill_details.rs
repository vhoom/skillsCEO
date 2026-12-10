use super::{
    dialog_buttons::{default_clicked, take_enter},
    theme::{Palette, metrics},
    widgets,
};
use crate::{
    app::SkillsCeoApp,
    domain::{catalog::Skill, locale::Text},
};
use eframe::egui::{self, RichText};

/// 绘制可滚动的技能文档与固定操作栏。`app` 接收动作，`ui` 为弹窗，`skill` 为技能快照。
pub(super) fn show(app: &mut SkillsCeoApp, ui: &mut egui::Ui, skill: &Skill) {
    let locale = app.preferences.locale;
    let palette = Palette::of(ui);
    let (_, close) = egui::Sides::new().shrink_left().show(
        ui,
        |ui| {
            ui.add(widgets::truncated_label(
                RichText::new(&skill.name)
                    .size(metrics::PAGE_TITLE)
                    .strong(),
            ))
            .on_hover_text(&skill.name);
        },
        |ui| default_clicked(widgets::icon_button(ui, "close", locale.text(Text::Close))),
    );
    let height = (ui.ctx().content_rect().height() - 186.0).clamp(140.0, 560.0);
    let document = egui::ScrollArea::vertical()
        .id_salt(("skill_document", &skill.id))
        .max_height(height)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                widgets::directory_kind(ui, locale, &skill.directory_kind);
                widgets::skill_badge(ui, skill.source.label(locale), widgets::SkillBadge::Source);
                for group in app
                    .preferences
                    .groups
                    .iter()
                    .filter(|g| g.skill_ids.contains(&skill.hash))
                {
                    widgets::group_badge(ui, group);
                }
                for tag in app
                    .preferences
                    .tags
                    .iter()
                    .filter(|t| t.skill_ids.contains(&skill.hash))
                {
                    widgets::skill_badge(ui, &tag.name, widgets::SkillBadge::UserTag);
                }
            });
            if !skill.description.is_empty() {
                ui.label(&skill.description);
            }
            ui.add(
                egui::Label::new(
                    RichText::new(skill.path.to_string_lossy())
                        .small()
                        .monospace()
                        .color(palette.muted),
                )
                .wrap()
                .selectable(true),
            );
            ui.separator();
            ui.strong("SKILL.md");
            let mut markdown = skill.markdown.as_ref();
            ui.add(
                egui::TextEdit::multiline(&mut markdown)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(f32::INFINITY),
            )
        })
        .inner;
    ui.separator();
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if widgets::primary(ui, locale.text(Text::CopySkillDocument)).clicked() {
            ui.ctx().copy_text(skill.markdown.to_string());
            app.notify(locale.text(Text::Copied).into(), false);
        }
        if ui.button(locale.text(Text::OpenFile)).clicked() {
            app.open_skill_file(&skill.path);
        }
    });
    if close || (document.has_focus() && take_enter(ui.ctx())) {
        app.dialog = None;
    }
}
