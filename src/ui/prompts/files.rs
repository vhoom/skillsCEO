use crate::{
    app::{PromptRoute, SkillsCeoApp},
    domain::locale::Text,
    ui::{
        theme::{Palette, metrics},
        widgets,
    },
};
use eframe::egui;

/// 列出可编辑的所有 TXT。`app` 提供文件与选中项，`ui` 为文件侧栏。
pub(super) fn sidebar(app: &SkillsCeoApp, ui: &mut egui::Ui) -> Option<PromptRoute> {
    let mut next = None;
    egui::Sides::new().shrink_left().show(
        ui,
        |ui| {
            widgets::card_title(ui, app.text(Text::PromptFiles));
        },
        |ui| {
            if ui.button(app.text(Text::NewPrompt)).clicked() {
                next = Some(PromptRoute::New);
            }
        },
    );
    ui.add_space(metrics::CARD_PADDING.into());
    if app.prompts.files.is_empty() {
        ui.weak(app.text(Text::EmptyPrompts));
    }
    egui::ScrollArea::vertical()
        .id_salt("prompt_files")
        .show(ui, |ui| {
            files(app, ui, &mut next);
        });
    next
}

/// 绘制文件行和保存的模板标记。`app` 提供统一索引，`ui` 为列表，`next` 接收打开请求。
fn files(app: &SkillsCeoApp, ui: &mut egui::Ui, next: &mut Option<PromptRoute>) {
    let active = app.prompts.editor.as_ref().and_then(|e| e.original);
    for &index in &app.prompts.order {
        let file = &app.prompts.files[index];
        let name = file.path.file_name().unwrap_or_default().to_string_lossy();
        ui.push_id(index, |ui| {
            ui.horizontal(|ui| {
                let marked = app.prompts.is_template(index);
                let mark_width = if marked {
                    widgets::button_width(ui, app.text(Text::TemplateLabel))
                } else {
                    0.0
                };
                let width = (ui.available_width() - mark_width).max(32.0);
                let size = egui::vec2(width, metrics::CONTROL_HEIGHT);
                let button = egui::Button::selectable(active == Some(index), name.as_ref())
                    .min_size(size)
                    .truncate();
                let response = ui
                    .allocate_ui_with_layout(
                        size,
                        egui::Layout::left_to_right(egui::Align::Center)
                            .with_main_align(egui::Align::Min),
                        |ui| ui.add(button),
                    )
                    .inner
                    .on_hover_text(name.as_ref());
                if response.clicked() && active != Some(index) {
                    *next = Some(PromptRoute::Edit(index));
                }
                if marked {
                    ui.label(
                        egui::RichText::new(app.text(Text::TemplateLabel))
                            .small()
                            .color(Palette::of(ui).muted),
                    );
                }
            });
        });
    }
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
