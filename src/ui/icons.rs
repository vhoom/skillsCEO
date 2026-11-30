use eframe::egui::{self, Color32, FontId, Painter, Pos2, Stroke};
mod raster;

/// `painter` 为画布，`center` 为图标中心，`symbol` 为图标标识，`size` 为逻辑像素边长，`color` 为主题颜色。
pub fn paint(painter: &Painter, center: Pos2, symbol: &str, size: f32, color: Color32) {
    if raster::paint(painter, center, symbol, size, color) {
        return;
    }
    let scale = size / 20.0;
    let point = |x: f32, y: f32| center + egui::vec2(x, y) * scale;
    let stroke = Stroke::new(1.3_f32 * scale, color);
    match symbol {
        "window_minimize" => {
            painter.line_segment([point(-6.0, 0.0), point(6.0, 0.0)], stroke);
        }
        "window_maximize" => {
            painter.rect_stroke(
                egui::Rect::from_min_max(point(-6.0, -6.0), point(6.0, 6.0)),
                1,
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        "window_restore" => {
            painter.add(egui::Shape::line(
                vec![
                    point(-3.0, -6.0),
                    point(-3.0, -8.0),
                    point(7.0, -8.0),
                    point(7.0, 3.0),
                    point(5.0, 3.0),
                ],
                stroke,
            ));
            painter.rect_stroke(
                egui::Rect::from_min_max(point(-7.0, -3.0), point(4.0, 7.0)),
                1,
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        "check" => {
            painter.add(egui::Shape::line(
                vec![point(-6.0, 0.0), point(-2.0, 4.0), point(6.0, -5.0)],
                stroke,
            ));
        }
        "index" => {
            for (x, y) in [(-6.0, -6.0), (-3.0, -2.0), (0.0, 2.0)] {
                painter.line_segment([point(x, y), point(6.0, y)], stroke);
                painter.line_segment([point(x, y), point(x, y + 5.0)], stroke);
            }
        }
        "file" => {
            painter.add(egui::Shape::closed_line(
                vec![
                    point(-6.0, -8.0),
                    point(1.0, -8.0),
                    point(6.0, -3.0),
                    point(6.0, 8.0),
                    point(-6.0, 8.0),
                ],
                stroke,
            ));
            painter.add(egui::Shape::line(
                vec![point(1.0, -8.0), point(1.0, -3.0), point(6.0, -3.0)],
                stroke,
            ));
            painter.line_segment([point(-3.0, 2.0), point(3.0, 2.0)], stroke);
        }
        "⚙" => {
            painter.circle_stroke(center, 6.0 * scale, stroke);
            painter.circle_stroke(center, 2.2 * scale, stroke);
            for i in 0..8 {
                let direction = egui::Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4) * scale;
                painter.line_segment([center + direction * 5.7, center + direction * 8.0], stroke);
            }
        }
        "more" => {
            for x in [-5.0, 0.0, 5.0] {
                painter.circle_filled(point(x, 0.0), 1.4 * scale, color);
            }
        }
        "▦" => {
            for x in [-7.0, 2.0] {
                for y in [-7.0, 2.0] {
                    painter.rect_stroke(
                        egui::Rect::from_min_size(point(x, y), egui::vec2(5.0, 5.0) * scale),
                        1,
                        stroke,
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
        "▤" => {
            painter.rect_stroke(
                egui::Rect::from_center_size(center, egui::vec2(16.0, 16.0) * scale),
                2,
                stroke,
                egui::StrokeKind::Inside,
            );
            for y in [-4.0, 0.0, 4.0] {
                painter.line_segment([point(-4.0, y), point(4.0, y)], stroke);
            }
        }
        "▱" => {
            painter.add(egui::Shape::closed_line(
                vec![
                    point(-8.0, -6.0),
                    point(-2.0, -6.0),
                    point(0.0, -3.0),
                    point(8.0, -3.0),
                    point(8.0, 7.0),
                    point(-8.0, 7.0),
                ],
                stroke,
            ));
        }
        "◐" => {
            painter.circle_stroke(center, 8.0 * scale, stroke);
            let points = (0..=16)
                .map(|step| {
                    let angle =
                        std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * step as f32 / 16.0;
                    point(angle.cos() * 8.0, angle.sin() * 8.0)
                })
                .collect();
            painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
        }
        "≡" => {
            for y in [-5.0, 0.0, 5.0] {
                painter.line_segment(
                    [point(-7.0, y), point(if y == 5.0 { 3.0 } else { 7.0 }, y)],
                    stroke,
                );
            }
        }
        "close" => {
            painter.line_segment([point(-5.0, -5.0), point(5.0, 5.0)], stroke);
            painter.line_segment([point(5.0, -5.0), point(-5.0, 5.0)], stroke);
        }
        _ => {
            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                symbol,
                FontId::proportional(19.0 * scale),
                color,
            );
        }
    }
}
