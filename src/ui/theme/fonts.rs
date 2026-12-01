use eframe::egui::{Context, FontData, FontDefinitions, FontFamily, FontId};

/// 返回标题字体，`size` 为逻辑像素字号。
pub(in crate::ui) fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("heading".into()))
}

/// 只读映射字体文件，映射保留到进程结束。`path` 为字体文件路径。
fn map(path: &str) -> Option<&'static [u8]> {
    let file = std::fs::File::open(path).ok()?;
    // SAFETY: 映射只读且永不解除；系统字体在运行期间不会被截断。
    let mapped = unsafe { memmap2::Mmap::map(&file) }.ok()?;
    Some(&**Box::leak(Box::new(mapped)))
}

/// 安装首个可用字体。`fonts` 为字体表，`name` 为键，`paths` 按优先级排列。
fn load(fonts: &mut FontDefinitions, name: &str, paths: &[&str]) -> bool {
    let Some(data) = paths.iter().find_map(|path| map(path)) else {
        return false;
    };
    fonts
        .font_data
        .insert(name.to_owned(), FontData::from_static(data).into());
    true
}

/// 配置正文、标题和等宽文字的中英文字体回退。`context` 为绘图上下文。
pub(super) fn install(context: &Context) {
    let mut fonts = FontDefinitions::default();
    if load(&mut fonts, "latin", &["C:/Windows/Fonts/segoeui.ttf"]) {
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "latin".into());
    }
    if load(
        &mut fonts,
        "cjk",
        &[
            "C:/Windows/Fonts/msyh.ttc",
            "/System/Library/Fonts/PingFang.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        ],
    ) {
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.entry(family).or_default().push("cjk".into());
        }
    }
    let mut heading = Vec::new();
    for (name, paths) in [
        (
            "latin-heading",
            &[
                "C:/Windows/Fonts/seguisb.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            ][..],
        ),
        (
            "cjk-heading",
            &[
                "C:/Windows/Fonts/msyhbd.ttc",
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
            ][..],
        ),
    ] {
        if load(&mut fonts, name, paths) {
            heading.push(name.into());
        }
    }
    heading.extend(fonts.families[&FontFamily::Proportional].clone());
    fonts.families.insert(display(16.0).family, heading);
    context.set_fonts(fonts);
}
