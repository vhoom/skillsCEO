use super::{
    chrome,
    theme::{Palette, metrics},
    widgets,
};
use crate::{
    app::{Page, SkillsCeoApp},
    domain::locale::Text,
};
use eframe::egui::{self, RichText};

/// 绘制异常入口列表与手动填写区。`app` 为扫描和草稿状态，`ui` 为页面容器。
pub(super) fn render(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    let locale = app.preferences.locale;
    chrome::page_header(ui, locale.text(Text::ManualImport), |ui| {
        if ui
            .add_enabled(
                !app.is_scanning() && !app.is_file_operation_running(),
                egui::Button::new(locale.text(Text::Refresh)),
            )
            .clicked()
        {
            app.manual_import.error = None;
            app.refresh(ui.ctx());
        }
        if ui.button(locale.text(Text::BackToSkills)).clicked() {
            app.page = Page::Library;
        }
    });
    if app.malformed_skills.is_empty() {
        if app.is_scanning() {
            ui.spinner();
            ui.label(locale.text(Text::Loading));
        } else {
            widgets::empty(ui, "file", locale.text(Text::NoMalformedSkills), "");
        }
        return;
    }
    if !app
        .malformed_skills
        .iter()
        .any(|entry| Some(&entry.path) == app.manual_import.selected.as_ref())
    {
        app.manual_import.selected = Some(app.malformed_skills[0].path.clone());
    }
    let selected = chrome::index_pane(ui, "manual_skill_index", 248.0, |ui| {
        widgets::card_title(ui, locale.text(Text::MalformedSkills));
        ui.separator();
        let mut selected = None;
        egui::ScrollArea::vertical()
            .id_salt("malformed_skill_list")
            .show(ui, |ui| {
                for entry in &app.malformed_skills {
                    let name = entry
                        .path
                        .parent()
                        .and_then(|folder| folder.file_name())
                        .unwrap_or_default()
                        .to_string_lossy();
                    let active = Some(&entry.path) == app.manual_import.selected.as_ref();
                    if ui
                        .add_sized(
                            [ui.available_width(), metrics::CONTROL_HEIGHT],
                            egui::Button::selectable(active, name.as_ref()).truncate(),
                        )
                        .on_hover_text(format!("{}\n{}", entry.path.display(), entry.error))
                        .clicked()
                    {
                        selected = Some(entry.path.clone());
                    }
                }
            });
        selected
    });
    if let Some(selected) = selected {
        app.manual_import.selected = Some(selected);
        app.manual_import.error = None;
    }
    editor(app, ui);
}

/// 绘制名字、描述和只读原文。`app` 为选择及提交状态，`ui` 为右侧区域。
fn editor(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    let Some(skill) = app
        .malformed_skills
        .iter()
        .find(|entry| Some(&entry.path) == app.manual_import.selected.as_ref())
        .cloned()
    else {
        return;
    };
    let locale = app.preferences.locale;
    let idle = !app.is_scanning() && !app.is_file_operation_running();
    let mut import = None;
    widgets::card(ui).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        ui.add(widgets::truncated_label(
            RichText::new(skill.path.display().to_string())
                .small()
                .color(Palette::of(ui).muted),
        ))
        .on_hover_text(skill.path.display().to_string());
        ui.add(
            egui::Label::new(
                RichText::new(&skill.error)
                    .small()
                    .color(Palette::of(ui).warning),
            )
            .wrap(),
        );
        ui.label(locale.text(Text::ManualImportHint));
        let draft = app
            .manual_import
            .drafts
            .entry(skill.path.clone())
            .or_default();
        ui.strong(format!("{} *", locale.text(Text::ManualSkillName)));
        ui.add(egui::TextEdit::singleline(&mut draft.name).desired_width(f32::INFINITY));
        ui.strong(format!("{} *", locale.text(Text::Description)));
        ui.add(
            egui::TextEdit::multiline(&mut draft.description)
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        );
        if ui
            .add_enabled_ui(idle && draft.is_complete(), |ui| {
                widgets::primary(ui, locale.text(Text::ManualImport))
            })
            .inner
            .clicked()
        {
            import = Some(draft.clone());
        }
        if let Some(error) = &app.manual_import.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        ui.separator();
        widgets::card_title(ui, locale.text(Text::SkillPreview));
        let height = ui.available_height().max(80.0);
        egui::ScrollArea::vertical()
            .id_salt(("malformed_skill_preview", &skill.path))
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut markdown = skill.markdown.as_ref();
                ui.add(
                    egui::TextEdit::multiline(&mut markdown)
                        .font(egui::TextStyle::Monospace)
                        .desired_width(f32::INFINITY)
                        .min_size(egui::vec2(0.0, height)),
                );
            });
    });
    if let Some(metadata) = import
        && let Err(error) = app.import_manual_skill(&skill, &metadata, ui.ctx())
    {
        app.manual_import.error = Some(error);
    }
}
