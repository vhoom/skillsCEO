use crate::{
    app::{Dialog, GroupForm, SkillsCeoApp},
    domain::{catalog::GROUP_NAME_LIMIT, locale::Text},
    ui::{dialog_buttons, widgets},
};
use eframe::egui::{self, RichText};

/// 编辑并提交组名与描述。`app` 提供校验与保存，`ui` 为弹窗，`form` 为表单草稿。
pub(crate) fn group_form(app: &mut SkillsCeoApp, ui: &mut egui::Ui, mut form: GroupForm) {
    let locale = app.preferences.locale;
    let editing = form.index.is_some();
    widgets::heading(
        ui,
        locale.text(if editing {
            Text::EditGroup
        } else {
            Text::NewGroup
        }),
    );
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{} *", locale.text(Text::GroupName))).strong());
        widgets::right_label(
            ui,
            &format!("{}/{GROUP_NAME_LIMIT}", form.name.trim().chars().count()),
        );
    });
    let input = ui.add(
        egui::TextEdit::singleline(&mut form.name)
            .id_salt("group_name")
            .desired_width(f32::INFINITY)
            .margin(egui::Margin::symmetric(6, 5)),
    );
    if ui.memory(|memory| memory.focused().is_none()) && !input.lost_focus() {
        input.request_focus();
    }
    ui.label(RichText::new(format!("{} *", locale.text(Text::Description))).strong());
    let description = egui::ScrollArea::vertical()
        .id_salt("group_description_scroll")
        .max_height(ui.text_style_height(&egui::TextStyle::Body) * 4.0 + 10.0)
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut form.description)
                    .id_salt("group_description")
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .margin(egui::Margin::symmetric(6, 5)),
            )
        })
        .inner;
    let error = app.group_error(&form);
    if let Some(message) = &error
        && (!form.name.is_empty() || !form.description.is_empty())
    {
        ui.colored_label(ui.visuals().error_fg_color, message);
    }
    if error.is_some() && input.lost_focus() && dialog_buttons::take_enter(ui.ctx()) {
        description.request_focus();
    }
    ui.add_space(4.0);
    let (_, (save, cancel)) = egui::Sides::new().show(
        ui,
        |_| (),
        |ui| {
            let submit = locale.text(if editing { Text::Save } else { Text::Create });
            let save = ui
                .add_enabled_ui(error.is_none(), |ui| widgets::primary(ui, submit))
                .inner;
            (
                dialog_buttons::default_clicked(save.on_hover_text("Enter")),
                dialog_buttons::cancel_clicked(ui, locale.text(Text::Cancel)),
            )
        },
    );
    if cancel || (save && app.save_group(&form)) {
        app.dialog = None;
    } else {
        app.dialog = Some(Dialog::Group(form));
    }
}
