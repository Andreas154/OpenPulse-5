use eframe::egui::{self, Color32 as C, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};
use std::f32::consts::TAU;

pub(super) fn rgb([r, g, b]: [u8; 3]) -> C {
    C::from_rgb(r, g, b)
}
pub(super) fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}
pub(super) fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 || !s.is_ascii() {
        return None;
    }
    let bits = u32::from_str_radix(s, 16).ok()?;
    Some([(bits >> 16) as u8, (bits >> 8) as u8, bits as u8])
}
fn hsv(h: f32, s: f32) -> [u8; 3] {
    let h = h.rem_euclid(1.) * 6.;
    let f = h.fract();
    let a = 1. - s;
    let b = 1. - s * f;
    let c = 1. - s * (1. - f);
    (match h as u32 {
        0 => [1., c, a],
        1 => [b, 1., a],
        2 => [a, 1., c],
        3 => [a, b, 1.],
        4 => [c, a, 1.],
        _ => [1., a, b],
    })
    .map(|x| (255. * x).round() as u8)
}
fn hue_sat(c: [u8; 3]) -> (f32, f32) {
    let [r, g, b] = c.map(|x| x as f32 / 255.);
    let max = r.max(g).max(b);
    let delta = max - r.min(g).min(b);
    if delta <= f32::EPSILON {
        return (0., 0.);
    }
    let h = if max == r {
        (g - b) / delta
    } else if max == g {
        2. + (b - r) / delta
    } else {
        4. + (r - g) / delta
    };
    (h.rem_euclid(6.) / 6., delta / max)
}
pub(super) fn wheel(ui: &mut Ui, current: [u8; 3], size: f32) -> Option<[u8; 3]> {
    let (r, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
    let center = r.center();
    let radius = (r.width() * 0.5 - 6.).max(1.);
    if ui.is_rect_visible(r) {
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(center, C::WHITE);
        const N: u32 = 96;
        for i in 0..N {
            let h = i as f32 / N as f32;
            let (y, x) = (TAU * h).sin_cos();
            mesh.colored_vertex(center + egui::vec2(x, y) * radius, rgb(hsv(h, 1.)));
            mesh.add_triangle(0, i + 1, (i + 1) % N + 1);
        }
        ui.painter().add(egui::Shape::mesh(mesh));
        let (h, s) = hue_sat(current);
        let (y, x) = (h * TAU).sin_cos();
        let puck = center + egui::vec2(x, y) * (s * radius);
        ui.painter()
            .circle(puck, 6.5, rgb(current), Stroke::new(2.0_f32, C::WHITE));
        ui.painter()
            .circle_stroke(puck, 8., Stroke::new(1.2_f32, C::from_black_alpha(140)));
    }
    let picked = if ui.is_enabled() && (response.clicked() || response.dragged()) {
        response.interact_pointer_pos().map(|pos| {
            let d = pos - center;
            hsv(d.y.atan2(d.x) / TAU, (d.length() / radius).min(1.))
        })
    } else {
        None
    };
    response
        .on_hover_text("Choose hue around the rim, or drag toward the middle for a softer color.");
    picked
}
pub(super) fn accent(ui: &Ui) -> C {
    if ui.visuals().dark_mode {
        C::from_rgb(255, 154, 106)
    } else {
        C::from_rgb(155, 57, 15)
    }
}
pub(super) fn muted(ui: &Ui) -> C {
    if ui.visuals().dark_mode {
        C::from_rgb(162, 173, 191)
    } else {
        C::from_rgb(83, 95, 111)
    }
}
pub(super) fn caption(ui: &mut Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .size(12.)
            .monospace()
            .color(muted(ui)),
    );
}
pub(super) fn card(ui: &mut Ui, tag: &str, title: &str, f: impl FnOnce(&mut Ui)) {
    egui::Frame::group(ui.style())
        .fill(ui.visuals().faint_bg_color)
        .inner_margin(17)
        .corner_radius(10)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(tag)
                        .monospace()
                        .small()
                        .color(accent(ui)),
                );
                ui.strong(egui::RichText::new(title).size(18.));
            });
            ui.add_space(5.);
            f(ui);
        });
    ui.add_space(8.);
}
pub(super) fn brand(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(34., 34.), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 10., C::from_rgb(255, 109, 66));
    for (i, h) in [5., 12., 20., 10., 5.].into_iter().enumerate() {
        let x = r.center().x + (i as f32 - 2.) * 4.5;
        p.rect_filled(
            Rect::from_center_size(Pos2::new(x, r.center().y), egui::vec2(2.5, h)),
            2.,
            C::from_rgb(38, 25, 32),
        );
    }
}
const TILE_COLORS: [C; 6] = [
    C::from_rgb(99, 212, 159),
    C::from_rgb(195, 150, 255),
    C::from_rgb(108, 192, 254),
    C::from_rgb(253, 151, 108),
    C::from_rgb(98, 207, 230),
    C::from_rgb(244, 145, 192),
];
pub(super) fn theme_tile(ui: &mut Ui, index: usize, label: &str, on: bool, width: f32) -> Response {
    let (r, resp) = ui.allocate_exact_size(egui::vec2(width, 47.), Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            ui.is_enabled(),
            on,
            label,
        )
    });
    let mut color = TILE_COLORS[index];
    if !ui.visuals().dark_mode {
        color = color.gamma_multiply(0.57).to_opaque();
    }
    if ui.is_rect_visible(r) {
        let paint = ui.painter();
        let bg = if on {
            ui.visuals().selection.bg_fill
        } else if resp.hovered() {
            ui.visuals().widgets.hovered.bg_fill
        } else {
            ui.visuals().extreme_bg_color
        };
        paint.rect_filled(r, 7., bg);
        if on || resp.has_focus() {
            paint.rect_stroke(
                r,
                7.,
                Stroke::new(1.3_f32, if on { color } else { ui.visuals().text_color() }),
                egui::StrokeKind::Inside,
            );
        }
        let x = r.left() + 9.;
        let y = r.center().y;
        // Six distinct rhythmic signatures; labels remain readable without color.
        for (i, h) in [
            [4., 9., 15., 11., 6.],
            [14., 7., 13., 5., 12.],
            [4., 7., 11., 7., 4.],
            [12., 8., 14., 8., 5.],
            [5., 7., 9., 12., 15.],
            [12., 6., 10., 5., 14.],
        ][index]
            .into_iter()
            .enumerate()
        {
            paint.rect_filled(
                Rect::from_center_size(Pos2::new(x + i as f32 * 2.7, y), egui::vec2(1.7, h)),
                1.,
                color,
            );
        }
        paint.text(
            egui::pos2(x + 16., y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(14.),
            ui.visuals().text_color(),
        );
    }
    resp
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hex_input() {
        assert_eq!(parse_hex(" #00aaFC "), Some([0, 170, 252]));
        assert_eq!(parse_hex("éffaa0"), None);
        assert_eq!(parse_hex("00ABCD00"), None);
    }
    #[test]
    fn wheel_round_trip() {
        for i in 0..70 {
            let c = hsv(i as f32 / 70., 0.75);
            let (h, s) = hue_sat(c);
            assert_eq!(hsv(h, s), c)
        }
    }
}
