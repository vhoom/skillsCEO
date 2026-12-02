use super::{
    chrome, icons,
    theme::{Palette, metrics},
    widgets,
};
use crate::{
    app::{ImportStage, SkillsCeoApp},
    domain::locale::Text,
    infrastructure::import::ImportAnalysis,
};
use eframe::egui::{self, Align, RichText, Sense, Stroke};

/// 绘制拖放导入页面。`app` 保存导入状态，`ui` 为页面，`frame` 为文件选择器父窗口。
pub(super) fn render(app: &mut SkillsCeoApp, ui: &mut egui::Ui, frame: &eframe::Frame) {
    chrome::page_header(ui, app.text(Text::ImportSkills), |_| {});
    let footer_height = 34.0;
    let body_height = (ui.available_height() - footer_height).max(0.0);
    egui::ScrollArea::vertical()
        .id_salt("import_page")
        .max_height(body_height)
        .auto_shrink([false, false])
        .show(ui, |ui| contents(app, ui, frame));
    let spacer = (ui.available_height() - footer_height).max(0.0);
    ui.add_space(spacer);
    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
        let mut enabled = app.import_overwrite();
        let label = app.text(Text::ImportOverwrite).to_owned();
        let hint = app.text(Text::ImportOverwriteHint).to_owned();
        if ui
            .add_enabled(
                app.import_stage().is_none() && !app.is_busy(),
                egui::Checkbox::new(&mut enabled, label),
            )
            .on_hover_text(hint)
            .changed()
        {
            app.set_import_overwrite(enabled);
        }
    });
}

/// 绘制来源选择和会话记录。`app` 为导入状态，`ui` 为滚动区域，`frame` 为文件选择器父窗口。
fn contents(app: &mut SkillsCeoApp, ui: &mut egui::Ui, frame: &eframe::Frame) {
    let palette = Palette::of(ui);
    let stage = app.import_stage();
    let hovered = stage.is_none() && ui.ctx().input(|input| !input.raw.hovered_files.is_empty());
    let stroke = if hovered {
        Stroke::new(2.0_f32, palette.accent)
    } else {
        Stroke::new(metrics::CARD_BORDER, palette.border)
    };
    let fill = if hovered {
        palette.accent_soft
    } else {
        palette.surface
    };
    let mut browse = false;
    let mut browse_folder = false;
    egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(metrics::RADIUS)
        .inner_margin(24)
        .show(ui, |ui| {
            let width = ui.available_width();
            ui.set_min_width(width);
            ui.allocate_ui_with_layout(
                egui::vec2(width, 250.0),
                egui::Layout::top_down(Align::Center),
                |ui| {
                    ui.add_space(24.0);
                    let (icon, _) = ui.allocate_exact_size(egui::vec2(44.0, 44.0), Sense::hover());
                    icons::paint(ui.painter(), icon.center(), "↓", 34.0, palette.accent);
                    ui.add_space(10.0);
                    let headline = if hovered {
                        app.text(Text::ImportDropActive)
                    } else {
                        app.text(Text::ImportSourceHint)
                    };
                    ui.label(
                        RichText::new(headline)
                            .font(super::theme::display(metrics::TITLE))
                            .strong(),
                    );
                    ui.add_space(8.0);
                    match stage {
                        Some(ImportStage::Preparing) => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(app.text(Text::PreparingImport));
                            });
                        }
                        Some(ImportStage::Review) => {
                            ui.weak(app.text(Text::ImportConfirmHint));
                        }
                        Some(ImportStage::Installing) => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(app.text(Text::ImportingSkills));
                            });
                        }
                        None => {
                            ui.add_enabled_ui(!app.is_busy(), |ui| {
                                ui.horizontal(|ui| {
                                    let group_width =
                                        widgets::button_width(ui, app.text(Text::ImportBrowseZip))
                                            + widgets::button_width(
                                                ui,
                                                app.text(Text::ImportBrowseFolder),
                                            )
                                            + ui.spacing().item_spacing.x;
                                    ui.add_space(
                                        ((ui.available_width() - group_width) / 2.0).max(0.0),
                                    );
                                    browse = widgets::primary(ui, app.text(Text::ImportBrowseZip))
                                        .clicked();
                                    browse_folder =
                                        ui.button(app.text(Text::ImportBrowseFolder)).clicked();
                                });
                            });
                            ui.weak(app.text(Text::ImportConfirmHint));
                        }
                    }
                },
            );
        });
    if browse
        && let Some(paths) = rfd::FileDialog::new()
            .set_title(app.text(Text::ImportBrowseZip))
            .set_parent(frame)
            .add_filter("ZIP archives", &["zip"])
            .pick_files()
    {
        app.prepare_import(paths, ui.ctx());
    }
    if browse_folder
        && let Some(paths) = rfd::FileDialog::new()
            .set_title(app.text(Text::ImportBrowseFolder))
            .set_parent(frame)
            .pick_folders()
    {
        app.prepare_import(paths, ui.ctx());
    }
    history(app, ui);
}

/// 绘制本次运行的识别记录。`app` 为导入状态，`ui` 为页面容器。
fn history(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    if app.import_history.is_empty() {
        return;
    }
    ui.add_space(16.0);
    widgets::heading(ui, app.text(Text::ImportHistory));
    let reviewing = app.import_stage() == Some(ImportStage::Review);
    for index in (0..app.import_history.len()).rev() {
        let record = &app.import_history[index];
        ui.push_id(index, |ui| {
            widgets::card(ui).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(app.text(record.status));
                if reviewing && index + 1 == app.import_history.len() {
                    ui.weak(app.text(Text::ImportPreflightHint));
                }
                for package in &record.packages {
                    ui.separator();
                    widgets::card_title(ui, &package.name);
                    for skill in &package.skills {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("• {}", skill.name));
                            ui.label(
                                RichText::new(format!(
                                    "SHA-256 {}",
                                    skill.hash.chars().take(12).collect::<String>()
                                ))
                                .monospace()
                                .weak(),
                            )
                            .on_hover_text(&skill.hash);
                        });
                        ui.add(
                            egui::Label::new(format!(
                                "{}: {}",
                                app.text(Text::ImportSourceDirectory),
                                skill.source.display()
                            ))
                            .wrap()
                            .selectable(true),
                        );
                        let (label, detail, error) = match &skill.analysis {
                            ImportAnalysis::New(path) => (
                                Text::ImportWillAdd,
                                format!(
                                    "{}: {}",
                                    app.text(Text::ImportTargetDirectory),
                                    path.display()
                                ),
                                false,
                            ),
                            ImportAnalysis::Present(path) => (
                                Text::ImportAlreadyPresent,
                                format!(
                                    "{}: {}",
                                    app.text(Text::ImportTargetDirectory),
                                    path.display()
                                ),
                                false,
                            ),
                            ImportAnalysis::Replace(path) => (
                                Text::ImportWillReplace,
                                format!(
                                    "{}: {}",
                                    app.text(Text::ImportTargetDirectory),
                                    path.display()
                                ),
                                true,
                            ),
                            ImportAnalysis::Conflict { target, previous } => {
                                let mut detail = format!(
                                    "{}: {}",
                                    app.text(Text::ImportTargetDirectory),
                                    target.display()
                                );
                                if let Some(previous) = previous {
                                    detail.push_str(&format!(
                                        " · {}: {}",
                                        app.text(Text::ImportConflictingSource),
                                        previous.display()
                                    ));
                                }
                                (Text::ImportConflict, detail, true)
                            }
                            ImportAnalysis::Failed { reason, target } => (
                                Text::ImportAnalysisFailed,
                                format!(
                                    "{}: {} · {reason}",
                                    app.text(Text::ImportTargetDirectory),
                                    target.display()
                                ),
                                true,
                            ),
                        };
                        let text = format!("{} · {detail}", app.text(label));
                        let color = if error {
                            ui.visuals().error_fg_color
                        } else {
                            Palette::of(ui).muted
                        };
                        ui.add(
                            egui::Label::new(RichText::new(text).color(color))
                                .wrap()
                                .selectable(true),
                        );
                    }
                    if package.skills.is_empty() {
                        ui.weak(app.text(Text::ImportNoSkills));
                    }
                    for warning in &package.warnings {
                        ui.colored_label(ui.visuals().error_fg_color, warning);
                    }
                }
                if let Some(result) = &record.result {
                    ui.add(egui::Label::new(result).wrap().selectable(true));
                }
            });
        });
        if reviewing && index + 1 == app.import_history.len() {
            confirmation(app, ui);
        }
    }
}

/// 在分析结果后绘制确认操作。`app` 为导入状态，`ui` 为页面容器。
fn confirmation(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    let count: usize = app
        .import_packages()
        .iter()
        .map(|package| package.skills.len())
        .sum();
    ui.horizontal(|ui| {
        let enabled = count > 0 && !app.is_busy();
        let label = app
            .text(Text::ImportConfirmCount)
            .replace("{count}", &count.to_string());
        if ui
            .add_enabled_ui(enabled, |ui| widgets::primary(ui, &label))
            .inner
            .clicked()
        {
            app.confirm_import(ui.ctx());
        }
        if ui.button(app.text(Text::Cancel)).clicked() {
            app.cancel_import();
        }
    });
    if let Some(error) = app.import_error() {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
}
