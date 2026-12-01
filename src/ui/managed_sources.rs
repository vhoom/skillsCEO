use super::widgets;
use crate::{
    app::SkillsCeoApp,
    domain::locale::{Locale, Text},
    infrastructure::{
        directories,
        management::{AgentOverlap, Collected},
    },
};
use eframe::egui::{self, RichText};
use std::{path::PathBuf, sync::Arc};

/// 列出自动管理的目录。`app` 提供来源快照，`ui` 为设置区域。
pub(super) fn render(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    let locale = app.preferences.locale;
    let busy = app.is_busy();
    let sources: Vec<_> = app
        .auto_managed()
        .map(|dir| (dir.entry.name.clone(), dir.entry.path.clone()))
        .collect();
    let count = locale
        .text(Text::ManagedSourceCount)
        .replace("{count}", &sources.len().to_string());
    let mut open = None;
    widgets::card(ui).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        egui::Sides::new().shrink_left().show(
            ui,
            |ui| {
                ui.label(
                    RichText::new(format!("{} · {count}", locale.text(Text::SkillsManagement)))
                        .strong(),
                );
            },
            |ui| {
                if busy {
                    ui.spinner();
                    ui.weak(
                        locale.text(app.file_operation_status().unwrap_or(Text::CheckingChanges)),
                    );
                }
            },
        );
        if sources.is_empty() {
            ui.weak(locale.text(Text::ManageDirectoryHint));
        }
        for (name, path) in &sources {
            ui.separator();
            ui.add(widgets::truncated_label(RichText::new(name).strong()))
                .on_hover_text(name);
            if ui
                .scope(|ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    ui.link(RichText::new(path).small())
                        .on_hover_text(path)
                        .clicked()
                })
                .inner
            {
                open = Some(PathBuf::from(path));
            }
        }
    });
    open_directory(app, open);
}

/// 询问是否为收纳后的原目录创建目录联接。`app` 接收选择，`ui` 为弹窗，`items` 为已收纳的技能。
pub(super) fn release_dialog(app: &mut SkillsCeoApp, ui: &mut egui::Ui, items: Arc<[Collected]>) {
    let locale = app.preferences.locale;
    widgets::heading(ui, locale.text(Text::ReleaseTitle));
    ui.label(
        locale
            .text(Text::ReleaseBody)
            .replace("{count}", &items.len().to_string()),
    );
    egui::ScrollArea::vertical()
        .max_height(ui.ctx().content_rect().height() * 0.45)
        .show(ui, |ui| {
            for item in &*items {
                ui.add(
                    egui::Label::new(RichText::new(item.folder.to_string_lossy()).monospace())
                        .wrap(),
                )
                .on_hover_text(item.target.display().to_string());
            }
        });
    ui.add_space(8.0);
    let choice = ui
        .horizontal(|ui| {
            if super::dialog_buttons::cancel_clicked(ui, locale.text(Text::Cancel)) {
                app.dialog = None;
                return None;
            }
            if ui.button(locale.text(Text::DontLink)).clicked() {
                return Some(false);
            }
            widgets::primary(ui, locale.text(Text::CreateLink))
                .clicked()
                .then_some(true)
        })
        .inner;
    if let Some(link) = choice {
        app.release_collected(items, link, ui.ctx());
    }
}

/// 用系统程序打开目录并报告失败。`app` 接收提示，`path` 为待打开的目录。
fn open_directory(app: &mut SkillsCeoApp, path: Option<PathBuf>) {
    if let Some(path) = path
        && let Err(error) = directories::open(&path)
    {
        let message = format!("{} · {error}", app.text(Text::OpenDirectoryFailed));
        app.notify(message, true);
    }
}

/// 显示来源与 agent 目录的关系。`ui` 为列表行，`locale` 为语言，`mark` 为重叠状态。
pub(super) fn agent_mark(ui: &mut egui::Ui, locale: Locale, mark: AgentOverlap) {
    let text = match mark {
        AgentOverlap::None => return,
        AgentOverlap::Agent => Text::AgentSource,
        AgentOverlap::ContainsAgent => Text::ContainsAgentSource,
    };
    widgets::badge(ui, locale.text(text), false);
}
