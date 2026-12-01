use crate::{
    app::{ProjectView, SkillsCeoApp},
    domain::{
        catalog::ScanResult,
        locale::{Locale, Text},
    },
    ui::{theme::Palette, widgets},
};
use eframe::egui::{self, RichText};
use std::{
    io,
    path::{Path, PathBuf},
};

/// 项目指令面板的文件操作。
enum InstructionAction {
    Create,
    Edit,
    Copy(String),
}

/// 展示项目目录、已安装技能和指令正文。`app` 提供项目快照，`ui` 为详情栏。
pub(super) fn show(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    let Some(index) = app.selected_project_index() else {
        return;
    };
    let Some(selected) = &app.selected_project else {
        return;
    };
    let project = &app.preferences.projects[index];
    let locale = app.preferences.locale;
    let can_remove = !app.is_busy();
    let refresh = {
        let (_, refresh) = egui::Sides::new().shrink_left().show(
            ui,
            |ui| {
                widgets::card_title(ui, &project.name);
            },
            |ui| ui.button(locale.text(Text::Refresh)).clicked(),
        );
        ui.indent("project_root", |ui| {
            let path = project.root.display().to_string();
            ui.add(
                widgets::truncated_label(RichText::new(&path).color(Palette::of(ui).muted))
                    .selectable(true),
            )
            .on_hover_text(path);
        });
        refresh
    };
    let mut instruction_action = None;
    let mut removal = None;
    ui.push_id(&project.root, |ui| match &selected.view {
        ProjectView::Loading(_) => {
            ui.spinner();
        }
        ProjectView::Failed(error) => {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        ProjectView::Ready(contents) => {
            removal = skills(ui, locale, &project.root, &contents.skills, can_remove);
            instruction_action = instructions(ui, locale, &contents.instructions);
        }
    });
    if let Some((document, hash)) = removal {
        app.confirm_project_removal(&document, &hash);
    } else if refresh {
        app.select_project(index, ui.ctx());
    } else if let Some(action) = instruction_action {
        match action {
            InstructionAction::Create => app.add_project_agents_file(ui.ctx()),
            InstructionAction::Edit => app.edit_project_instructions(),
            InstructionAction::Copy(body) => {
                ui.ctx().copy_text(body);
                app.notify(locale.text(Text::Copied).into(), false);
            }
        }
    }
}

/// 列出技能并返回删除选择。`ui` 为详情栏，`locale` 为语言，`root` 为项目，`scan` 为快照，`can_remove` 为操作许可。
fn skills(
    ui: &mut egui::Ui,
    locale: Locale,
    root: &Path,
    scan: &ScanResult,
    can_remove: bool,
) -> Option<(PathBuf, String)> {
    let available = ui.available_height();
    let mut removal = None;
    ui.separator();
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            widgets::card_title(ui, locale.text(Text::ProjectSkills));
            widgets::badge(ui, &scan.skills.len().to_string(), true);
        });
        ui.indent("skills_body", |ui| {
            egui::ScrollArea::vertical()
                .id_salt("project_skills")
                .max_height(available * 0.42)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if scan.skills.is_empty() && scan.warnings.is_empty() {
                        ui.weak(locale.text(Text::EmptyProjectSkills));
                    }
                    for (index, skill) in scan.skills.iter().enumerate() {
                        if index > 0 {
                            ui.separator();
                        }
                        let (_, remove) = egui::Sides::new().shrink_left().show(
                            ui,
                            |ui| {
                                let name = ui.add(
                                    egui::Label::new(RichText::new(&skill.name).strong())
                                        .truncate()
                                        .show_tooltip_when_elided(skill.description.is_empty()),
                                );
                                if !skill.description.is_empty() {
                                    name.on_hover_ui(|ui| {
                                        ui.strong(&skill.name);
                                        ui.label(&skill.description);
                                    });
                                }
                            },
                            |ui| {
                                ui.add_enabled(
                                    can_remove,
                                    egui::Button::new(locale.text(Text::Delete)),
                                )
                                .clicked()
                            },
                        );
                        if remove {
                            removal = Some((skill.path.clone(), skill.hash.clone()));
                        }
                        let folder = skill.path.parent().unwrap_or(&skill.path);
                        let relative = folder.strip_prefix(root).unwrap_or(folder);
                        ui.add(widgets::truncated_label(
                            RichText::new(relative.display().to_string())
                                .small()
                                .color(Palette::of(ui).muted),
                        ))
                        .on_hover_text(folder.display().to_string());
                    }
                    for warning in &scan.warnings {
                        ui.colored_label(Palette::of(ui).warning, warning);
                    }
                });
        });
    });
    removal
}

/// 显示指令并返回选定操作。`ui` 为详情栏，`locale` 为语言，`content` 为文件读取结果。
fn instructions(
    ui: &mut egui::Ui,
    locale: Locale,
    content: &io::Result<Option<String>>,
) -> Option<InstructionAction> {
    ui.separator();
    ui.vertical(|ui| {
        let (_, (edit, copy)) = egui::Sides::new().shrink_left().show(
            ui,
            |ui| {
                widgets::card_title(ui, "AGENTS.md");
            },
            |ui| {
                ui.horizontal(|ui| {
                    let edit = matches!(content, Ok(Some(_)))
                        && ui.button(locale.text(Text::Edit)).clicked();
                    let copy = matches!(content, Ok(Some(body)) if !body.is_empty())
                        && ui.button(locale.text(Text::Copy)).clicked();
                    (edit, copy)
                })
                .inner
            },
        );
        ui.indent("instructions_body", |ui| match content {
            Ok(Some(body)) => {
                let body = body.trim_start_matches('\u{feff}');
                if body.is_empty() {
                    ui.weak(locale.text(Text::EmptyFile));
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("instructions")
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(RichText::new(body).monospace())
                                    .wrap()
                                    .selectable(true),
                            );
                        });
                }
                if edit {
                    Some(InstructionAction::Edit)
                } else {
                    copy.then(|| InstructionAction::Copy(body.to_owned()))
                }
            }
            Ok(None) => {
                ui.weak(locale.text(Text::FileAbsent));
                ui.button(locale.text(Text::AddAgentsFile))
                    .clicked()
                    .then_some(InstructionAction::Create)
            }
            Err(error) => {
                ui.colored_label(ui.visuals().error_fg_color, error.to_string());
                None
            }
        })
        .inner
    })
    .inner
}
