use super::{
    dialog_buttons, icons,
    theme::{Palette, metrics},
    widgets,
};
use crate::{
    app::{CollectionKind, SkillsCeoApp},
    domain::locale::Text,
};
use eframe::egui::{self, RichText, Stroke};

const POPUP_WIDTH: f32 = 320.0;
const LIST_MAX_HEIGHT: f32 = 190.0;
const REMOVE_SIZE: f32 = 24.0;

/// 绘制标签管理入口和气泡框。`app` 提供展开状态，`ui` 为搜索栏。
pub fn render(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    let palette = Palette::of(ui);
    let was_open = app.tag_manager_open;
    let label = app.text(Text::Tags);
    let mut button = egui::Button::new(label);
    if was_open {
        button = button
            .fill(palette.accent_soft)
            .stroke(Stroke::new(1.0_f32, palette.accent));
    }
    let button_response = ui.add_sized(
        [widgets::button_width(ui, label), metrics::CONTROL_HEIGHT],
        button,
    );
    let mut open = if button_response.clicked() {
        !was_open
    } else {
        was_open
    };
    let focus_input = !was_open && open;
    let frame = egui::Frame::popup(ui.style())
        .fill(palette.surface)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(metrics::RADIUS)
        .inner_margin(12);
    egui::Popup::from_response(&button_response)
        .open_bool(&mut open)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .gap(4.0)
        .width(POPUP_WIDTH)
        .frame(frame)
        .show(|ui| panel(app, ui, focus_input));
    app.tag_manager_open = open && app.dialog.is_none();
}

/// `app` 提供标签和输入状态，`ui` 为展开区域，`focus_input` 控制首次聚焦。
fn panel(app: &mut SkillsCeoApp, ui: &mut egui::Ui, focus_input: bool) {
    ui.set_width(POPUP_WIDTH);
    let (add_clicked, input_response) = ui
        .horizontal(|ui| {
            let add_label = app.text(Text::AddTag);
            let input_width = ui.available_width()
                - widgets::button_width(ui, add_label)
                - ui.spacing().item_spacing.x;
            let horizontal_align = if app.tag_name_input.is_empty() {
                egui::Align::Center
            } else {
                egui::Align::LEFT
            };
            let hint = RichText::new(app.text(Text::NewTagHint)).color(Palette::of(ui).muted);
            let input_response = ui.add_sized(
                [input_width, metrics::CONTROL_HEIGHT],
                egui::TextEdit::singleline(&mut app.tag_name_input)
                    .horizontal_align(horizontal_align)
                    .vertical_align(egui::Align::Center)
                    .hint_text(hint),
            );
            let add_clicked = ui
                .add(egui::Button::new(add_label).frame_when_inactive(false))
                .on_hover_text("Enter")
                .clicked();
            (add_clicked, input_response)
        })
        .inner;
    if focus_input {
        input_response.request_focus();
    }
    let submitted =
        !focus_input && input_response.lost_focus() && dialog_buttons::take_enter(ui.ctx());
    if add_clicked || submitted {
        let name = app.tag_name_input.clone();
        if app.create_tag(&name) {
            app.tag_name_input.clear();
            input_response.request_focus();
        }
    }
    ui.add_space(8.0);
    tag_list(app, ui);
}

/// 绘制自动换行的标签列表。`app` 提供标签集合和删除操作，`ui` 为列表容器。
fn tag_list(app: &mut SkillsCeoApp, ui: &mut egui::Ui) {
    let tags = &app.preferences.tags;
    if tags.is_empty() {
        ui.label(
            RichText::new(app.text(Text::EmptyCollections))
                .small()
                .color(Palette::of(ui).muted),
        );
        return;
    }
    let remove_label = app.text(Text::Remove);
    let mut remove = None;
    egui::ScrollArea::vertical()
        .id_salt("tag_manager_list")
        .max_height(LIST_MAX_HEIGHT)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().interact_size.y = REMOVE_SIZE;
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal_wrapped(|ui| {
                for (index, tag) in tags.iter().enumerate() {
                    if tag_item(ui, &tag.name, remove_label) {
                        remove = Some(index);
                    }
                }
            });
        });
    if let Some(index) = remove {
        app.confirm_collection_removal(CollectionKind::Tag, index);
    }
}

/// 将标签和移除按钮排为一项。`ui` 为换行容器，`name` 为标签名，`remove_label` 为删除提示。
fn tag_item(ui: &mut egui::Ui, name: &str, remove_label: &str) -> bool {
    let muted = Palette::of(ui).muted;
    let action_width = REMOVE_SIZE + ui.spacing().item_spacing.x;
    let label = egui::WidgetText::from(RichText::new(name).color(muted)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        (ui.available_width() - action_width).max(0.0),
        egui::TextStyle::Body,
    );
    let size = egui::vec2(label.size().x + action_width, REMOVE_SIZE);
    ui.allocate_ui_with_layout(
        size,
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.label(label);
            let close = ui
                .push_id(name, |ui| {
                    ui.add_sized(
                        egui::Vec2::splat(REMOVE_SIZE),
                        egui::Button::new("").frame_when_inactive(false),
                    )
                })
                .inner;
            if ui.rect_contains_pointer(ui.max_rect()) || close.has_focus() {
                icons::paint(ui.painter(), close.rect.center(), "close", 12.0, muted);
            }
            close.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    ui.is_enabled(),
                    format!("{remove_label}: {name}"),
                )
            });
            close
                .on_hover_text(remove_label)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
        },
    )
    .inner
}
