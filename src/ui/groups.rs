mod form;
mod members;

pub(super) use form::group_form;

use super::{collection_menu, theme::Palette, widgets};
use crate::{
    app::{CollectionKind, Dialog, SkillsCeoApp},
    domain::{catalog::Collection, locale::Text},
};
use eframe::egui::{self, RichText};
use members::MemberList;

/// 分组卡片上触发的操作。
enum Action {
    Edit,
    AddToProject(usize),
    ApplyToAgent(collection_menu::AgentSelection),
    CopyToFolder,
    Details(String),
    RemoveMember(String),
    RemoveGroup,
}

/// 绘制创建栏和分组卡片。`app` 提供分组数据，`ui` 为页面容器，`frame` 为目录选择器父窗口。
pub fn render(app: &mut SkillsCeoApp, ui: &mut egui::Ui, frame: &eframe::Frame) {
    let locale = app.preferences.locale;
    super::chrome::page_header(ui, locale.text(Text::Groups), |ui| {
        if widgets::primary(ui, locale.text(Text::NewGroup)).clicked() {
            app.open_group_form(None);
        }
    });
    if app.preferences.groups.is_empty() {
        widgets::empty(ui, "▤", locale.text(Text::EmptyGroups), "");
        return;
    }

    ui.add_space(4.0);
    let members = MemberList::new(app);
    let mut pending = None;
    egui::ScrollArea::vertical()
        .id_salt("skill_groups")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (index, group) in app.preferences.groups.iter().enumerate() {
                ui.push_id(&group.name, |ui| {
                    widgets::card(ui).inner_margin(0).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        let mut expanded =
                            egui::collapsing_header::CollapsingState::load_with_default_open(
                                ui.ctx(),
                                ui.make_persistent_id("members"),
                                false,
                            );
                        if let Some(action) = header(ui, app, group, &members, &mut expanded) {
                            pending = Some((index, action));
                        }
                        expanded.show_body_unindented(ui, |ui| {
                            if group.skill_ids.is_empty() {
                                egui::Frame::new()
                                    .inner_margin(egui::Margin::symmetric(12, 6))
                                    .show(ui, |ui| {
                                        ui.weak(locale.text(Text::CollectionHint));
                                    });
                            } else if let Some(action) = members.show(ui, &group.skill_ids) {
                                pending = Some((index, action));
                            }
                        });
                    });
                });
            }
        });
    if let Some((index, action)) = pending {
        match action {
            Action::ApplyToAgent(selection) => {
                match members.documents(&app.preferences.groups[index].skill_ids) {
                    Ok(paths) => app.add_skill_documents(
                        paths,
                        &selection.agent,
                        selection.state,
                        selection.action,
                        ui.ctx(),
                    ),
                    Err(id) => {
                        app.notify(format!("{} · {id}", app.text(Text::SkillUnavailable)), true)
                    }
                }
            }
            Action::AddToProject(project) => {
                match members.documents(&app.preferences.groups[index].skill_ids) {
                    Ok(paths) => app.add_to_project(project, paths, ui.ctx()),
                    Err(id) => {
                        app.notify(format!("{} · {id}", app.text(Text::SkillUnavailable)), true)
                    }
                }
            }
            Action::CopyToFolder => {
                match members.documents(&app.preferences.groups[index].skill_ids) {
                    Ok(paths) => {
                        if let Some(root) = rfd::FileDialog::new()
                            .set_title(app.text(Text::CopyToFolder))
                            .set_parent(frame)
                            .pick_folder()
                        {
                            app.copy_to_folder(root, paths, ui.ctx());
                        }
                    }
                    Err(id) => {
                        app.notify(format!("{} · {id}", app.text(Text::SkillUnavailable)), true)
                    }
                }
            }
            Action::Edit => app.open_group_form(Some(index)),
            Action::Details(id) => app.dialog = Some(Dialog::Details(id)),
            Action::RemoveMember(id) => {
                app.set_collection_members(CollectionKind::Group, index, &[id], false);
            }
            Action::RemoveGroup => app.remove_collection(CollectionKind::Group, index),
        }
    }
}

/// 绘制组头并返回操作。`ui` 为卡片，`app` 为状态，`group` 为技能组，`members` 为成员索引，`expanded` 为展开状态。
fn header(
    ui: &mut egui::Ui,
    app: &SkillsCeoApp,
    group: &Collection,
    members: &MemberList<'_>,
    expanded: &mut egui::collapsing_header::CollapsingState,
) -> Option<Action> {
    let locale = app.preferences.locale;
    let can_copy = !app.is_file_operation_running() && !app.is_scanning();
    let palette = Palette::of(ui);
    egui::Frame::new()
        .fill(palette.inset)
        .corner_radius(egui::CornerRadius {
            nw: super::theme::metrics::RADIUS,
            ne: super::theme::metrics::RADIUS,
            sw: 0,
            se: 0,
        })
        .inner_margin(egui::Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let (_, action) = egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    expanded.show_toggle_button(ui, egui::collapsing_header::paint_default_icon);
                    if widgets::title_link(ui, &group.name, 0.75, None).clicked() {
                        expanded.toggle(ui);
                    }
                    widgets::badge(
                        ui,
                        &format!("{} {}", group.skill_ids.len(), locale.text(Text::Skills)),
                        true,
                    );
                },
                |ui| {
                    let remove = ui.button(locale.text(Text::RemoveGroup)).clicked();
                    let copy = ui
                        .add_enabled(
                            can_copy && !group.skill_ids.is_empty(),
                            egui::Button::new(locale.text(Text::CopyToFolder)),
                        )
                        .clicked();
                    let project = ui
                        .menu_button(locale.text(Text::AddProject), |ui| {
                            ui.set_width(200.0);
                            egui::ScrollArea::vertical()
                                .max_height(230.0)
                                .show(ui, |ui| {
                                    collection_menu::project_targets(
                                        ui,
                                        &app.preferences.projects,
                                        locale,
                                        can_copy && !group.skill_ids.is_empty(),
                                    )
                                })
                                .inner
                        })
                        .inner
                        .flatten();
                    let agent = ui
                        .add_enabled_ui(!group.skill_ids.is_empty(), |ui| {
                            ui.menu_button(locale.text(Text::ApplyToAgents), |ui| {
                                egui::ScrollArea::vertical()
                                    .max_height(230.0)
                                    .show(ui, |ui| match members.skills(&group.skill_ids) {
                                        Ok(skills) => {
                                            collection_menu::agent_targets(app, ui, &skills)
                                        }
                                        Err(id) => {
                                            ui.weak(format!(
                                                "{} · {id}",
                                                app.text(Text::SkillUnavailable)
                                            ));
                                            None
                                        }
                                    })
                                    .inner
                            })
                            .inner
                            .flatten()
                        })
                        .inner;
                    if ui.button(locale.text(Text::Edit)).clicked() {
                        Some(Action::Edit)
                    } else if copy {
                        Some(Action::CopyToFolder)
                    } else if remove {
                        Some(Action::RemoveGroup)
                    } else if let Some(selection) = agent {
                        Some(Action::ApplyToAgent(selection))
                    } else {
                        project.map(Action::AddToProject)
                    }
                },
            );
            summary(ui, &group.description);
            action
        })
        .inner
}

/// 绘制有宽度上限的标题。`ui` 为信息行，`name` 为名称，`fraction` 为所占最大宽度比例。
fn inline_title(ui: &mut egui::Ui, name: &str, fraction: f32) {
    let max_width = ui.available_width() * fraction;
    ui.scope(|ui| {
        ui.set_max_width(max_width);
        widgets::card_title(ui, name);
    });
}

/// 合并换行后在剩余宽度内显示单行说明。`ui` 为信息行，`description` 为说明文本。
fn summary(ui: &mut egui::Ui, description: &str) {
    if !description.is_empty() {
        let single_line = description
            .lines()
            .map(str::trim)
            .collect::<Vec<_>>()
            .join(" ");
        let text = RichText::new(single_line).color(Palette::of(ui).muted);
        ui.add(egui::Label::new(text).truncate())
            .on_hover_text(description);
    }
}
