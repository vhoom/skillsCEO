use crate::domain::preferences::ThemeMode;
use eframe::egui::{self, Color32, FontId, Stroke, TextStyle};
mod fonts;
pub(super) use fonts::display;

pub mod metrics {
    pub const BODY: f32 = 14.0;
    pub const SMALL: f32 = 12.0;
    pub const TITLE: f32 = 16.0;
    pub const PAGE_TITLE: f32 = 25.0;
    pub const CONTROL_HEIGHT: f32 = 34.0;
    pub const VERTICAL_GAP: f32 = 7.0;
    pub const DESCRIPTION_HEIGHT: f32 = 40.0;
    pub const CARD_PADDING: i8 = 14;
    pub const CARD_BORDER: f32 = 1.0;
    pub const RADIUS: u8 = 8;
    pub const GUTTER: i8 = 24;
    pub const ROW_INSET: i8 = 10;
}

/// 统一视觉令牌，组件按当前主题读取，避免颜色散落和暗色遗漏。
#[derive(Clone, Copy)]
pub struct Palette {
    /// 主内容背景。
    pub background: Color32,
    /// 卡片和输入区域底色。
    pub surface: Color32,
    /// 工具区和文件索引的底色。
    pub inset: Color32,
    /// 主文字。
    pub text: Color32,
    /// 次级文字。
    pub muted: Color32,
    /// 品牌强调色。
    pub accent: Color32,
    /// 实心强调按钮上的文字。
    pub on_accent: Color32,
    /// 品牌弱背景。
    pub accent_soft: Color32,
    /// 分隔线和卡片边框。
    pub border: Color32,
    /// 成功状态色。
    pub success: Color32,
    /// 目录读取提醒色。
    pub warning: Color32,
    /// 错误或破坏性确认的前景色。
    pub error: Color32,
}

impl Palette {
    /// `dark` 指定有效主题，包含系统主题解析后的状态。
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                background: Color32::from_rgb(22, 29, 31),
                surface: Color32::from_rgb(30, 39, 41),
                inset: Color32::from_rgb(37, 48, 50),
                text: Color32::from_rgb(244, 247, 246),
                muted: Color32::from_rgb(172, 188, 185),
                accent: Color32::from_rgb(133, 207, 186),
                on_accent: Color32::from_rgb(19, 43, 37),
                accent_soft: Color32::from_rgb(39, 64, 57),
                border: Color32::from_rgb(58, 74, 73),
                success: Color32::from_rgb(137, 203, 174),
                warning: Color32::from_rgb(233, 190, 118),
                error: Color32::from_rgb(239, 156, 151),
            }
        } else {
            Self {
                background: Color32::from_rgb(244, 247, 246),
                surface: Color32::from_rgb(255, 255, 255),
                inset: Color32::from_rgb(235, 241, 238),
                text: Color32::from_rgb(22, 29, 31),
                muted: Color32::from_rgb(89, 108, 103),
                accent: Color32::from_rgb(36, 111, 91),
                on_accent: Color32::from_rgb(255, 255, 255),
                accent_soft: Color32::from_rgb(225, 241, 233),
                border: Color32::from_rgb(212, 224, 218),
                success: Color32::from_rgb(41, 113, 80),
                warning: Color32::from_rgb(141, 88, 25),
                error: Color32::from_rgb(167, 59, 55),
            }
        }
    }

    /// `ui` 为当前区域，从有效视觉主题取得对应调色板。
    pub fn of(ui: &egui::Ui) -> Self {
        Self::new(ui.visuals().dark_mode)
    }
}

/// `context` 为应用上下文，安装中英文字体及两套独立主题样式。
pub fn install(context: &egui::Context) {
    fonts::install(context);
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let palette = Palette::new(theme == egui::Theme::Dark);
        let mut style = egui::Style {
            visuals: if theme == egui::Theme::Dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            },
            ..Default::default()
        };
        style.visuals.override_text_color = Some(palette.text);
        style.visuals.weak_text_color = Some(palette.muted);
        style.visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
        style.visuals.panel_fill = palette.background;
        style.visuals.window_fill = palette.surface;
        style.visuals.window_corner_radius = metrics::RADIUS.into();
        style.visuals.menu_corner_radius = metrics::RADIUS.into();
        style.spacing.window_margin = egui::Margin::same(16);
        style.spacing.menu_margin = egui::Margin::same(8);
        style.visuals.window_stroke = Stroke::new(1.0_f32, palette.border);
        style.visuals.extreme_bg_color = palette.inset;
        style.visuals.text_edit_bg_color = Some(palette.surface);
        style.visuals.code_bg_color = palette.inset;
        style.visuals.faint_bg_color = palette.inset;
        style.visuals.warn_fg_color = palette.warning;
        style.visuals.error_fg_color = palette.error;
        style.visuals.indent_has_left_vline = false;
        style.visuals.selection.bg_fill = palette.accent_soft;
        style.visuals.selection.stroke = Stroke::new(1.0_f32, palette.accent);
        style.visuals.hyperlink_color = palette.accent;
        style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.border);
        style.visuals.widgets.noninteractive.bg_fill = palette.inset;
        style.visuals.widgets.inactive.bg_fill = palette.surface;
        style.visuals.widgets.inactive.weak_bg_fill = palette.surface;
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, palette.border);
        style.visuals.widgets.hovered.bg_fill = palette.inset;
        style.visuals.widgets.hovered.weak_bg_fill = palette.inset;
        style.visuals.widgets.hovered.bg_stroke =
            Stroke::new(1.0_f32, palette.accent.gamma_multiply(0.65));
        style.visuals.widgets.active.bg_fill = palette.accent_soft;
        style.visuals.widgets.active.weak_bg_fill = palette.accent_soft;
        style.visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, palette.accent);
        style.visuals.widgets.open.bg_fill = palette.accent_soft;
        style.visuals.widgets.open.weak_bg_fill = palette.accent_soft;
        style.visuals.widgets.open.bg_stroke = Stroke::new(1.5_f32, palette.accent);
        let states = &mut style.visuals.widgets;
        for state in [
            &mut states.noninteractive,
            &mut states.inactive,
            &mut states.hovered,
            &mut states.active,
            &mut states.open,
        ] {
            state.corner_radius = metrics::RADIUS.into();
            state.fg_stroke.color = palette.text;
            state.expansion = 0.0;
        }
        style.animation_time = 0.18;
        style.spacing.indent = 12.0;
        style.spacing.combo_height = 240.0;
        style.spacing.text_edit_width = 240.0;
        style.spacing.scroll = egui::style::ScrollStyle::floating();
        style.spacing.item_spacing = egui::vec2(8.0, metrics::VERTICAL_GAP);
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        style.spacing.interact_size.y = metrics::CONTROL_HEIGHT;
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(metrics::BODY));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(metrics::SMALL));
        style
            .text_styles
            .insert(TextStyle::Small, FontId::proportional(metrics::SMALL));
        style
            .text_styles
            .insert(TextStyle::Heading, display(metrics::PAGE_TITLE));
        context.set_style_of(theme, style);
    }
}

/// `context` 接收外观变更；`mode` 选择固定或跟随系统主题策略。
pub fn set_mode(context: &egui::Context, mode: ThemeMode) {
    context.set_theme(match mode {
        ThemeMode::Light => egui::ThemePreference::Light,
        ThemeMode::Dark => egui::ThemePreference::Dark,
        ThemeMode::System => egui::ThemePreference::System,
    });
    context.send_viewport_cmd(egui::ViewportCommand::SetTheme(match mode {
        ThemeMode::Light => egui::SystemTheme::Light,
        ThemeMode::Dark => egui::SystemTheme::Dark,
        ThemeMode::System => egui::SystemTheme::SystemDefault,
    }));
}
