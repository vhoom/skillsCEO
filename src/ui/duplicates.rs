use super::{skill_selection, widgets};
use crate::{
    app::SkillsCeoApp,
    domain::{
        locale::{Locale, Text},
        skill_index::SkillLocation,
    },
};
use eframe::egui::{self, RichText};
use std::{collections::BTreeSet, path::PathBuf};

/// 取匹配技能中出现多次的内容哈希，按技能名称排序。`app` 为目录快照，`matches` 为匹配列表下标。
pub(super) fn matching(app: &SkillsCeoApp, matches: &[usize]) -> Vec<String> {
    let visible: BTreeSet<_> = matches
        .iter()
        .map(|&i| app.skills[i].hash.as_str())
        .collect();
    let use_snapshot = app.skills.is_empty()
        && app.is_scanning()
        && app.search.trim().is_empty()
        && app.source_filter.is_none()
        && app.group_filter.is_none()
        && app.tag_filter.is_none()
        && !app.favorites_only;
    let mut groups: Vec<_> = app
        .skill_index
        .by_sha256
        .iter()
        .filter(|(hash, skill)| {
            skill.locations.len() > 1
                && (visible.contains(hash.as_str())
                    || (use_snapshot
                        && skill.locations.keys().any(|path| {
                            app.preferences
                                .skill_directories
                                .iter()
                                .any(|dir| path.starts_with(&dir.path))
                        })))
        })
        .collect();
    groups.sort_by_cached_key(|(_, skill)| skill.name.to_lowercase());
    groups.into_iter().map(|(hash, _)| hash.clone()).collect()
}

/// 按文档展示重复位置。`app` 为索引和操作状态，`ui` 为列表，`hashes` 为内容哈希，`opened_at` 为进入视图的帧号。
pub(super) fn render(app: &mut SkillsCeoApp, ui: &mut egui::Ui, hashes: &[String], opened_at: u64) {
    if hashes.is_empty() {
        widgets::empty(ui, "⌕", app.text(Text::NoDuplicates), "");
        return;
    }
    let locale = app.preferences.locale;
    let can_delete = !app.is_scanning() && !app.is_file_operation_running();
    let mut selected = None;
    egui::ScrollArea::vertical()
        .id_salt(("duplicate_skills", opened_at))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            for hash in hashes {
                let record = &app.skill_index.by_sha256[hash];
                let has_selection = record
                    .locations
                    .keys()
                    .any(|path| app.selected_paths.contains(path));
                widgets::list_row(ui, has_selection, |ui| {
                    let mut group =
                        egui::collapsing_header::CollapsingState::load_with_default_open(
                            ui.ctx(),
                            ui.make_persistent_id((opened_at, hash)),
                            false,
                        );
                    let title_left = ui
                        .horizontal(|ui| {
                            group.show_toggle_button(
                                ui,
                                egui::collapsing_header::paint_default_icon,
                            );
                            let header = skill_selection::title(
                                ui,
                                &mut app.selected_paths,
                                hash,
                                record.locations.keys(),
                                &record.name,
                                |ui| {
                                    ui.add(
                                        widgets::truncated_label(RichText::new(&record.name).font(
                                            super::theme::display(super::theme::metrics::TITLE),
                                        ))
                                        .sense(egui::Sense::click()),
                                    )
                                    .on_hover_ui(|ui| {
                                        ui.label(&record.name);
                                        ui.weak(format!("SHA-256  {hash}"));
                                    })
                                },
                            );
                            if header.clicked() {
                                group.toggle(ui);
                            }
                            widgets::right_label(
                                ui,
                                &format!(
                                    "{} {}",
                                    record.locations.len(),
                                    locale.text(Text::Locations)
                                ),
                            );
                            header.rect.left()
                        })
                        .inner;
                    group.show_body_unindented(ui, |ui| {
                        let gutter = ui.spacing().icon_width + ui.spacing().item_spacing.x;
                        skill_selection::below_title(ui, title_left - gutter, |ui| {
                            for (path, location) in &record.locations {
                                if location_row(
                                    ui,
                                    locale,
                                    path,
                                    location,
                                    can_delete,
                                    &mut app.selected_paths,
                                ) {
                                    selected = Some((hash, path.clone()));
                                }
                            }
                        });
                    });
                });
            }
        });
    if let Some((hash, document)) = selected {
        app.confirm_removal(&document, hash);
    }
}

/// 绘制一个出现位置。`ui` 为行容器，`locale` 为语言，`path` 为文档，`location` 为来源，`can_delete` 控制删除按钮，`selected` 保存勾选的路径。
fn location_row(
    ui: &mut egui::Ui,
    locale: Locale,
    path: &PathBuf,
    location: &SkillLocation,
    can_delete: bool,
    selected: &mut BTreeSet<PathBuf>,
) -> bool {
    let (_, clicked) = egui::Sides::new().shrink_left().show(
        ui,
        |ui| {
            let label = path.to_string_lossy();
            ui.vertical(|ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(ui.spacing().icon_width + ui.spacing().item_spacing.x);
                    widgets::skill_badge(
                        ui,
                        location.source.label(locale),
                        widgets::SkillBadge::Source,
                    );
                    widgets::directory_kind(ui, locale, &location.kind);
                });
                ui.horizontal(|ui| {
                    skill_selection::title(
                        ui,
                        selected,
                        path,
                        std::iter::once(path),
                        &label,
                        |ui| {
                            ui.add(
                                egui::Label::new(RichText::new(label.as_ref()).monospace().small())
                                    .wrap()
                                    .selectable(true),
                            )
                        },
                    );
                });
            });
        },
        |ui| {
            ui.add_enabled(can_delete, egui::Button::new(locale.text(Text::Delete)))
                .clicked()
        },
    );
    clicked
}
