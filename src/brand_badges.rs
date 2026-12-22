use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, StrokeKind};
use std::collections::HashMap;
use std::path::Path;

/// Loads optional user PNG logos from `%AppData%\LmuShiftBeep\logos\<car_id>.png`
/// and falls back to built-in geometric badges when missing.
pub struct BrandLogoCache {
    textures: HashMap<String, egui::TextureHandle>,
}

impl BrandLogoCache {
    pub fn load_from_dir(ctx: &egui::Context, logos_dir: &Path) -> Self {
        let mut textures = HashMap::new();
        if let Ok(entries) = std::fs::read_dir(logos_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.eq_ignore_ascii_case("png"))
                    != Some(true)
                {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                let Ok(bytes) = std::fs::read(&path) else {
                    continue;
                };
                let Ok(img) = image::load_from_memory(&bytes) else {
                    continue;
                };
                let rgba = img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                let key = stem.to_ascii_lowercase();
                let tex = ctx.load_texture(
                    format!("brand_logo_{key}"),
                    color_img,
                    egui::TextureOptions::LINEAR,
                );
                textures.insert(key, tex);
            }
        }
        Self { textures }
    }

    pub fn draw(&self, ui: &mut egui::Ui, car_id: &str, size: f32) {
        let key = car_id.to_ascii_lowercase();
        if let Some(tex) = self.textures.get(&key) {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            ui.painter().image(tex.id(), rect, uv, Color32::WHITE);
        } else {
            draw_brand_badge(ui, car_id, size);
        }
    }
}

/// Draws a simple geometric fallback badge for each GT3 brand.
pub fn draw_brand_badge(ui: &mut egui::Ui, car_id: &str, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let s = size;
    let id = car_id.to_ascii_lowercase();

    match id.as_str() {
        "ferrari" => {
            let r = rect.shrink2(egui::vec2(s * 0.12, s * 0.05));
            let shield = rounded_shield_pts(r, 1.0);
            p.add(Shape::convex_polygon(
                shield,
                Color32::from_rgb(248, 210, 24),
                Stroke::new(1.0_f32, Color32::from_rgb(28, 28, 32)),
            ));
            let cw = (r.width() - 2.0) / 3.0;
            let ch = (r.height() * 0.16).max(2.2);
            let top_y = r.top() + 0.8;
            for (i, col) in [
                Color32::from_rgb(0, 146, 70),
                Color32::from_rgb(248, 248, 250),
                Color32::from_rgb(208, 38, 48),
            ]
            .into_iter()
            .enumerate()
            {
                let x = r.left() + 1.0 + i as f32 * cw;
                p.rect_filled(
                    Rect::from_min_size(Pos2::new(x, top_y), egui::vec2(cw + 0.2, ch)),
                    0.0,
                    col,
                );
            }
            p.text(
                Pos2::new(c.x, r.top() + ch + (r.bottom() - (r.top() + ch)) * 0.44),
                egui::Align2::CENTER_CENTER,
                "F",
                egui::FontId::proportional(s * 0.56),
                Color32::from_rgb(18, 18, 22),
            );
        }
        "porsche" => {
            let r = rect.shrink2(egui::vec2(s * 0.11, s * 0.05));
            let gold = Color32::from_rgb(226, 182, 58);
            let red = Color32::from_rgb(186, 30, 38);
            let blk = Color32::from_rgb(18, 20, 24);

            p.add(Shape::convex_polygon(
                rounded_shield_pts(r, 1.0),
                gold,
                Stroke::new(1.1_f32, Color32::from_rgb(242, 208, 108)),
            ));
            let inner = r.shrink(s * 0.09);
            let mid_y = inner.top() + inner.height() * 0.46;
            let mid_x = c.x;

            p.rect_filled(
                Rect::from_min_max(Pos2::new(mid_x + 0.5, inner.top()), Pos2::new(inner.right(), mid_y - 0.5)),
                0.0,
                red,
            );
            let bar_w = (mid_x - 0.5) - inner.left();
            let qh = (mid_y - 0.5) - inner.top();
            p.rect_filled(
                Rect::from_min_size(Pos2::new(inner.left(), inner.top() + qh * 0.22), egui::vec2(bar_w, qh * 0.18)),
                0.0,
                blk,
            );
            p.rect_filled(
                Rect::from_min_size(Pos2::new(inner.left(), inner.top() + qh * 0.60), egui::vec2(bar_w, qh * 0.18)),
                0.0,
                blk,
            );
            let l_knee = Pos2::new(inner.left() + inner.width() * 0.08, inner.bottom() - inner.height() * 0.34);
            let r_knee = Pos2::new(inner.right() - inner.width() * 0.08, inner.bottom() - inner.height() * 0.34);
            let tip = Pos2::new(c.x, inner.bottom());
            p.add(Shape::convex_polygon(
                vec![Pos2::new(inner.left(), mid_y + 0.5), Pos2::new(mid_x - 0.5, mid_y + 0.5), Pos2::new(mid_x - 0.5, tip.y), l_knee],
                red,
                Stroke::NONE,
            ));
            p.add(Shape::convex_polygon(
                vec![Pos2::new(mid_x + 0.5, mid_y + 0.5), Pos2::new(inner.right(), mid_y + 0.5), r_knee, Pos2::new(mid_x + 0.5, tip.y)],
                blk,
                Stroke::NONE,
            ));
        }
        "bmw" => {
            let rad = s * 0.46;
            p.circle_filled(c, rad, Color32::from_rgb(18, 22, 28));
            p.circle_stroke(c, rad, Stroke::new(1.2_f32, Color32::from_rgb(212, 222, 236)));
            let inner = rad * 0.68;
            p.circle_filled(c, inner, Color32::from_rgb(244, 248, 252));
            let blue = Color32::from_rgb(22, 126, 218);
            draw_quadrant_wedge(p, c, inner, std::f32::consts::PI, std::f32::consts::FRAC_PI_2 * 3.0, blue);
            draw_quadrant_wedge(p, c, inner, 0.0, std::f32::consts::FRAC_PI_2, blue);
            p.circle_stroke(c, inner, Stroke::new(0.8_f32, Color32::from_rgb(180, 192, 210)));
        }
        "mclaren" => {
            let rad = s * 0.46;
            let papaya = Color32::from_rgb(255, 128, 0);
            p.circle_filled(c, rad, Color32::from_rgb(20, 24, 32));
            p.circle_stroke(c, rad, Stroke::new(1.3_f32, papaya));
            let blade = [
                Pos2::new(c.x - rad * 0.56, c.y + rad * 0.10),
                Pos2::new(c.x + rad * 0.62, c.y - rad * 0.46),
                Pos2::new(c.x + rad * 0.24, c.y + rad * 0.22),
                Pos2::new(c.x - rad * 0.02, c.y - rad * 0.06),
            ];
            p.add(Shape::convex_polygon(
                vec![blade[0], blade[1], blade[3]],
                papaya,
                Stroke::NONE,
            ));
            p.add(Shape::convex_polygon(
                vec![blade[3], blade[1], blade[2]],
                Color32::from_rgb(255, 158, 42),
                Stroke::NONE,
            ));
        }
        "aston" => {
            let rad = s * 0.46;
            p.circle_filled(c, rad, Color32::from_rgb(0, 92, 74));
            p.circle_stroke(c, rad, Stroke::new(1.25_f32, Color32::from_rgb(212, 232, 224)));
            let w_y = c.y - s * 0.04;
            let wing = vec![
                Pos2::new(c.x - rad * 0.72, w_y - s * 0.06),
                Pos2::new(c.x + rad * 0.72, w_y - s * 0.06),
                Pos2::new(c.x + rad * 0.42, w_y + s * 0.18),
                Pos2::new(c.x, w_y + s * 0.24),
                Pos2::new(c.x - rad * 0.42, w_y + s * 0.18),
            ];
            p.add(Shape::convex_polygon(
                wing,
                Color32::from_rgb(238, 246, 244),
                Stroke::new(0.7_f32, Color32::from_rgb(0, 68, 54)),
            ));
            p.line_segment(
                [Pos2::new(c.x - rad * 0.50, w_y + s * 0.04), Pos2::new(c.x + rad * 0.50, w_y + s * 0.04)],
                Stroke::new(0.9_f32, Color32::from_rgb(0, 108, 86)),
            );
        }
        "ford" => {
            let rx = s * 0.47;
            let ry = s * 0.28;
            let steps = 28;
            let mut oval = Vec::with_capacity(steps);
            for i in 0..steps {
                let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
                oval.push(c + egui::vec2(a.cos() * rx, a.sin() * ry));
            }
            p.add(Shape::convex_polygon(
                oval,
                Color32::from_rgb(14, 78, 178),
                Stroke::new(1.25_f32, Color32::from_rgb(232, 240, 252)),
            ));
            p.text(
                c + egui::vec2(0.0, -s * 0.01),
                egui::Align2::CENTER_CENTER,
                "F",
                egui::FontId::proportional(s * 0.48),
                Color32::WHITE,
            );
        }
        "lexus" => {
            let h_rect = rect.shrink2(egui::vec2(s * 0.03, s * 0.15));
            let rad = h_rect.height() * 0.5;
            p.rect_filled(h_rect, rad, Color32::from_rgb(30, 36, 48));
            p.rect_stroke(h_rect, rad, Stroke::new(1.25_f32, Color32::from_rgb(212, 222, 238)), StrokeKind::Inside);
            let st = Stroke::new((s * 0.105).max(1.5), Color32::from_rgb(240, 246, 255));
            let top = Pos2::new(c.x + s * 0.04, h_rect.top() + h_rect.height() * 0.22);
            let elbow = Pos2::new(c.x - s * 0.12, h_rect.bottom() - h_rect.height() * 0.25);
            let end = Pos2::new(c.x + s * 0.22, h_rect.bottom() - h_rect.height() * 0.25);
            p.line_segment([top, elbow], st);
            p.line_segment([elbow, end], st);
        }
        "mercedes" => {
            let rad = s * 0.46;
            p.circle_filled(c, rad, Color32::from_rgb(22, 28, 36));
            p.circle_stroke(c, rad, Stroke::new(1.3_f32, Color32::from_rgb(0, 206, 188)));
            let outer = rad * 0.78;
            let inner = rad * 0.18;
            let star_col = Color32::from_rgb(236, 242, 250);
            for i in 0..3 {
                let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * (std::f32::consts::TAU / 3.0);
                let tip = c + egui::vec2(ang.cos() * outer, ang.sin() * outer);
                let l = c + egui::vec2((ang - 0.65).cos() * inner, (ang - 0.65).sin() * inner);
                let r = c + egui::vec2((ang + 0.65).cos() * inner, (ang + 0.65).sin() * inner);
                p.add(Shape::convex_polygon(vec![c, l, tip, r], star_col, Stroke::NONE));
            }
        }
        "lambo" => {
            let r = rect.shrink2(egui::vec2(s * 0.11, s * 0.05));
            let gold = Color32::from_rgb(238, 198, 68);
            p.add(Shape::convex_polygon(
                rounded_shield_pts(r, 1.0),
                Color32::from_rgb(16, 18, 22),
                Stroke::new(1.3_f32, gold),
            ));
            p.text(
                c + egui::vec2(0.0, -s * 0.02),
                egui::Align2::CENTER_CENTER,
                "L",
                egui::FontId::proportional(s * 0.56),
                gold,
            );
        }
        "corvette" => {
            let rad = s * 0.46;
            p.circle_filled(c, rad, Color32::from_rgb(20, 24, 32));
            p.circle_stroke(c, rad, Stroke::new(1.25_f32, Color32::from_rgb(220, 228, 240)));
            let w = rad * 0.64;
            let h = rad * 0.46;
            p.add(Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - w, c.y - h * 0.72),
                    Pos2::new(c.x - 0.5, c.y - h * 0.16),
                    Pos2::new(c.x - 0.5, c.y + h * 0.78),
                    Pos2::new(c.x - w * 0.80, c.y + h * 0.24),
                ],
                Color32::from_rgb(218, 36, 48),
                Stroke::NONE,
            ));
            p.add(Shape::convex_polygon(
                vec![
                    Pos2::new(c.x + 0.5, c.y - h * 0.16),
                    Pos2::new(c.x + w, c.y - h * 0.72),
                    Pos2::new(c.x + w * 0.80, c.y + h * 0.24),
                    Pos2::new(c.x + 0.5, c.y + h * 0.78),
                ],
                Color32::from_rgb(240, 244, 250),
                Stroke::NONE,
            ));
            let sq = (h * 0.36).max(2.0);
            p.rect_filled(Rect::from_min_size(Pos2::new(c.x + 1.0, c.y - h * 0.10), egui::vec2(sq, sq)), 0.0, Color32::from_rgb(22, 26, 34));
            p.rect_filled(Rect::from_min_size(Pos2::new(c.x + 1.0 + sq, c.y + h * 0.20), egui::vec2(sq * 0.85, sq * 0.85)), 0.0, Color32::from_rgb(22, 26, 34));
        }
        _ => {
            p.rect_filled(rect.shrink(s * 0.08), 4.0, Color32::from_rgb(48, 56, 72));
            p.rect_stroke(rect.shrink(s * 0.08), 4.0, Stroke::new(1.0_f32, Color32::from_rgb(90, 104, 128)), StrokeKind::Inside);
        }
    }
}

fn rounded_shield_pts(r: Rect, _taper: f32) -> Vec<Pos2> {
    vec![
        Pos2::new(r.left(), r.top()),
        Pos2::new(r.right(), r.top()),
        Pos2::new(r.right() - r.width() * 0.05, r.bottom() - r.height() * 0.34),
        Pos2::new(r.center().x, r.bottom()),
        Pos2::new(r.left() + r.width() * 0.05, r.bottom() - r.height() * 0.34),
    ]
}

fn draw_quadrant_wedge(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    start_rad: f32,
    end_rad: f32,
    color: Color32,
) {
    const STEPS: usize = 10;
    let mut pts = Vec::with_capacity(STEPS + 2);
    pts.push(center);
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let a = start_rad + (end_rad - start_rad) * t;
        pts.push(center + egui::vec2(a.cos() * radius, a.sin() * radius));
    }
    painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
}
