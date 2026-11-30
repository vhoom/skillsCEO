use super::{
    icons,
    theme::{self, Palette, metrics},
};
use crate::{
    app::{Page, SkillsCeoApp},
    domain::{APP_NAME, locale::Text},
};
use eframe::egui::{self, Align2, RichText, Stroke};

const HEIGHT: f32 = 60.0;
const DESTINATIONS: [(Page, &str, Text); 4] = [
    (Page::Library, "nav_library", Text::Library),
    (Page::Groups, "nav_groups", Text::Groups),
    (Page::Prompts, "nav_prompts", Text::Prompts),
    (Page::Projects, "nav_projects", Text::Projects),
];

/// 绘制主导航。`app` 保存当前页面，`context` 提供窗口尺寸和主题。
pub(super) fn show(app: &mut SkillsCeoApp, context: &egui::Context) {
    let palette = Palette::new(context.style().visuals.dark_mode);
    let compact = context.content_rect().width() < 1100.0;
    egui::TopBottomPanel::top("main_navigation")
        .exact_height(HEIGHT)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(palette.surface)
                .inner_margin(egui::Margin {
                    left: metrics::GUTTER,
                    ..Default::default()
                }),
        )
        .show(context, |ui| {
            let bounds = ui.max_rect();
            ui.painter().hline(
                bounds.x_range(),
                bounds.bottom() - 0.5,
                Stroke::new(1.0_f32, palette.border),
            );
            ui.horizontal_centered(|ui| {
                super::brand::show(ui, 34.0);
                super::title_bar::drag(
                    ui.label(RichText::new(APP_NAME).font(theme::display(20.0)))
                        .interact(egui::Sense::click_and_drag()),
                );
                ui.add_space(if compact { 8.0 } else { 24.0 });
                ui.spacing_mut().item_spacing.x = 2.0;
                for (page, icon, key) in DESTINATIONS {
                    let selected = app.page == page
                        || (page == Page::Library && app.page == Page::ManualImport);
                    if item(ui, icon, app.text(key), selected, compact).clicked()
                        && app.page != page
                    {
                        open(app, page, context);
                    }
                }
                if item(
                    ui,
                    "nav_import",
                    app.text(Text::ImportSkills),
                    app.page == Page::Import,
                    compact,
                )
                .clicked()
                    && app.page != Page::Import
                {
                    open(app, Page::Import, context);
                }
                if item(
                    ui,
                    "nav_settings",
                    app.text(Text::Settings),
                    app.page == Page::Settings,
                    compact,
                )
                .clicked()
                    && app.page != Page::Settings
                {
                    open(app, Page::Settings, context);
                }
                let gap = (ui.available_width() - super::title_bar::CONTROLS_WIDTH - 4.0).max(0.0);
                let (_, response) =
                    ui.allocate_exact_size(egui::vec2(gap, HEIGHT), egui::Sense::click_and_drag());
                super::title_bar::drag(response);
                super::title_bar::controls(ui, app.preferences.locale);
            });
        });
}

/// 切换页面并加载数据。`app` 为应用，`page` 为目标，`context` 为窗口。
fn open(app: &mut SkillsCeoApp, page: Page, context: &egui::Context) {
    if page == Page::Library && app.duplicate_view.is_some() {
        app.duplicate_view = Some(context.cumulative_frame_nr());
    }
    app.page = page;
    if page == Page::Prompts {
        app.open_prompts();
    }
    if page == Page::Projects && !app.preferences.projects.is_empty() {
        let index = app.selected_project.as_ref().map_or(0, |p| p.index);
        app.select_project(index, context);
    }
    app.dialog = None;
}

/// 绘制页面入口。`ui` 为工具栏，`icon`、`label` 为图标和名称，`selected` 标记当前页，`compact` 使用图标布局。
fn item(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    selected: bool,
    compact: bool,
) -> egui::Response {
    let p = Palette::of(ui);
    let font = theme::display(14.0);
    let text =
        ui.painter()
            .layout_no_wrap(label.into(), font, if selected { p.text } else { p.muted });
    let width = if compact { 44.0 } else { text.size().x + 56.0 };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, HEIGHT), egui::Sense::click());
    let inner = rect.shrink2(egui::vec2(3.0, 12.0));
    if selected || response.hovered() || response.is_pointer_button_down_on() {
        ui.painter().rect_filled(
            inner,
            metrics::RADIUS,
            if selected || response.is_pointer_button_down_on() {
                p.accent_soft
            } else {
                p.background
            },
        );
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            inner,
            metrics::RADIUS,
            Stroke::new(1.5_f32, p.accent),
            egui::StrokeKind::Inside,
        );
    }
    let center = if compact {
        rect.center()
    } else {
        rect.left_center() + egui::vec2(22.0, 0.0)
    };
    icons::paint(
        ui.painter(),
        center,
        icon,
        24.0,
        if selected { p.accent } else { p.muted },
    );
    if !compact {
        let at = Align2::LEFT_CENTER
            .anchor_size(center + egui::vec2(18.0, 0.0), text.size())
            .min;
        ui.painter().galley(at, text, p.text);
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            label,
        )
    });
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if compact {
        response.on_hover_text(label)
    } else {
        response
    }
}
