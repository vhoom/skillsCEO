use eframe::egui;

/// 取走一次无修饰键的 Enter 按下事件。`context` 为当前窗口。
pub(super) fn take_enter(context: &egui::Context) -> bool {
    context.input_mut(|input| {
        let count = input.events.len();
        input.events.retain(|event| {
            !matches!(
                event,
                egui::Event::Key {
                    key: egui::Key::Enter,
                    modifiers: egui::Modifiers::NONE,
                    pressed: true,
                    repeat: false,
                    ..
                }
            )
        });
        input.events.len() != count
    })
}

/// 判断是否激活默认操作。`button` 为当前弹窗的默认按钮响应。
pub(super) fn default_clicked(button: egui::Response) -> bool {
    button.clicked()
        || (button.enabled()
            && button.ctx.memory(|memory| {
                memory.top_modal_layer() == Some(button.layer_id) && memory.focused().is_none()
            })
            && !egui::Popup::is_any_open(&button.ctx)
            && take_enter(&button.ctx))
}

/// 绘制取消按钮。`ui` 为弹窗容器，`label` 为按钮文字。
pub(super) fn cancel_clicked(ui: &mut egui::Ui, label: &str) -> bool {
    ui.button(label).on_hover_text("Esc").clicked()
}
