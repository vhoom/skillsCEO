use super::{
    batch_actions,
    skill_actions::ActionLayout,
    skill_selection, tag_manager,
    theme::{Palette, metrics},
    widgets,
};
use crate::{
    app::{Dialog, Page, SettingsPage, SkillsCeoApp},
    domain::{
        catalog::{Skill, SkillSource},
        locale::Text,
    },
};
use eframe::egui::{self, RichText};
use std::{collections::BTreeSet, path::PathBuf};

/// `app` 包含筛选状态和技能快照，`ui` 为主内容区域。
pub fn render(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    let mut sources: BTreeSet<_> = app
        .skills
        .iter()
        .map(|skill| skill.source.clone())
        .collect();
    let source_count = sources.len();
    sources.insert(SkillSource::Repository);
    let sources: Vec<_> = sources.into_iter().collect();
    toolbar(app, ui, &sources);
    let matches = matching_indices(app);
    let duplicates = super::duplicates::matching(app, &matches);
    let paths: BTreeSet<PathBuf> = if app.duplicate_view.is_some() {
        duplicates
            .iter()
            .flat_map(|hash| app.skill_index.by_sha256[hash].locations.keys().cloned())
            .collect()
    } else {
        matches
            .iter()
            .map(|&index| app.skills[index].path.clone())
            .collect()
    };
    app.selected_paths.retain(|path| paths.contains(path));
    summary(
        app,
        ui,
        matches.len(),
        source_count,
        duplicates.len(),
        &paths,
    );
    if app.is_scanning()
        && app.skills.is_empty()
        && (app.duplicate_view.is_none() || duplicates.is_empty())
    {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(app.text(Text::Loading));
        });
    } else if let Some(opened_at) = app.duplicate_view {
        super::duplicates::render(app, ui, &duplicates, opened_at);
    } else if app.skills.is_empty() {
        widgets::empty(
            ui,
            "▦",
            app.text(Text::NoSkills),
            app.text(Text::NoSkillsHelp),
        );
        if super::chrome::empty_action(ui, app.text(Text::SkillDirectories)) {
            app.page = Page::Settings;
            app.settings_page = SettingsPage::Skills;
        }
    } else if matches.is_empty() {
        widgets::empty(ui, "⌕", app.text(Text::NoResults), "");
        if super::chrome::empty_action(ui, app.text(Text::ClearFilters)) {
            app.clear_filters();
        }
    } else {
        let width = ui.available_width()
            - ui.spacing().scroll.allocated_width()
            - metrics::CARD_PADDING as f32 * 2.0;
        let actions = ActionLayout::new(app, ui, width);
        ui.spacing_mut().item_spacing.y = 12.0;
        egui::ScrollArea::vertical()
            .id_salt("skill_cards")
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .show_rows(
                ui,
                actions.content_height()
                    + 2.0 * (f32::from(metrics::ROW_INSET) + metrics::CARD_BORDER),
                matches.len(),
                |ui, rows| {
                    let mut expanded_menu = None;
                    for &index in &matches[rows] {
                        let skill = app.skills[index].clone();
                        if let Some(rect) = ui
                            .push_id(&skill.id, |ui| skill_row(app, ui, &skill, &actions))
                            .inner
                        {
                            expanded_menu = Some(rect);
                        }
                    }
                    if let Some(rect) = expanded_menu {
                        // 最后一张卡片下方也需要留出展开列表的滚动空间。
                        ui.expand_to_include_y(rect.bottom());
                        if rect.bottom() > ui.clip_rect().bottom() {
                            ui.scroll_to_rect_animation(
                                rect,
                                None,
                                egui::style::ScrollAnimation::none(),
                            );
                        }
                    }
                },
            );
    }
}

/// `app` 提供操作状态，`ui` 为容器，`sources` 为来源选项；搜索、筛选和列表操作集中在同一功能栏。
fn toolbar(app: &mut SkillsCeoApp, ui: &mut egui::Ui, sources: &[SkillSource]) {
    let filters = (
        app.source_filter.clone(),
        app.group_filter.clone(),
        app.tag_filter.clone(),
        app.favorites_only,
    );
    ui.vertical(|ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            tag_manager::render(app, ui);
            let search_width = (ui.max_rect().width() * 0.32).clamp(214.0, 380.0);
            let locale = app.preferences.locale;
            if super::chrome::search(
                ui,
                &mut app.search,
                locale.text(Text::Search),
                search_width,
                locale,
                app.dialog.is_none() && !app.tag_manager_open,
            ) {
                app.selected_paths.clear();
            }
            filter(
                ui,
                "source_filter",
                &mut app.source_filter,
                sources,
                app.preferences.locale.text(Text::AllSources),
                92.0,
                |source| source.label(locale),
            );
            let groups = app
                .preferences
                .groups
                .iter()
                .map(|group| group.name.clone())
                .collect::<Vec<_>>();
            filter(
                ui,
                "group_filter",
                &mut app.group_filter,
                &groups,
                app.preferences.locale.text(Text::AllGroups),
                100.0,
                String::as_str,
            );
            let tags = app
                .preferences
                .tags
                .iter()
                .map(|tag| tag.name.clone())
                .collect::<Vec<_>>();
            filter(
                ui,
                "tag_filter",
                &mut app.tag_filter,
                &tags,
                app.preferences.locale.text(Text::AllTags),
                86.0,
                String::as_str,
            );
            ui.toggle_value(
                &mut app.favorites_only,
                format!("☆ {}", app.preferences.locale.text(Text::Favorites)),
            );
            let filtered = !app.search.is_empty()
                || app.source_filter.is_some()
                || app.group_filter.is_some()
                || app.tag_filter.is_some()
                || app.favorites_only
                || app.duplicate_view.is_some();
            if ui
                .add_enabled(filtered, egui::Button::new(app.text(Text::ClearFilters)))
                .clicked()
            {
                app.clear_filters();
            }
        });
        if app.selected_paths.len() >= 2 {
            ui.horizontal_wrapped(|ui| batch_actions::toolbar(app, ui));
        }
    });
    if filters
        != (
            app.source_filter.clone(),
            app.group_filter.clone(),
            app.tag_filter.clone(),
            app.favorites_only,
        )
    {
        app.selected_paths.clear();
    }
}

/// 绘制当前列表的选择操作。`app` 保存选择，`ui` 为容器，`paths` 为当前筛选结果的文档路径。
fn selection_controls(app: &mut SkillsCeoApp, ui: &mut egui::Ui, paths: &BTreeSet<PathBuf>) {
    ui.add_enabled_ui(
        !paths.is_empty() && !app.is_scanning() && !app.is_file_operation_running(),
        |ui| {
            if ui.button(app.text(Text::SelectAll)).clicked() {
                app.selected_paths = paths.clone();
            }
            if ui.button(app.text(Text::InvertSelection)).clicked() {
                app.selected_paths = paths.difference(&app.selected_paths).cloned().collect();
            }
        },
    );
}

/// 显示统计和列表入口。`app` 为状态，`ui` 为容器，`matched`、`sources`、`duplicates` 为匹配技能、来源和重复文档数。
fn summary(
    app: &mut SkillsCeoApp,
    ui: &mut egui::Ui,
    matched: usize,
    sources: usize,
    duplicates: usize,
    paths: &BTreeSet<PathBuf>,
) {
    let palette = Palette::of(ui);
    egui::Frame::new()
        .fill(palette.surface)
        .corner_radius(metrics::RADIUS)
        .stroke(egui::Stroke::new(1.0_f32, palette.border))
        .inner_margin(egui::Margin::symmetric(12, 5))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} / {} {}",
                        matched,
                        app.skills.len(),
                        app.text(Text::Skills)
                    ))
                    .small()
                    .color(palette.text),
                );
                ui.label(
                    RichText::new(format!("{} {}", sources, app.text(Text::Sources)))
                        .small()
                        .color(palette.muted),
                );
                ui.label(
                    RichText::new(format!(
                        "{} {}",
                        app.preferences.favorites.len(),
                        app.text(Text::Favorites)
                    ))
                    .small()
                    .color(palette.muted),
                );
                let label = app
                    .text(Text::DuplicateSkills)
                    .replace("{count}", &duplicates.to_string());
                let mut link = RichText::new(label).small().color(palette.accent);
                if app.duplicate_view.is_some() {
                    link = link.strong().underline();
                }
                let response = ui.add(egui::Link::new(link));
                let response = if app.duplicate_view.is_some() {
                    response.on_hover_text(app.text(Text::BackToSkills))
                } else {
                    response.on_hover_text(app.text(Text::DuplicateView))
                };
                if response.clicked() {
                    app.selected_paths.clear();
                    app.duplicate_view = app
                        .duplicate_view
                        .is_none()
                        .then(|| ui.ctx().cumulative_frame_nr());
                }
                selection_controls(app, ui, paths);
                if !app.selected_paths.is_empty() {
                    let label = app
                        .text(if app.duplicate_view.is_some() {
                            Text::SelectedPaths
                        } else {
                            Text::SelectedSkills
                        })
                        .replace("{count}", &app.selected_paths.len().to_string());
                    if ui
                        .button(format!("{label} ×"))
                        .on_hover_text(app.text(Text::ClearSelection))
                        .clicked()
                    {
                        app.selected_paths.clear();
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            !app.is_scanning() && !app.is_file_operation_running(),
                            egui::Button::new(app.text(Text::Refresh)),
                        )
                        .clicked()
                    {
                        app.refresh(ui.ctx());
                    }
                    if app.is_scanning() && !app.skills.is_empty() {
                        ui.spinner();
                    }
                    if app.duplicate_view.is_some()
                        && ui.button(app.text(Text::BackToSkills)).clicked()
                    {
                        app.selected_paths.clear();
                        app.duplicate_view = None;
                    }
                    if !app.warnings.is_empty() {
                        let message = RichText::new(format!(
                            "{} · {}",
                            app.text(Text::ScanWarnings),
                            app.warnings.len()
                        ))
                        .small()
                        .color(palette.warning);
                        if ui
                            .add(egui::Link::new(message))
                            .on_hover_text(app.text(Text::Details))
                            .clicked()
                        {
                            app.dialog = Some(Dialog::Warnings);
                        }
                    }
                });
            });
        });
}

/// 绘制筛选栏。`ui` 为容器，`id` 为控件标识，`value` 为选择，`options` 为候选项，`all` 为全部文案，`width` 为宽度，`label` 提供选项文字。
fn filter<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    id: &str,
    value: &mut Option<T>,
    options: &[T],
    all: &str,
    width: f32,
    label: impl Fn(&T) -> &str,
) {
    if ui.available_size_before_wrap().x < width {
        ui.end_row();
    }
    egui::ComboBox::from_id_salt(id)
        .width(width)
        .truncate()
        .selected_text(value.as_ref().map_or(all, &label))
        .show_ui(ui, |ui| {
            ui.selectable_value(value, None, all);
            for option in options {
                ui.selectable_value(value, Some(option.clone()), label(option));
            }
        });
}

/// `app` 包含组合筛选条件，返回符合条件的技能下标。
fn matching_indices(app: &SkillsCeoApp) -> Vec<usize> {
    let query = app.search.trim().to_lowercase();
    app.skills
        .iter()
        .enumerate()
        .filter_map(|(index, skill)| {
            let matches_text = query.is_empty()
                || skill.name.to_lowercase().contains(&query)
                || skill.description.to_lowercase().contains(&query)
                || skill.path.to_string_lossy().to_lowercase().contains(&query);
            let in_collection =
                |filter: &Option<String>, collections: &[crate::domain::catalog::Collection]| {
                    filter.as_ref().is_none_or(|name| {
                        collections.iter().any(|collection| {
                            &collection.name == name && collection.skill_ids.contains(&skill.hash)
                        })
                    })
                };
            (matches_text
                && app
                    .source_filter
                    .as_ref()
                    .is_none_or(|source| source == &skill.source)
                && in_collection(&app.group_filter, &app.preferences.groups)
                && in_collection(&app.tag_filter, &app.preferences.tags)
                && (!app.favorites_only || app.preferences.favorites.contains(&skill.hash)))
            .then_some(index)
        })
        .collect()
}

/// 绘制技能索引行并返回展开区域。`app` 接收动作，`ui` 为列表行，`skill` 为快照，`actions` 为按钮布局。
fn skill_row(
    app: &mut SkillsCeoApp,
    ui: &mut egui::Ui,
    skill: &Skill,
    actions: &ActionLayout,
) -> Option<egui::Rect> {
    widgets::list_row(ui, app.selected_paths.contains(&skill.path), |ui| {
        ui.set_min_height(actions.content_height());
        let mut title_left = ui.next_widget_position().x;
        let expanded_menu = ui
            .horizontal(|ui| {
                let width =
                    (ui.available_width() - actions.width() - ui.spacing().item_spacing.x).max(0.0);
                title_left = ui
                    .allocate_ui_with_layout(
                        egui::vec2(width, metrics::CONTROL_HEIGHT),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| skill_heading(app, ui, skill),
                    )
                    .inner;
                actions.render(app, ui, skill)
            })
            .inner;
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), metrics::DESCRIPTION_HEIGHT),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_height(metrics::DESCRIPTION_HEIGHT);
                skill_selection::below_title(ui, title_left, |ui| {
                    widgets::skill_description(ui, &skill.description)
                });
            },
        );
        actions.render_agents(app, ui, skill);
        expanded_menu
    })
}

/// 绘制名称及来源并返回标题左缘。`app` 保存选择状态，`ui` 为标题行，`skill` 为技能。
fn skill_heading(app: &mut SkillsCeoApp, ui: &mut egui::Ui, skill: &Skill) -> f32 {
    ui.horizontal(|ui| {
        let title = skill_selection::title(
            ui,
            &mut app.selected_paths,
            &skill.id,
            std::iter::once(&skill.path),
            &skill.name,
            |ui| widgets::title_link(ui, &skill.name, 0.48, None),
        );
        if title.clicked() {
            app.dialog = Some(Dialog::Details(skill.id.clone()));
        }
        widgets::directory_kind(ui, app.preferences.locale, &skill.directory_kind);
        widgets::skill_badge(
            ui,
            skill.source.label(app.preferences.locale),
            widgets::SkillBadge::Source,
        );
        // 标签较多时展示首个，其余在详情里查看，保持卡片高度一致。
        widgets::group_badges(ui, &app.preferences.groups, &skill.hash);
        if let Some(tag) = app
            .preferences
            .tags
            .iter()
            .find(|tag| tag.skill_ids.contains(&skill.hash))
        {
            widgets::skill_badge(ui, &tag.name, widgets::SkillBadge::UserTag);
        }
        title.rect.left()
    })
    .inner
}
