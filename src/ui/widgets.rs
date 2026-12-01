use super::{
    icons,
    theme::{self, Palette, metrics},
};
use crate::domain::{
    catalog::Collection,
    directory::DirectoryKind,
    locale::{Locale, Text},
};
use eframe::egui::{self, Align, Color32, FontId, RichText, Sense, Stroke};
use std::path::Path;

/// 技能标签语义，每类独立选择昼夜主题颜色。
pub enum SkillBadge<'a> {
    /// 链接标签，可附带目录联接的目标路径。
    DirectoryLink(Option<&'a Path>, Locale),
    /// 去重技能的主要来源目录。
    Source,
    /// 技能所属的组。
    Group,
    /// 用户设置的标签。
    UserTag,
}

impl SkillBadge<'_> {
    /// 选择分类前景与底色。`ui` 提供当前明暗主题和表面颜色。
    fn colors(&self, ui: &egui::Ui) -> (Color32, Color32) {
        let palette = Palette::of(ui);
        let dark = ui.visuals().dark_mode;
        let color = match (self, dark) {
            (Self::DirectoryLink(..), _) => palette.accent,
            (Self::Source, false) => Color32::from_rgb(44, 99, 171),
            (Self::Source, true) => Color32::from_rgb(143, 188, 247),
            (Self::Group, false) => Color32::from_rgb(119, 73, 169),
            (Self::Group, true) => Color32::from_rgb(202, 166, 240),
            (Self::UserTag, _) => palette.warning,
        };
        (color, color.lerp_to_gamma(palette.surface, 0.88))
    }
}

/// 显示链接类型。`ui` 为容器，`locale` 为语言，`kind` 为目录类型。
pub fn directory_kind(ui: &mut egui::Ui, locale: Locale, kind: &DirectoryKind) {
    let (label, target) = match kind {
        DirectoryKind::Normal => return,
        DirectoryKind::SymbolicLink => (Text::SymbolicLink, None),
        DirectoryKind::Junction(target) => (Text::Junction, Some(target.as_path())),
        DirectoryKind::OtherLink => (Text::Link, None),
    };
    skill_badge(
        ui,
        locale.text(label),
        SkillBadge::DirectoryLink(target, locale),
    );
}

/// `ui` 为容器，`label` 为按钮文案；返回响应供调用方派发动作。
pub fn primary(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let palette = Palette::of(ui);
    ui.scope(|ui| {
        let states = &mut ui.visuals_mut().widgets;
        states.inactive.weak_bg_fill = palette.accent;
        states.inactive.bg_stroke = Stroke::NONE;
        states.hovered.weak_bg_fill = palette.accent.lerp_to_gamma(palette.text, 0.12);
        states.hovered.bg_stroke = Stroke::NONE;
        states.active.weak_bg_fill = palette.accent.lerp_to_gamma(palette.text, 0.2);
        states.active.bg_stroke = Stroke::new(1.5_f32, palette.accent);
        ui.button(
            RichText::new(label)
                .font(theme::display(metrics::SMALL))
                .color(palette.on_accent),
        )
    })
    .inner
}

/// 测量按钮宽度。`ui` 提供字体与样式，`label` 为单行文案。
pub fn button_width(ui: &egui::Ui, label: &str) -> f32 {
    let color = Palette::of(ui).text;
    ui.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(label.into(), FontId::proportional(metrics::SMALL), color)
            .size()
            .x
    }) + ui.spacing().button_padding.x * 2.0
}

/// `ui` 为容器，`symbol` 为图标标识；绘制不依赖系统字形的图标。
pub fn icon(ui: &mut egui::Ui, symbol: &str) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), Sense::hover());
    icons::paint(
        ui.painter(),
        rect.center(),
        symbol,
        20.0,
        Palette::of(ui).accent,
    );
}

/// 绘制图标按钮。`ui` 为容器，`symbol` 为图标标识，`label` 为悬浮与辅助名称。
pub fn icon_button(ui: &mut egui::Ui, symbol: &str, label: &str) -> egui::Response {
    let response = ui.add(
        egui::Button::new("")
            .small()
            .min_size(egui::Vec2::splat(32.0))
            .frame_when_inactive(false),
    );
    icons::paint(
        ui.painter(),
        response.rect.center(),
        symbol,
        24.0,
        if response.hovered() || response.has_focus() {
            Palette::of(ui).accent
        } else {
            Palette::of(ui).muted
        },
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    response
        .on_hover_text(label)
        .on_disabled_hover_text(label)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// `ui` 为容器，`label` 为小标签，`accent` 选择强调或中性色。
pub fn badge(ui: &mut egui::Ui, label: &str, accent: bool) {
    let palette = Palette::of(ui);
    colored_badge(
        ui,
        label,
        if accent {
            palette.accent
        } else {
            palette.muted
        },
        if accent {
            palette.accent_soft
        } else {
            palette.background
        },
    )
    .on_hover_text(label);
}

/// 绘制技能语义标签。`ui` 为容器，`label` 为文字，`kind` 为标签类别。
pub fn skill_badge(ui: &mut egui::Ui, label: &str, kind: SkillBadge<'_>) {
    let (color, fill) = kind.colors(ui);
    let badge = colored_badge(ui, label, color, fill);
    if let SkillBadge::DirectoryLink(Some(target), locale) = kind {
        badge.on_hover_ui(|ui| {
            ui.add(
                egui::Label::new(format!(
                    "{} {}",
                    locale.text(Text::PointsTo),
                    display_path(target)
                ))
                .wrap(),
            );
        });
    } else {
        badge.on_hover_text(label);
    }
}

/// 按可用宽度显示组与用户标签。`ui` 为标题行，`groups`、`tags` 为集合，`hash` 为技能内容标识。
pub fn collection_badges(
    ui: &mut egui::Ui,
    groups: &[Collection],
    tags: &[Collection],
    hash: &str,
) {
    let memberships: Vec<_> = groups
        .iter()
        .map(|group| (group, SkillBadge::Group))
        .chain(tags.iter().map(|tag| (tag, SkillBadge::UserTag)))
        .filter(|(collection, _)| collection.skill_ids.iter().any(|id| id == hash))
        .collect();
    if memberships.is_empty() {
        return;
    }
    let spacing = ui.spacing().item_spacing.x;
    let widths: Vec<_> = memberships
        .iter()
        .map(|(collection, _)| badge_width(ui, &collection.name))
        .collect();
    let mut visible = memberships.len();
    let mut used = widths.iter().sum::<f32>() + spacing * visible.saturating_sub(1) as f32;
    while visible > 0 {
        let remaining = memberships.len() - visible;
        let overflow = if remaining > 0 {
            spacing + badge_width(ui, &format!("+{remaining}"))
        } else {
            0.0
        };
        if used + overflow <= ui.available_width() {
            break;
        }
        visible -= 1;
        used -= widths[visible] + if visible > 0 { spacing } else { 0.0 };
    }
    for (collection, kind) in &memberships[..visible] {
        if matches!(kind, SkillBadge::Group) {
            group_badge(ui, collection);
        } else {
            skill_badge(ui, &collection.name, SkillBadge::UserTag);
        }
    }
    if visible < memberships.len() {
        let palette = Palette::of(ui);
        colored_badge(
            ui,
            &format!("+{}", memberships.len() - visible),
            palette.muted,
            palette.background,
        )
        .on_hover_ui(|ui| {
            egui::ScrollArea::vertical()
                .max_height(300.0)
                .show(ui, |ui| {
                    for (collection, kind) in &memberships[visible..] {
                        let (color, _) = kind.colors(ui);
                        ui.label(RichText::new(&collection.name).color(color));
                        if matches!(kind, SkillBadge::Group) && !collection.description.is_empty() {
                            ui.weak(&collection.description);
                        }
                    }
                });
        });
    }
}

/// 测量标签外形宽度。`ui` 提供字体，`label` 为标签文字。
fn badge_width(ui: &egui::Ui, label: &str) -> f32 {
    egui::WidgetText::from(RichText::new(label).size(11.0))
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            100.0,
            egui::TextStyle::Small,
        )
        .size()
        .x
        + 12.0
}

/// 绘制带完整组名和说明提示的标签。`ui` 为标题行，`group` 为所属技能组。
pub fn group_badge(ui: &mut egui::Ui, group: &Collection) {
    let (color, fill) = SkillBadge::Group.colors(ui);
    colored_badge(ui, &group.name, color, fill).on_hover_ui(|ui| {
        ui.label(egui::RichText::new(&group.name).strong());
        if !group.description.is_empty() {
            ui.label(&group.description);
        }
    });
}

/// 格式化悬浮提示中的目录路径。`path` 为目录联接目标。
fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    #[cfg(windows)]
    if let Some(std::path::Component::Prefix(prefix)) = path.components().next() {
        match prefix.kind() {
            std::path::Prefix::VerbatimDisk(_) => return text.trim_start_matches(r"\\?\").into(),
            std::path::Prefix::VerbatimUNC(..) => return text.replacen(r"\\?\UNC\", r"\\", 1),
            _ => {}
        }
    }
    text.into_owned()
}

/// 绘制统一标签外形。`ui` 为容器，`label` 为文字，`color` 为前景色，`fill` 为背景色。
fn colored_badge(ui: &mut egui::Ui, label: &str, color: Color32, fill: Color32) -> egui::Response {
    let text = egui::WidgetText::from(RichText::new(label).size(11.0).color(color)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        (ui.available_width() - 12.0).clamp(1.0, 100.0),
        egui::TextStyle::Small,
    );
    let size = egui::vec2(
        (text.size().x + 12.0).min(ui.available_width().max(0.0)),
        text.size().y + 4.0,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, 4, fill);
    ui.painter()
        .with_clip_rect(rect.intersect(ui.clip_rect()))
        .galley(rect.min + egui::vec2(6.0, 2.0), text, color);
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, ui.is_enabled(), label));
    response
}

/// `ui` 为父区域，返回统一的卡片工厂配置。
pub fn card(ui: &egui::Ui) -> egui::Frame {
    let palette = Palette::of(ui);
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(metrics::CARD_BORDER, palette.border))
        .corner_radius(metrics::RADIUS)
        .inner_margin(metrics::CARD_PADDING)
}

/// 绘制技能列表行。`ui` 为列表，`selected` 表示该行已有选择，`body` 绘制行内容。
pub fn list_row<R>(ui: &mut egui::Ui, selected: bool, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let p = Palette::of(ui);
    let row = egui::Frame::new()
        .fill(if selected { p.accent_soft } else { p.surface })
        .corner_radius(metrics::RADIUS)
        .stroke(Stroke::new(
            1.0_f32,
            if selected {
                p.accent.gamma_multiply(0.55)
            } else {
                p.border
            },
        ))
        .inner_margin(egui::Margin::symmetric(
            metrics::CARD_PADDING,
            metrics::ROW_INSET,
        ))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = metrics::VERTICAL_GAP;
            ui.set_min_width(ui.available_width());
            body(ui)
        });
    let bounds = row.response.rect;
    if selected {
        ui.painter().vline(
            bounds.left() + 1.5,
            (bounds.top() + 12.0)..=(bounds.bottom() - 12.0),
            Stroke::new(3.0_f32, p.accent),
        );
    }
    row.inner
}

/// 创建单行标签，将悬浮提示交给调用方。`text` 为可截断的文字。
pub fn truncated_label(text: impl Into<egui::WidgetText>) -> egui::Label {
    egui::Label::new(text)
        .truncate()
        .show_tooltip_when_elided(false)
}

/// 绘制单行标题并支持悬停查看全名。`ui` 为容器，`name` 为名称。
pub fn card_title(ui: &mut egui::Ui, name: &str) -> egui::Response {
    let text = RichText::new(name)
        .font(theme::display(metrics::TITLE))
        .color(Palette::of(ui).text);
    ui.add(truncated_label(text)).on_hover_text(name)
}

/// 绘制可点击标题。`ui` 为标题行，`name` 为全名，`fraction` 为宽度比例，`hint` 为额外的悬浮说明。
pub fn title_link(
    ui: &mut egui::Ui,
    name: &str,
    fraction: f32,
    hint: Option<&str>,
) -> egui::Response {
    let max_width = ui.available_width() * fraction;
    ui.scope(|ui| {
        ui.set_max_width(max_width);
        let title = ui.add(
            truncated_label(RichText::new(name).font(theme::display(metrics::TITLE)))
                .selectable(false)
                .sense(Sense::click()),
        );
        if title.hovered() || title.has_focus() {
            ui.painter().hline(
                title.rect.x_range(),
                title.rect.bottom(),
                Stroke::new(1.5_f32, Palette::of(ui).accent),
            );
        }
        title
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_ui(|ui| {
                ui.label(name);
                if let Some(hint) = hint {
                    ui.weak(hint);
                }
            })
    })
    .inner
}

/// 在固定高度内展示两行技能描述。`ui` 为容器，`description` 为描述原文。
pub fn skill_description(ui: &mut egui::Ui, description: &str) {
    let mut job = egui::text::LayoutJob::simple(
        description.into(),
        FontId::proportional(metrics::BODY),
        Palette::of(ui).muted,
        ui.available_width(),
    );
    job.wrap.max_rows = 2;
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    ui.add(egui::Label::new(galley));
}

/// `ui` 为区域，`title` 为必要的页面标题。
pub fn heading(ui: &mut egui::Ui, title: &str) {
    ui.label(RichText::new(title).font(theme::display(22.0)));
    ui.add_space(8.0);
}

/// `ui` 为父区域，`symbol` 是图形提示，`title`、`help` 是空状态文案。
pub fn empty(ui: &mut egui::Ui, symbol: &str, title: &str, help: &str) {
    ui.add_space((ui.available_height() * 0.14).clamp(16.0, 64.0));
    ui.vertical_centered(|ui| {
        let palette = Palette::of(ui);
        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(44.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, metrics::RADIUS, palette.inset);
        icons::paint(ui.painter(), rect.center(), symbol, 24.0, palette.muted);
        ui.add_space(12.0);
        ui.label(RichText::new(title).font(theme::display(19.0)));
        if !help.is_empty() {
            ui.add_space(2.0);
            ui.label(RichText::new(help).color(Palette::of(ui).muted));
        }
    });
}

/// `ui` 为当前布局，`label` 为要右对齐的辅助文字。
pub fn right_label(ui: &mut egui::Ui, label: &str) {
    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
        ui.label(RichText::new(label).small().color(Palette::of(ui).muted));
    });
}
