use super::{
    dialog_buttons::{cancel_clicked, default_clicked, take_enter},
    directory_name,
    theme::{Palette, metrics},
    widgets,
};
use crate::{
    app::{Dialog, SkillsCeoApp},
    domain::{catalog::Skill, locale::Text},
    infrastructure::removal::RemovalKind,
};
use eframe::egui::{self, RichText};

/// `app` 提供单一模态状态，`context` 为窗口；背景操作在模态显示时被阻止。
pub fn render(app: &mut SkillsCeoApp, context: &egui::Context) {
    if let Some(dialog) = app.dialog.clone() {
        let max_width = match &dialog {
            Dialog::DirectoryName(_)
            | Dialog::Group(_)
            | Dialog::NewProjectFolder { .. }
            | Dialog::PromptName(_)
            | Dialog::AgentReminder(_) => 440.0,
            Dialog::DeleteLocation(_)
            | Dialog::DeleteSkills(_)
            | Dialog::DeleteProjectSkill(_)
            | Dialog::DeleteJunctions(_)
            | Dialog::ConfirmAgentRemoval(_)
            | Dialog::ReleaseChoice(_)
            | Dialog::RemovePrompt => 580.0,
            _ => 780.0,
        };
        let can_close = !matches!(&dialog, Dialog::ProjectInstructions(form) if form.dirty())
            && !super::managed_sources::requires_choice(&dialog);
        let width = (context.content_rect().width() - 80.0).clamp(400.0, max_width);
        let palette = Palette::new(context.style().visuals.dark_mode);
        let modal = egui::Modal::new(egui::Id::new("skillsceo_dialog"))
            .frame(
                egui::Frame::new()
                    .fill(palette.surface)
                    .stroke(egui::Stroke::new(1.0_f32, palette.border))
                    .corner_radius(12)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 32,
                        spread: 0,
                        color: egui::Color32::from_black_alpha(36),
                    })
                    .inner_margin(24),
            )
            .show(context, |ui| {
                ui.set_width(width);
                match dialog {
                    Dialog::AgentReminder(message) => {
                        widgets::heading(ui, app.text(Text::AgentReminder));
                        egui::ScrollArea::vertical()
                            .max_height(context.content_rect().height() * 0.5)
                            .show(ui, |ui| {
                                ui.add(egui::Label::new(message).wrap().selectable(true));
                            });
                        if default_clicked(
                            widgets::primary(ui, app.text(Text::Close))
                                .on_hover_text("Enter / Esc"),
                        ) {
                            app.dialog = None;
                        }
                    }
                    Dialog::PromptName(form) => super::prompts::filename(app, ui, form),
                    Dialog::ReadPrompt(index) => {
                        let prompt = &app.prompts.files[index].prompt;
                        widgets::card_title(ui, &prompt.title);
                        egui::ScrollArea::vertical()
                            .max_height(context.content_rect().height() * 0.62)
                            .show(ui, |ui| {
                                if !prompt.description.is_empty() {
                                    ui.weak(&prompt.description);
                                }
                                ui.separator();
                                ui.add(egui::Label::new(&prompt.body).selectable(true).wrap());
                            });
                        ui.horizontal(|ui| {
                            if default_clicked(widgets::primary(ui, app.text(Text::CopyPrompt))) {
                                app.dialog = None;
                                app.copy_prompt(index, context);
                            } else if ui.button(app.text(Text::Close)).clicked() {
                                app.dialog = None;
                            }
                        });
                    }
                    Dialog::RemovePrompt => {
                        ui.heading(app.text(Text::DeletePromptFile));
                        if let Some(file) = app.prompts.original() {
                            ui.label(file.path.display().to_string());
                        }
                        if confirm_delete(app, ui) {
                            app.remove_prompt(context);
                            app.dialog = None;
                        }
                    }
                    Dialog::ProjectInstructions(form) => {
                        super::projects::edit_instructions(app, ui, form)
                    }
                    Dialog::DeleteProjectSkill(removal) => {
                        let title = match removal.location.kind {
                            RemovalKind::Folder => Text::DeleteFolder,
                            RemovalKind::Document => Text::DeleteDocument,
                            RemovalKind::DirectoryLink | RemovalKind::FileLink => Text::DeleteLink,
                        };
                        ui.heading(app.text(title));
                        ui.add(
                            egui::Label::new(
                                RichText::new(removal.location.path.to_string_lossy()).monospace(),
                            )
                            .wrap(),
                        );
                        if confirm_delete(app, ui) {
                            app.remove_project_skill(removal, context);
                        }
                    }
                    Dialog::DeleteLocation(removal) => {
                        let title = match removal.kind {
                            RemovalKind::Folder => Text::DeleteFolder,
                            RemovalKind::Document => Text::DeleteDocument,
                            RemovalKind::DirectoryLink | RemovalKind::FileLink => Text::DeleteLink,
                        };
                        ui.heading(app.text(title));
                        ui.add(
                            egui::Label::new(
                                RichText::new(removal.path.to_string_lossy()).monospace(),
                            )
                            .wrap(),
                        );
                        if confirm_delete(app, ui) {
                            app.remove_location(removal, context);
                        }
                    }
                    Dialog::DeleteSkills(entries) => {
                        ui.heading(
                            app.text(Text::ConfirmSkillsDelete)
                                .replace("{count}", &entries.len().to_string()),
                        );
                        egui::ScrollArea::vertical()
                            .max_height(context.content_rect().height() * 0.5)
                            .show(ui, |ui| {
                                for entry in &*entries {
                                    let kind = match entry.kind {
                                        RemovalKind::Folder => Text::DeleteFolder,
                                        RemovalKind::Document => Text::DeleteDocument,
                                        RemovalKind::DirectoryLink | RemovalKind::FileLink => {
                                            Text::DeleteLink
                                        }
                                    };
                                    ui.label(app.text(kind));
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(entry.path.to_string_lossy()).monospace(),
                                        )
                                        .wrap(),
                                    );
                                }
                            });
                        if confirm_delete(app, ui) {
                            app.remove_skills(entries, context);
                        }
                    }
                    Dialog::DeleteJunctions(entries) => {
                        ui.heading(
                            app.text(Text::ConfirmJunctions)
                                .replace("{count}", &entries.len().to_string()),
                        );
                        egui::ScrollArea::vertical()
                            .max_height(context.content_rect().height() * 0.5)
                            .show(ui, |ui| {
                                for entry in &*entries {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(entry.path().to_string_lossy())
                                                .monospace(),
                                        )
                                        .wrap(),
                                    )
                                    .on_hover_text(format!(
                                        "{} {}",
                                        app.text(Text::PointsTo),
                                        entry.target.display()
                                    ));
                                }
                            });
                        if confirm_delete(app, ui) {
                            app.remove_junctions(entries, context);
                        }
                    }
                    Dialog::ConfirmAgentRemoval(request) => {
                        ui.heading(app.text(Text::SoleCopyTitle));
                        ui.label(
                            app.text(Text::SoleCopyBody)
                                .replace("{agent}", &request.agent.name),
                        );
                        egui::ScrollArea::vertical()
                            .max_height(context.content_rect().height() * 0.5)
                            .show(ui, |ui| {
                                for folder in &request.sole_copies {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(folder.to_string_lossy()).monospace(),
                                        )
                                        .wrap(),
                                    );
                                }
                            });
                        if confirm_delete(app, ui) {
                            app.confirm_agent_request(request, context);
                        }
                    }
                    Dialog::ManagedChanges => super::managed_sources::changes_dialog(app, ui),
                    Dialog::ReleaseChoice(items) => {
                        super::managed_sources::release_dialog(app, ui, items)
                    }
                    Dialog::Group(form) => super::groups::group_form(app, ui, form),
                    Dialog::NewProjectFolder {
                        parent,
                        name,
                        error,
                    } => super::projects::new_folder(app, ui, parent, name, error),
                    Dialog::DirectoryName(form) => directory_name::render(app, ui, form),
                    Dialog::Details(id) => {
                        if let Some(skill) = app.skills.iter().find(|skill| skill.id == id).cloned()
                        {
                            details(app, ui, &skill);
                        } else {
                            app.dialog = None;
                        }
                    }
                    Dialog::Warnings => {
                        ui.label(
                            RichText::new(app.text(Text::ScanWarnings))
                                .size(metrics::PAGE_TITLE)
                                .strong(),
                        );
                        ui.add_space(12.0);
                        let mut manual = None;
                        egui::ScrollArea::vertical()
                            .max_height(440.0)
                            .show(ui, |ui| {
                                for warning in &app.warnings {
                                    let malformed = app
                                        .malformed_skills
                                        .iter()
                                        .find(|entry| entry.warning() == *warning);
                                    egui::Sides::new().shrink_left().show(
                                        ui,
                                        |ui| {
                                            ui.add(egui::Label::new(warning).wrap());
                                        },
                                        |ui| {
                                            if let Some(entry) = malformed
                                                && ui.button(app.text(Text::ManualImport)).clicked()
                                            {
                                                manual = Some(entry.path.clone());
                                            }
                                        },
                                    );
                                    ui.separator();
                                }
                            });
                        if let Some(document) = manual {
                            app.open_manual_import(Some(document));
                        }
                        if default_clicked(
                            widgets::primary(ui, app.text(Text::Close))
                                .on_hover_text("Enter / Esc"),
                        ) {
                            app.dialog = None;
                        }
                    }
                }
            });
        let can_close = can_close
            && !matches!(&app.dialog, Some(Dialog::ProjectInstructions(form)) if form.dirty());
        if modal.should_close() && can_close {
            app.dialog = None;
        }
    }
    if let Some(notice) = &app.notice {
        let dismissed = egui::Area::new(egui::Id::new("operation_notice"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::RIGHT_BOTTOM, [-18.0, -16.0])
            .show(context, |ui| {
                let palette = Palette::of(ui);
                let color = if notice.error {
                    ui.visuals().error_fg_color
                } else {
                    palette.success
                };
                let text = ui.fonts_mut(|fonts| {
                    fonts.layout(
                        notice.message.clone(),
                        egui::FontId::proportional(metrics::BODY),
                        palette.text,
                        340.0,
                    )
                });
                widgets::card(ui)
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        color.lerp_to_gamma(palette.surface, 0.5),
                    ))
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            let (rect, _) = ui
                                .allocate_exact_size(egui::Vec2::splat(23.0), egui::Sense::hover());
                            ui.painter().circle_filled(
                                rect.center(),
                                10.0,
                                color.lerp_to_gamma(palette.surface, 0.82),
                            );
                            super::icons::paint(
                                ui.painter(),
                                rect.center(),
                                if notice.error { "!" } else { "check" },
                                16.0,
                                color,
                            );
                            ui.vertical(|ui| {
                                ui.set_width(text.size().x.max(44.0));
                                egui::ScrollArea::vertical()
                                    .id_salt("notice_message")
                                    .max_height(context.content_rect().height() * 0.28)
                                    .show(ui, |ui| ui.add(egui::Label::new(text).selectable(true)));
                            });
                            widgets::icon_button(ui, "close", app.text(Text::Close)).clicked()
                        })
                        .inner
                    })
                    .inner
            })
            .inner;
        if dismissed {
            app.notice = None;
        }
    }
}

/// 绘制删除确认按钮。`app` 保存弹窗状态，`ui` 为确认区域。
fn confirm_delete(app: &mut SkillsCeoApp, ui: &mut egui::Ui) -> bool {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if cancel_clicked(ui, app.text(Text::Cancel)) {
            app.dialog = None;
            return false;
        }
        default_clicked(
            ui.button(RichText::new(app.text(Text::Delete)).color(ui.visuals().error_fg_color))
                .on_hover_text("Enter"),
        )
    })
    .inner
}

/// `app` 接收详情动作，`ui` 为模态容器，`skill` 是只读技能快照。
fn details(app: &mut SkillsCeoApp, ui: &mut egui::Ui, skill: &Skill) {
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(&skill.name)
                .size(metrics::PAGE_TITLE)
                .strong(),
        );
        widgets::directory_kind(ui, app.preferences.locale, &skill.directory_kind);
        widgets::skill_badge(
            ui,
            skill.source.label(app.preferences.locale),
            widgets::SkillBadge::Source,
        );
        for group in app
            .preferences
            .groups
            .iter()
            .filter(|group| group.skill_ids.contains(&skill.hash))
        {
            widgets::group_badge(ui, group);
        }
        for tag in app
            .preferences
            .tags
            .iter()
            .filter(|tag| tag.skill_ids.contains(&skill.hash))
        {
            widgets::skill_badge(ui, &tag.name, widgets::SkillBadge::UserTag);
        }
        widgets::right_label(ui, "SKILL.md");
    });
    ui.label(RichText::new(&skill.description).color(Palette::of(ui).muted));
    ui.add_space(8.0);
    ui.label(
        RichText::new(skill.path.to_string_lossy())
            .small()
            .monospace()
            .color(Palette::of(ui).muted),
    );
    ui.separator();
    ui.label(RichText::new(app.text(Text::SkillDocument)).strong());
    let height = (ui.ctx().content_rect().height() - 340.0).clamp(160.0, 500.0);
    let document = egui::ScrollArea::vertical()
        .id_salt("skill_document")
        .max_height(height)
        .show(ui, |ui| {
            let mut document = skill.markdown.as_ref();
            // &str 的 TextBuffer 是只读，仍允许选择和复制原文。
            ui.add(
                egui::TextEdit::multiline(&mut document)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(f32::INFINITY),
            )
        })
        .inner;
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if widgets::primary(ui, app.text(Text::Copy)).clicked() {
            ui.ctx().copy_text(skill.markdown.to_string());
            app.notify(app.text(Text::Copied).into(), false);
        }
        if ui.button(app.text(Text::OpenFile)).clicked()
            && let Err(error) = crate::infrastructure::directories::open(&skill.path)
        {
            app.notify(format!("{}: {error}", app.text(Text::OpenFailed)), true);
        }
        if default_clicked(
            ui.button(app.text(Text::Close))
                .on_hover_text("Enter / Esc"),
        ) || (document.has_focus() && take_enter(ui.ctx()))
        {
            app.dialog = None;
        }
    });
}
