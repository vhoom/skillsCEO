use super::{theme::Palette, widgets};
use crate::{
    app::SkillsCeoApp,
    domain::locale::{Locale, Text},
    infrastructure::{
        directories,
        management::{AgentOverlap, SkillChange},
    },
};
use eframe::egui::{self, RichText};
use std::path::PathBuf;

/// 展开受管目录及待处理变动。`app` 提供来源快照，`ui` 为设置区域。
pub(super) fn render(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    app.check_managed_changes(ui.ctx());
    let locale = app.preferences.locale;
    let busy = app.is_scanning() || app.is_file_operation_running();
    let mut sources = app
        .managed_directories
        .iter()
        .filter(|dir| dir.entry.move_to_center)
        .peekable();
    let count = locale
        .text(Text::ManagedSourceCount)
        .replace("{count}", &sources.clone().count().to_string());
    let mut apply = None;
    let mut open = None;
    let mut refresh = false;
    widgets::card(ui).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        egui::CollapsingHeader::new(
            RichText::new(format!("{} · {count}", locale.text(Text::SkillsManagement))).strong(),
        )
        .id_salt("managed_directory_overview")
        .default_open(true)
        .show(ui, |ui| {
            if sources.peek().is_none() {
                ui.weak(locale.text(if app.is_scanning() {
                    Text::CheckingChanges
                } else {
                    Text::ManageDirectoryHint
                }));
                return;
            }
            ui.horizontal_wrapped(|ui| {
                refresh = ui
                    .add_enabled(!busy, egui::Button::new(locale.text(Text::CheckChanges)))
                    .clicked();
                if busy {
                    ui.spinner();
                    ui.weak(
                        locale.text(app.file_operation_status().unwrap_or(Text::CheckingChanges)),
                    );
                }
            });
            for source in sources {
                ui.separator();
                let changes = &source.changes;
                egui::Sides::new().shrink_left().show(
                    ui,
                    |ui| {
                        ui.add(widgets::truncated_label(
                            RichText::new(&source.entry.name).strong(),
                        ))
                        .on_hover_text(&source.entry.name);
                    },
                    |ui| {
                        if !changes.pending.is_empty()
                            && ui
                                .add_enabled(
                                    !busy,
                                    egui::Button::new(locale.text(Text::MovePending)),
                                )
                                .clicked()
                        {
                            apply = Some(source.root.clone());
                        }
                    },
                );
                if ui
                    .scope(|ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                        ui.link(RichText::new(&source.entry.path).small())
                            .on_hover_text(&source.entry.path)
                            .clicked()
                    })
                    .inner
                {
                    open = Some(PathBuf::from(&source.entry.path));
                }
                if changes.pending.is_empty()
                    && changes.conflicts.is_empty()
                    && changes.errors.is_empty()
                {
                    ui.weak(locale.text(Text::NoPendingChanges));
                }
                change_list(ui, locale, Text::PendingSkills, &changes.pending);
                if !changes.conflicts.is_empty() {
                    change_list(ui, locale, Text::ConflictingSkills, &changes.conflicts);
                    if ui.link(locale.text(Text::OpenRepository)).clicked() {
                        open = Some(app.skills_center_path().to_owned());
                    }
                }
                if let Some(first) = changes.errors.first() {
                    ui.add(widgets::truncated_label(
                        RichText::new(first).small().color(Palette::of(ui).warning),
                    ))
                    .on_hover_text(changes.errors.join("\n"));
                }
            }
        });
    });
    if refresh {
        app.refresh(ui.ctx());
    }
    if let Some(root) = apply {
        app.move_managed_source(&root, ui.ctx());
    }
    if let Some(path) = open
        && let Err(error) = directories::open(&path)
    {
        app.notify(
            format!("{} · {error}", locale.text(Text::OpenDirectoryFailed)),
            true,
        );
    }
}

/// 显示变动数和目录名。`ui` 为目录行，`locale` 为语言，`label` 为计数词条，`items` 为待处理项。
fn change_list(ui: &mut egui::Ui, locale: Locale, label: Text, items: &[SkillChange]) {
    if items.is_empty() {
        return;
    }
    let count = locale
        .text(label)
        .replace("{count}", &items.len().to_string());
    let names: Vec<_> = items
        .iter()
        .filter_map(|item| {
            let name = item.folder.file_name()?.to_string_lossy();
            Some(if item.updated {
                format!("{} ({})", name, locale.text(Text::ContentUpdated))
            } else {
                name.into_owned()
            })
        })
        .collect();
    ui.add(widgets::truncated_label(format!(
        "{count} · {}",
        names.join(", ")
    )))
    .on_hover_text(names.join("\n"));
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
