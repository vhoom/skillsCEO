use super::{
    theme::{self, Palette, metrics},
    widgets,
};
use crate::{
    app::{SettingsPage, SkillsCeoApp},
    domain::{
        directory::{DirectoryRole, SkillOperation},
        locale::{Locale, Text},
        preferences::ThemeMode,
    },
};
use eframe::egui::{self, RichText};

/// 绘制设置。`app` 为状态，`ui` 为容器，`frame` 为父窗口。
pub fn render(app: &mut SkillsCeoApp, ui: &mut egui::Ui, frame: &eframe::Frame) {
    super::chrome::page_header(ui, app.text(Text::Settings), |_| {});
    super::chrome::index_pane(ui, "settings_index", 174.0, |ui| {
        for (page, key) in [
            (SettingsPage::General, Text::General),
            (SettingsPage::Skills, Text::SkillDirectories),
            (SettingsPage::Agents, Text::AgentDirectories),
            (SettingsPage::About, Text::About),
        ] {
            let entry = egui::Button::selectable(app.settings_page == page, app.text(key))
                .min_size(egui::vec2(ui.available_width(), metrics::CONTROL_HEIGHT));
            if ui.add(entry).clicked() {
                app.settings_page = page;
            }
        }
    });
    ui.vertical(|ui| {
        egui::ScrollArea::vertical()
            .id_salt(("settings_content", app.settings_page as u8))
            .auto_shrink([false, false])
            .show(ui, |ui| match app.settings_page {
                SettingsPage::General => general(app, ui),
                SettingsPage::Skills => directories(app, ui, frame, DirectoryRole::Skills),
                SettingsPage::Agents => directories(app, ui, frame, DirectoryRole::Agents),
                SettingsPage::About => about(app, ui),
            })
    });
}

/// `app` 接收语言与主题变更，`ui` 为基础设置区域。
fn general(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    let old_locale = app.preferences.locale;
    let old_theme = app.preferences.theme;
    widgets::card(ui).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        egui::Sides::new().shrink_left().show(
            ui,
            |ui| {
                widgets::card_title(ui, old_locale.text(Text::Language));
            },
            |ui| {
                egui::ComboBox::from_id_salt("locale")
                    .width(270.0)
                    .selected_text(app.preferences.locale.label())
                    .show_ui(ui, |ui| {
                        for locale in [Locale::ZhCn, Locale::EnUs] {
                            ui.selectable_value(
                                &mut app.preferences.locale,
                                locale,
                                locale.label(),
                            );
                        }
                    })
            },
        );
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(6.0);
        setting_title(ui, app.text(Text::Appearance));
        ui.horizontal_wrapped(|ui| {
            for (mode, key, dark) in [
                (ThemeMode::Light, Text::Light, false),
                (ThemeMode::Dark, Text::Dark, true),
                (ThemeMode::System, Text::System, ui.visuals().dark_mode),
            ] {
                let selected = app.preferences.theme == mode;
                let palette = Palette::new(dark);
                let width = ((ui.max_rect().width() - 16.0) / 3.0).clamp(96.0, 172.0);
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(width, 96.0), egui::Sense::click());
                ui.painter()
                    .rect_filled(rect, metrics::RADIUS, palette.background);
                ui.painter().rect_stroke(
                    rect,
                    metrics::RADIUS,
                    egui::Stroke::new(
                        if response.has_focus() || response.hovered() || selected {
                            2.0_f32
                        } else {
                            1.0_f32
                        },
                        if response.has_focus() || response.hovered() || selected {
                            Palette::of(ui).accent
                        } else {
                            Palette::of(ui).border
                        },
                    ),
                    egui::StrokeKind::Inside,
                );
                let preview = rect.shrink(12.0);
                let bar = egui::Rect::from_min_size(preview.min, egui::vec2(preview.width(), 9.0));
                ui.painter().rect_filled(bar, 1, palette.inset);
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(bar.min, egui::vec2(9.0, 9.0)),
                    1,
                    palette.accent,
                );
                for row in 0..3 {
                    let start = preview.min + egui::vec2(0.0, 15.0 + row as f32 * 10.0);
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(start, egui::vec2(preview.width(), 8.0)),
                        1,
                        palette.surface,
                    );
                    ui.painter().line_segment(
                        [
                            start + egui::vec2(4.0, 4.0),
                            start + egui::vec2(42.0 - 6.0 * row as f32, 4.0),
                        ],
                        egui::Stroke::new(1.5_f32, palette.muted),
                    );
                }
                let label = app.text(key);
                ui.painter().text(
                    rect.center_bottom() - egui::vec2(0.0, 19.0),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(13.0),
                    palette.text,
                );
                if selected {
                    let check = rect.right_top() + egui::vec2(-14.0, 14.0);
                    ui.painter().circle_filled(check, 8.0, palette.accent);
                    super::icons::paint(ui.painter(), check, "check", 13.0, palette.on_accent);
                }
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::SelectableLabel,
                        ui.is_enabled(),
                        selected,
                        label,
                    )
                });
                if response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    app.preferences.theme = mode;
                }
            }
        });
    });
    if old_locale != app.preferences.locale || old_theme != app.preferences.theme {
        theme::set_mode(ui.ctx(), app.preferences.theme);
        app.save();
    }
}

/// 管理目录。`app` 为状态，`ui` 为容器，`frame` 为父窗口，`role` 为目录用途。
fn directories(
    app: &mut SkillsCeoApp,
    ui: &mut egui::Ui,
    frame: &eframe::Frame,
    role: DirectoryRole,
) {
    match role {
        DirectoryRole::Skills => super::managed_sources::render(app, ui),
        DirectoryRole::Agents => skill_operation(app, ui),
    }
    ui.add_space(12.0);
    let entries = app.preferences.directories(role).to_vec();
    if directory_header(app, ui, role, entries.len())
        && let Some(path) =
            crate::infrastructure::directories::choose(frame, app.text(Text::AddDirectory))
    {
        app.begin_add_directory(role, &path, ui.ctx());
    }
    ui.add_space(8.0);
    if entries.is_empty() && role == DirectoryRole::Agents {
        ui.label(RichText::new(app.text(Text::NoAgents)).color(Palette::of(ui).muted));
    }
    let mut remove = None;
    let mut toggle = None;
    let mut collect = None;
    let locale = app.preferences.locale;
    let busy = app.is_file_operation_running();
    let scanning = app.is_scanning();
    if !entries.is_empty() {
        widgets::card(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 3.0;
            for (index, directory) in entries.iter().enumerate() {
                let center = role == DirectoryRole::Skills && index == 0;
                if index > 0 {
                    ui.separator();
                }
                ui.push_id(index, |ui| {
                    let manage_label = app.managed_source(&directory.path).map(|source| {
                        if source.entry.move_to_center {
                            Text::StopManagement
                        } else {
                            Text::ManageDirectory
                        }
                    });
                    let collect_root = app
                        .managed_source(&directory.path)
                        .map(|source| source.root.clone());
                    egui::Sides::new().shrink_left().show(
                        ui,
                        |ui| {
                            widgets::icon(ui, "▱");
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    ui.add(widgets::truncated_label(
                                        RichText::new(&directory.name).strong(),
                                    ))
                                    .on_hover_text(&directory.name);
                                    if ui
                                        .add_enabled_ui(!app.is_file_operation_running(), |ui| {
                                            widgets::icon_button(
                                                ui,
                                                "edit",
                                                app.text(Text::RenameDirectory),
                                            )
                                        })
                                        .inner
                                        .clicked()
                                    {
                                        app.begin_rename_directory(role, &directory.path);
                                    }
                                    if role == DirectoryRole::Skills
                                        && let Some(source) = app.managed_source(&directory.path)
                                    {
                                        super::managed_sources::agent_mark(
                                            ui,
                                            app.preferences.locale,
                                            source.agent,
                                        );
                                    }
                                });
                                directory_path(app, ui, &directory.path, center);
                            });
                        },
                        |ui| {
                            if center {
                                ui.weak(locale.text(Text::SkillsCenterDirectory));
                                return;
                            }
                            if ui
                                .add_enabled(
                                    !busy && !scanning,
                                    egui::Button::new(locale.text(Text::Remove)),
                                )
                                .clicked()
                            {
                                remove = Some(directory.clone());
                            }
                            if let Some(label) = manage_label
                                && ui
                                    .add_enabled(
                                        !scanning && !busy,
                                        egui::Button::new(locale.text(label)),
                                    )
                                    .clicked()
                            {
                                toggle = Some(&directory.path);
                            }
                            if let Some(root) = &collect_root
                                && ui
                                    .add_enabled(
                                        !scanning && !busy,
                                        egui::Button::new(locale.text(Text::CollectOnce)),
                                    )
                                    .clicked()
                            {
                                collect = Some(root.clone());
                            }
                        },
                    );
                });
            }
        });
    }
    if let Some(entry) = remove {
        app.dialog = Some(crate::app::Dialog::RemovePreference(
            crate::app::PreferenceRemoval::Directory(role, entry),
        ));
    } else if let Some(path) = toggle {
        app.toggle_management(path, ui.ctx());
    } else if let Some(root) = collect {
        app.collect_once(&root, ui.ctx());
    }
}

/// 显示目录路径。`app` 提供中心目录和打开失败提示，`ui` 为列表行，`path` 为路径，`center` 标识中心目录。
fn directory_path(app: &mut SkillsCeoApp, ui: &mut egui::Ui, path: &str, center: bool) {
    let label = RichText::new(path).small();
    if center {
        ui.scope(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            let link = ui
                .add(egui::Link::new(
                    label.monospace().color(Palette::of(ui).accent),
                ))
                .on_hover_text(app.text(Text::OpenDirectory));
            if link.clicked()
                && let Err(error) =
                    crate::infrastructure::directories::open(app.skills_center_path())
            {
                app.notify(
                    format!("{}: {error}", app.text(Text::OpenDirectoryFailed)),
                    true,
                );
            }
        });
    } else {
        ui.add(egui::Label::new(label.color(Palette::of(ui).muted)).truncate());
    }
}

/// 绘制设置项标题。`ui` 为容器，`title` 为操作或设置名称。
fn setting_title(ui: &mut egui::Ui, title: &str) {
    ui.label(RichText::new(title).font(theme::display(metrics::TITLE)));
    ui.add_space(4.0);
}

/// 绘制目录区标题与添加入口。`app` 为状态，`ui` 为容器，`role` 为用途，`count` 为目录数量；返回是否添加。
fn directory_header(
    app: &SkillsCeoApp,
    ui: &mut egui::Ui,
    role: DirectoryRole,
    count: usize,
) -> bool {
    ui.horizontal(|ui| {
        let key = match role {
            DirectoryRole::Skills => Text::SkillSources,
            DirectoryRole::Agents => Text::AgentTargets,
        };
        ui.label(RichText::new(app.text(key)).size(metrics::TITLE).strong());
        ui.label(
            RichText::new(format!("{count} {}", app.text(Text::DirectoriesCount)))
                .small()
                .color(Palette::of(ui).muted),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled_ui(!app.is_file_operation_running(), |ui| {
                widgets::primary(ui, app.text(Text::AddDirectory))
            })
            .inner
            .clicked()
        })
        .inner
    })
    .inner
}

/// 选择技能添加策略。`app` 为持久化状态，`ui` 为设置容器。
fn skill_operation(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    let previous = app.preferences.agent_skill_operation;
    let locale = app.preferences.locale;
    widgets::card(ui).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        setting_title(ui, locale.text(Text::SkillOperation));
        ui.horizontal_wrapped(|ui| {
            for (operation, key) in [
                (SkillOperation::Copy, Text::CopySkill),
                (SkillOperation::Link, Text::CreateSkillLink),
            ] {
                ui.radio_value(
                    &mut app.preferences.agent_skill_operation,
                    operation,
                    locale.text(key),
                );
            }
        });
        if app.preferences.agent_skill_operation == SkillOperation::Link {
            ui.weak(locale.text(Text::LinkRequiresManaged));
        }
    });
    if previous != app.preferences.agent_skill_operation {
        app.save();
    }
}

/// `app` 提供地区文本，`ui` 为关于页；介绍应用和本地存储位置。
fn about(app: &SkillsCeoApp, ui: &mut egui::Ui) {
    widgets::card(ui).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        super::brand::show(ui, 64.0);
        ui.add_space(8.0);
        ui.label(
            RichText::new(crate::domain::APP_NAME)
                .size(metrics::TITLE)
                .strong(),
        );
        widgets::badge(
            ui,
            &format!("{} {}", app.text(Text::Version), crate::domain::APP_VERSION),
            true,
        );
        ui.add_space(14.0);
        ui.label(app.text(Text::AboutBody));
        ui.add_space(16.0);
        ui.separator();
        ui.add_space(10.0);
        ui.label(RichText::new("Rust + egui").color(Palette::of(ui).muted));
        ui.label(
            RichText::new(app.preferences_path().to_string_lossy())
                .monospace()
                .small()
                .color(Palette::of(ui).muted),
        );
    });
}
