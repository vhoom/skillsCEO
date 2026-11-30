use eframe::egui;
use std::{collections::BTreeSet, hash::Hash, path::PathBuf};

/// 绘制可全选或部分选中的标题。`ui` 为标题行，`selected` 为选择集，`key` 为控件标识，`paths` 为此行代表的路径，`name` 为可访问名称，`title` 绘制标题。
pub(super) fn title<'a>(
    ui: &mut egui::Ui,
    selected: &mut BTreeSet<PathBuf>,
    key: impl Hash,
    paths: impl ExactSizeIterator<Item = &'a PathBuf> + Clone,
    name: &str,
    title: impl FnOnce(&mut egui::Ui) -> egui::Response,
) -> egui::Response {
    let size = ui.spacing().icon_width;
    let (slot, _) = ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
    let title = title(ui);
    let mut check_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("select_skill", key))
            .max_rect(slot)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    check_ui.spacing_mut().interact_size.y = size;
    let matched = paths
        .clone()
        .filter(|path| selected.contains(*path))
        .count();
    let mut checked = matched > 0 && matched == paths.len();
    let partial = matched > 0 && !checked;
    let check_id = check_ui.next_auto_id();
    let focused = check_ui.memory(|m| m.has_focus(check_id));
    if matched == 0 && !focused && !ui.rect_contains_pointer(slot.union(title.rect)) {
        super::icons::paint(
            ui.painter(),
            slot.center(),
            "file",
            size,
            super::theme::Palette::of(ui).muted,
        );
        check_ui.set_opacity(0.0);
    }
    let check = check_ui.add(egui::Checkbox::without_text(&mut checked).indeterminate(partial));
    check.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, checked, name)
    });
    if check.changed() {
        if checked {
            selected.extend(paths.cloned());
        } else {
            for path in paths {
                selected.remove(path);
            }
        }
    }
    title
}

/// 将正文缩进约两个空格。`ui` 为卡片容器，`title_left` 为标题左缘，`body` 绘制正文。
pub(super) fn below_title(ui: &mut egui::Ui, title_left: f32, body: impl FnOnce(&mut egui::Ui)) {
    let left = (title_left - ui.next_widget_position().x + 8.0).round() as i8;
    egui::Frame::NONE
        .inner_margin(egui::Margin {
            left,
            ..Default::default()
        })
        .show(ui, body);
}
