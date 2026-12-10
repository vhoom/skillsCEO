use crate::{
    app::{Dialog, PromptRoute, SkillsCeoApp},
    domain::locale::Text,
    ui::{
        icons,
        theme::{Palette, metrics},
        widgets,
    },
};
use eframe::egui;

/// 资源管理器中一行触发的操作。
enum RowAction {
    Open,
    Delete,
}

/// 绘制资源管理器：提示词和模板分组、新建入口、修改标记与悬停删除。`app` 提供文件与草稿，`ui` 为侧栏。
pub(super) fn sidebar(app: &mut SkillsCeoApp, ui: &mut egui::Ui) -> Option<PromptRoute> {
    let mut next = None;
    widgets::card_title(ui, app.text(Text::PromptFiles));
    ui.add_space(metrics::ROW_INSET.into());
    let editor = app.prompts.editor.as_ref();
    let active = editor.and_then(|e| e.original);
    let draft = editor
        .filter(|e| e.original.is_none())
        .map(|e| e.is_template);
    let dirty = app.prompts.dirty();
    let mut delete = None;
    egui::ScrollArea::vertical()
        .id_salt("prompt_files")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (template, label, create, route) in [
                (
                    false,
                    Text::PromptSection,
                    Text::NewPrompt,
                    PromptRoute::New,
                ),
                (
                    true,
                    Text::TemplateLabel,
                    Text::NewTemplate,
                    PromptRoute::NewTemplate,
                ),
            ] {
                let group: Vec<_> = app
                    .prompts
                    .order
                    .iter()
                    .copied()
                    .filter(|&index| app.prompts.is_template(index) == template)
                    .collect();
                let id = ui.make_persistent_id(("prompt_group", template));
                egui::collapsing_header::CollapsingState::load_with_default_open(
                    ui.ctx(),
                    id,
                    true,
                )
                .show_header(ui, |ui| {
                    egui::Sides::new().shrink_left().show(
                        ui,
                        |ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} · {}",
                                    app.text(label),
                                    group.len()
                                ))
                                .small()
                                .color(Palette::of(ui).muted),
                            );
                        },
                        |ui| {
                            if widgets::icon_button(ui, "plus", app.text(create)).clicked() {
                                next = Some(route);
                            }
                        },
                    );
                })
                .body(|ui| {
                    if draft == Some(template) {
                        let name = editor
                            .map(|e| e.name.trim())
                            .filter(|name| !name.is_empty())
                            .unwrap_or(app.text(Text::UntitledPrompt));
                        row(ui, name, true, dirty, false, app);
                    }
                    if group.is_empty() && draft != Some(template) {
                        ui.weak(app.text(if template {
                            Text::EmptyTemplates
                        } else {
                            Text::EmptyPrompts
                        }));
                    }
                    for index in group {
                        let name = app.prompts.files[index]
                            .path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy();
                        let selected = active == Some(index);
                        match ui
                            .push_id(index, |ui| {
                                row(ui, &name, selected, selected && dirty, true, app)
                            })
                            .inner
                        {
                            Some(RowAction::Open) if !selected => {
                                next = Some(PromptRoute::Edit(index));
                            }
                            Some(RowAction::Delete) => delete = Some(index),
                            _ => {}
                        }
                    }
                });
            }
        });
    if let Some(index) = delete {
        app.dialog = Some(Dialog::RemovePrompt(index));
    }
    next
}

/// 绘制一行文件名，右侧显示修改标记，悬停时显示删除按钮。`ui` 为列表，`name` 为文件名，`selected` 为是否打开，`modified` 为是否有未保存修改，`removable` 为是否可删除，`app` 提供文字。
fn row(
    ui: &mut egui::Ui,
    name: &str,
    selected: bool,
    modified: bool,
    removable: bool,
    app: &SkillsCeoApp,
) -> Option<RowAction> {
    let palette = Palette::of(ui);
    let size = egui::vec2(ui.available_width(), metrics::CONTROL_HEIGHT - 4.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let hovered = ui.rect_contains_pointer(rect);
    let trash = egui::Rect::from_center_size(
        egui::pos2(rect.right() - 14.0, rect.center().y),
        egui::Vec2::splat(24.0),
    );
    let mut action = response.clicked().then_some(RowAction::Open);
    let fill = if selected {
        palette.accent_soft
    } else if hovered {
        palette.inset
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect, f32::from(metrics::RADIUS / 2), fill);
    let mut right = rect.right() - 8.0;
    if removable && hovered {
        let button = ui
            .interact(trash, ui.id().with("trash"), egui::Sense::click())
            .on_hover_text(app.text(Text::Delete))
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let color = if button.hovered() {
            palette.error
        } else {
            palette.muted
        };
        icons::paint(ui.painter(), trash.center(), "trash", 18.0, color);
        if button.clicked() {
            action = Some(RowAction::Delete);
        }
        right = trash.left() - 2.0;
    }
    if modified {
        let mark = ui.painter().text(
            egui::pos2(right, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            "M",
            egui::FontId::proportional(metrics::SMALL),
            palette.error,
        );
        if ui.rect_contains_pointer(mark) {
            response
                .clone()
                .on_hover_text(app.text(Text::PromptModified));
        }
        right = mark.left() - 6.0;
    }
    let left = rect.left() + 8.0;
    let galley = ui.painter().layout(
        name.to_owned(),
        egui::FontId::proportional(metrics::BODY),
        palette.text,
        f32::INFINITY,
    );
    let clip = egui::Rect::from_x_y_ranges(left..=right.max(left), rect.y_range());
    if galley.size().x > clip.width() {
        response.on_hover_text(name);
    }
    ui.painter().with_clip_rect(clip).galley(
        egui::pos2(left, rect.center().y - galley.size().y / 2.0),
        galley,
        palette.text,
    );
    action
}

/// 仅列出勾选的文件。`app` 提供已保存文件，`ui` 为编辑器工具栏。
pub(super) fn template_picker(app: &SkillsCeoApp, ui: &mut egui::Ui) -> Option<PromptRoute> {
    let mut next = None;
    egui::ComboBox::from_id_salt("load_template")
        .selected_text(app.text(Text::LoadTemplate))
        .show_ui(ui, |ui| {
            ui.set_min_width(160.0);
            let mut marked = app
                .prompts
                .order
                .iter()
                .copied()
                .filter(|&index| app.prompts.is_template(index))
                .peekable();
            if marked.peek().is_none() {
                ui.weak(app.text(Text::EmptyTemplates));
            }
            for index in marked {
                let file = &app.prompts.files[index];
                if ui.selectable_label(false, &file.prompt.title).clicked() {
                    next = Some(PromptRoute::LoadTemplate(index));
                }
            }
        });
    next
}
