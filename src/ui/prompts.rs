mod editor;
mod files;
mod form;
pub(super) use form::unsaved;

use super::{theme::Palette, widgets};
use crate::infrastructure::prompts::PromptFile;
use crate::{
    app::{Dialog, PromptRoute, PromptSort, SkillsCeoApp},
    domain::locale::{Locale, Text},
};
use eframe::egui;

/// 宫格卡片触发的操作。
enum CardAction {
    Read,
    Copy,
    Edit,
}

/// 绘制提示词模式及当前视图。`app` 为应用状态，`ui` 为页面容器。
pub fn render(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    if app.is_removing_prompt() {
        ui.disable();
    }
    let locale = app.preferences.locale;
    if app.prompts.editor.is_some() {
        editor::show(app, ui);
    } else {
        super::chrome::page_header(ui, locale.text(Text::PromptLibrary), |ui| {
            if widgets::primary(ui, locale.text(Text::NewPrompt)).clicked() {
                app.navigate_prompt(PromptRoute::New, ui.ctx());
            }
        });
        browse(app, ui);
    }
}

/// 绘制提示词搜索、排列依据及方向。`app` 提供浏览条件，`ui` 为工具栏。
fn toolbar(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    let locale = app.preferences.locale;
    let shortcuts = app.dialog.is_none();
    let browser = &mut app.prompts.browser;
    let (query_changed, sort_changed) = egui::Sides::new().shrink_left().show(
        ui,
        |ui| {
            super::chrome::search(
                ui,
                &mut browser.query,
                locale.text(Text::PromptSearch),
                ui.available_width().min(480.0),
                locale,
                shortcuts,
            )
        },
        |ui| {
            let previous = (browser.sort, browser.descending);
            if ui
                .button(locale.text(if browser.descending {
                    Text::Descending
                } else {
                    Text::Ascending
                }))
                .clicked()
            {
                browser.descending = !browser.descending;
            }
            let options = [
                (PromptSort::Name, Text::SortName),
                (PromptSort::Modified, Text::SortModified),
                (PromptSort::Size, Text::SortSize),
            ];
            let label = match browser.sort {
                PromptSort::Name => Text::SortName,
                PromptSort::Modified => Text::SortModified,
                PromptSort::Size => Text::SortSize,
            };
            egui::ComboBox::from_id_salt("prompt_sort")
                .selected_text(locale.text(label))
                .show_ui(ui, |ui| {
                    for (key, label) in options {
                        if ui
                            .selectable_value(&mut browser.sort, key, locale.text(label))
                            .changed()
                        {
                            browser.descending = key != PromptSort::Name;
                        }
                    }
                });
            ui.label(locale.text(Text::SortBy));
            previous != (browser.sort, browser.descending)
        },
    );
    ui.add_space(7.0);
    if query_changed || sort_changed {
        app.prompts.refresh_browser();
    }
}

/// 在宫格内显示符合查询的文件。`app` 提供文件和复制操作，`ui` 为浏览区域。
fn browse(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    let locale = app.preferences.locale;
    let has_files = app
        .prompts
        .order
        .iter()
        .any(|&index| !app.prompts.is_template(index));
    if has_files {
        toolbar(app, ui);
    }
    let files = &app.prompts.files;
    let indices = &app.prompts.visible;
    if indices.is_empty() {
        widgets::empty(
            ui,
            "≡",
            locale.text(if !has_files {
                Text::EmptyPrompts
            } else {
                Text::NoMatchingPrompts
            }),
            "",
        );
        if has_files && super::chrome::empty_action(ui, locale.text(Text::ClearSearch)) {
            app.prompts.browser.query.clear();
            app.prompts.refresh_browser();
        }
        return;
    }
    let gap = ui.spacing().item_spacing.x;
    let columns = ((ui.available_width() + gap) / (250.0 + gap))
        .floor()
        .max(1.0) as usize;
    let preview_height = ui.text_style_height(&egui::TextStyle::Body) * 3.0;
    let mut chosen = None;
    egui::ScrollArea::vertical()
        .id_salt("prompt_grid")
        .show(ui, |ui| {
            for row in indices.chunks(columns) {
                ui.columns(columns, |cells| {
                    for (&index, cell) in row.iter().zip(cells) {
                        let file = &files[index];
                        if let Some(action) = cell
                            .push_id(&file.path, |ui| card(ui, file, locale, preview_height))
                            .inner
                        {
                            chosen = Some((index, action));
                        }
                    }
                });
            }
        });
    if let Some((index, action)) = chosen {
        match action {
            CardAction::Read => app.dialog = Some(Dialog::ReadPrompt(index)),
            CardAction::Copy => app.copy_prompt(index, ui.ctx()),
            CardAction::Edit => app.navigate_prompt(PromptRoute::Edit(index), ui.ctx()),
        }
    }
}

/// 绘制摘要及卡片操作。`ui` 为网格单元，`file` 为提示词文件，`locale` 为语言，`height` 为预览区高度。
fn card(ui: &mut egui::Ui, file: &PromptFile, locale: Locale, height: f32) -> Option<CardAction> {
    let prompt = &file.prompt;
    widgets::card(ui)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let title = ui
                .horizontal(|ui| {
                    widgets::icon(ui, "file");
                    widgets::title_link(ui, &prompt.title, 1.0, Some(locale.text(Text::Edit)))
                        .clicked()
                })
                .inner;
            ui.add_space(3.0);
            let mut elided = false;
            ui.indent("preview", |ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_min_height(height);
                        let rows = if prompt.description.is_empty() {
                            3
                        } else {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.add(widgets::truncated_label(&prompt.description))
                                .on_hover_text(&prompt.description);
                            2
                        };
                        let excerpt: String = prompt.body.chars().take(480).collect();
                        elided = excerpt.len() < prompt.body.len();
                        let mut job = egui::text::LayoutJob::simple(
                            excerpt,
                            egui::TextStyle::Body.resolve(ui.style()),
                            Palette::of(ui).muted,
                            ui.available_width(),
                        );
                        job.wrap.max_rows = rows;
                        let text = ui.fonts_mut(|fonts| fonts.layout_job(job));
                        elided |= text.elided;
                        ui.label(text);
                    },
                );
            });
            ui.separator();
            let (_, action) = egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    let size = if file.bytes < 1024 {
                        format!("{} B", file.bytes)
                    } else {
                        format!("{:.1} KiB", file.bytes as f64 / 1024.0)
                    };
                    ui.label(
                        egui::RichText::new(format!("TXT  ·  {size}"))
                            .monospace()
                            .small()
                            .color(Palette::of(ui).muted),
                    );
                },
                |ui| {
                    let copy =
                        widgets::icon_button(ui, "copy", locale.text(Text::CopyPrompt)).clicked();
                    let edit = widgets::icon_button(ui, "edit", locale.text(Text::Edit)).clicked();
                    let read = elided && ui.link(locale.text(Text::ReadPrompt)).clicked();
                    if copy {
                        Some(CardAction::Copy)
                    } else if edit {
                        Some(CardAction::Edit)
                    } else if read {
                        Some(CardAction::Read)
                    } else {
                        None
                    }
                },
            );
            action.or(title.then_some(CardAction::Edit))
        })
        .inner
}
