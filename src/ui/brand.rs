use eframe::egui;
use std::sync::{Arc, OnceLock};

/// 解码内嵌品牌图像并缓存窗口图标。
pub(super) fn icon() -> Arc<egui::IconData> {
    static ICON: OnceLock<Arc<egui::IconData>> = OnceLock::new();
    ICON.get_or_init(|| {
        let image = image::load_from_memory(include_bytes!("../../assets/brand/logo.png"))
            .expect("Embedded brand image must be a valid PNG")
            .into_rgba8();
        Arc::new(egui::IconData {
            width: image.width(),
            height: image.height(),
            rgba: image.into_raw(),
        })
    })
    .clone()
}

/// 绘制品牌图像。`ui` 为容器，`size` 为图像边长。
pub(super) fn show(ui: &mut egui::Ui, size: f32) {
    let id = egui::Id::new("brand_texture");
    let texture = ui
        .ctx()
        .data(|data| data.get_temp::<egui::TextureHandle>(id))
        .unwrap_or_else(|| {
            let icon = icon();
            let texture = ui.ctx().load_texture(
                "SkillsCEO logo",
                egui::ColorImage::from_rgba_unmultiplied(
                    [icon.width as usize, icon.height as usize],
                    &icon.rgba,
                ),
                egui::TextureOptions::LINEAR,
            );
            ui.ctx()
                .data_mut(|data| data.insert_temp(id, texture.clone()));
            texture
        });
    ui.add(egui::Image::new(&texture).fit_to_exact_size(egui::Vec2::splat(size)))
        .on_hover_text(crate::domain::APP_NAME);
}
