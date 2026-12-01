use eframe::egui::{self, Color32, Painter, Pos2};

/// 查找内嵌图标。`symbol` 为导航或操作的固定标识。
fn source(symbol: &str) -> Option<&'static [u8]> {
    Some(match symbol {
        "nav_library" => include_bytes!("../../../assets/icons/navigation/library.png"),
        "nav_groups" => include_bytes!("../../../assets/icons/navigation/groups.png"),
        "nav_prompts" => include_bytes!("../../../assets/icons/navigation/prompts.png"),
        "nav_projects" => include_bytes!("../../../assets/icons/navigation/projects.png"),
        "nav_import" => include_bytes!("../../../assets/icons/navigation/import.png"),
        "nav_settings" => include_bytes!("../../../assets/icons/navigation/settings.png"),
        "copy" => include_bytes!("../../../assets/icons/copy.png"),
        "edit" => include_bytes!("../../../assets/icons/pencil.png"),
        "⌕" => include_bytes!("../../../assets/icons/search.png"),
        "star" => include_bytes!("../../../assets/icons/star.png"),
        "plus" => include_bytes!("../../../assets/icons/plus.png"),
        "trash" => include_bytes!("../../../assets/icons/trash.png"),
        _ => return None,
    })
}

/// 绘制并着色 PNG，返回是否匹配图标。`painter` 为画布，`center` 为中心，`symbol` 为标识，`size` 为逻辑边长，`color` 为主题色。
pub(super) fn paint(
    painter: &Painter,
    center: Pos2,
    symbol: &str,
    size: f32,
    color: Color32,
) -> bool {
    let Some(bytes) = source(symbol) else {
        return false;
    };
    let context = painter.ctx();
    let id = egui::Id::new(("png_icon", symbol));
    let texture = context
        .data(|data| data.get_temp::<egui::TextureHandle>(id))
        .unwrap_or_else(|| {
            let image = image::load_from_memory(bytes)
                .expect("Embedded icon must be a valid PNG")
                .resize_exact(48, 48, image::imageops::FilterType::Lanczos3)
                .into_rgba8();
            let texture = context.load_texture(
                symbol,
                egui::ColorImage::from_rgba_unmultiplied(
                    [image.width() as usize, image.height() as usize],
                    image.as_raw(),
                ),
                egui::TextureOptions::LINEAR,
            );
            context.data_mut(|data| data.insert_temp(id, texture.clone()));
            texture
        });
    painter.image(
        texture.id(),
        egui::Rect::from_center_size(center, egui::Vec2::splat(size)),
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        color,
    );
    true
}
