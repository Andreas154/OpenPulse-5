//! Cairo color wheel ported from the original PyGTK controller's widgets.py.

use gtk4::cairo::{Context, Format, ImageSurface};
use gtk4::glib::{self, ControlFlow};
use gtk4::prelude::*;
use gtk4::{DrawingArea, GestureClick, GestureDrag};
use std::cell::{Cell, RefCell};
use std::f64::consts::TAU;
use std::rc::Rc;
use std::time::Duration;

type Point = (f64, f64);
type Rgb = [u8; 3];

const CENTER: Point = (0.5, 0.5);

#[derive(Clone)]
pub struct ColorWheel {
    widget: DrawingArea,
    state: Rc<State>,
}

struct State {
    rgb: Cell<Rgb>,
    puck: Cell<Point>,
    target: Cell<Point>,
    is_animating: Cell<bool>,
    surface: RefCell<Option<ImageSurface>>,
    has_emit_timer: Cell<bool>,
    pending_rgb: Cell<Option<Rgb>>,
    on_color: Box<dyn Fn(u8, u8, u8)>,
    drag_start: Cell<Point>,
}

impl ColorWheel {
    pub fn new(on_color_selected: impl Fn(u8, u8, u8) + 'static) -> Self {
        let widget = DrawingArea::new();
        widget.set_content_width(184);
        widget.set_content_height(184);

        let state = Rc::new(State {
            rgb: Cell::new([255, 90, 31]),
            puck: Cell::new(CENTER),
            target: Cell::new(CENTER),
            is_animating: Cell::new(false),
            surface: RefCell::new(None),
            has_emit_timer: Cell::new(false),
            pending_rgb: Cell::new(None),
            on_color: Box::new(on_color_selected),
            drag_start: Cell::new((0.0, 0.0)),
        });

        {
            let state = state.clone();
            widget.set_draw_func(move |_, cr, width, height| {
                let _ = state.draw(cr, width, height);
            });
        }
        let drag = GestureDrag::new();
        {
            let wheel_state = state.clone();
            let area = widget.downgrade();
            drag.connect_drag_begin(move |_, x, y| {
                wheel_state.drag_start.set((x, y));
                if let Some(area) = area.upgrade() {
                    wheel_state.pick_at(&area, (x, y));
                }
            });
        }
        {
            let wheel_state = state.clone();
            let area = widget.downgrade();
            drag.connect_drag_update(move |_, dx, dy| {
                if let Some(area) = area.upgrade() {
                    let (x, y) = wheel_state.drag_start.get();
                    wheel_state.pick_at(&area, (x + dx, y + dy));
                }
            });
        }
        widget.add_controller(drag);
        let click = GestureClick::new();
        {
            let wheel_state = state.clone();
            let area = widget.downgrade();
            click.connect_pressed(move |_, _, x, y| {
                if let Some(area) = area.upgrade() {
                    wheel_state.pick_at(&area, (x, y));
                }
            });
        }
        widget.add_controller(click);
        Self { widget, state }
    }

    pub fn widget(&self) -> &DrawingArea {
        &self.widget
    }

    /// Sync an external RGB value without emitting another command to the speaker.
    pub fn set_rgb(&self, red: u8, green: u8, blue: u8) {
        let rgb = [red, green, blue];
        self.state.rgb.set(rgb);
        self.state.target.set(rgb_to_puck(rgb));
        if self.state.is_animating.replace(true) {
            return;
        }

        let area = self.widget.downgrade();
        let state = Rc::downgrade(&self.state);
        glib::timeout_add_local(Duration::from_millis(16), move || {
            let (Some(area), Some(state)) = (area.upgrade(), state.upgrade()) else {
                return ControlFlow::Break;
            };
            let (puck, finished) = animate_step(state.puck.get(), state.target.get());
            state.puck.set(puck);
            area.queue_draw();
            if finished {
                state.is_animating.set(false);
                ControlFlow::Break
            } else {
                ControlFlow::Continue
            }
        });
    }
}

impl State {
    fn draw(&self, cr: &Context, width: i32, height: i32) -> Result<(), gtk4::cairo::Error> {
        let Some(wheel) = Geometry::new(width, height) else {
            return Ok(());
        };

        // Make an opaque square, then let Cairo clip the edge with antialiasing.
        let mut cached = self.surface.borrow_mut();
        if cached.as_ref().is_none_or(|s| s.width() != wheel.size) {
            *cached = make_hsv_surface(wheel.size);
        }
        let Some(surface) = cached.as_ref() else {
            return Ok(());
        };
        let (ox, oy) = wheel.origin;
        let (cx, cy) = wheel.center();
        cr.save()?;
        cr.arc(cx, cy, wheel.radius, 0.0, TAU);
        cr.clip();
        cr.set_source_surface(surface, ox, oy)?;
        cr.paint()?;
        cr.restore()?;

        cr.arc(cx, cy, wheel.radius, 0.0, TAU);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.14);
        cr.set_line_width(1.5);
        cr.stroke()?;

        let (px, py) = wheel.at_normalized(self.puck.get());
        let [red, green, blue] = self.rgb.get().map(|channel| f64::from(channel) / 255.0);
        cr.arc(px, py, 9.0, 0.0, TAU);
        cr.set_source_rgb(red, green, blue);
        cr.fill_preserve()?;
        cr.set_source_rgb(0.98, 0.98, 0.99);
        cr.set_line_width(2.5);
        cr.stroke()
    }

    fn pick_at(self: &Rc<Self>, area: &DrawingArea, point: Point) {
        let Some(wheel) = Geometry::new(area.width(), area.height()) else {
            return;
        };
        let (rgb, puck) = wheel.pick(point);
        self.rgb.set(rgb);
        self.puck.set(puck);
        self.target.set(puck);
        area.queue_draw();
        self.pending_rgb.set(Some(rgb));
        if self.has_emit_timer.replace(true) {
            return;
        }

        let state = Rc::downgrade(self);
        glib::timeout_add_local(Duration::from_millis(50), move || {
            if let Some(state) = state.upgrade() {
                state.has_emit_timer.set(false);
                if let Some([red, green, blue]) = state.pending_rgb.take() {
                    (state.on_color)(red, green, blue);
                }
            }
            ControlFlow::Break
        });
    }
}

struct Geometry {
    size: i32,
    origin: Point,
    radius: f64,
}

impl Geometry {
    fn new(width: i32, height: i32) -> Option<Self> {
        let size = width.min(height);
        (size >= 24).then_some(Self {
            size,
            origin: (
                f64::from(width - size) / 2.0,
                f64::from(height - size) / 2.0,
            ),
            radius: f64::from(size) / 2.0 - 8.0,
        })
    }

    fn at_normalized(&self, (x, y): Point) -> Point {
        let size = f64::from(self.size);
        (self.origin.0 + x * size, self.origin.1 + y * size)
    }

    fn center(&self) -> Point {
        self.at_normalized(CENTER)
    }

    fn pick(&self, (x, y): Point) -> (Rgb, Point) {
        let (cx, cy) = self.center();
        let (mut dx, mut dy) = (x - cx, y - cy);
        let mut distance = dx.hypot(dy);
        if distance > self.radius {
            let scale = self.radius / distance;
            dx *= scale;
            dy *= scale;
            distance = self.radius;
        }

        let rgb = hsv_to_rgb(hue(dx, dy), distance / self.radius);
        let size = f64::from(self.size);
        let (ox, oy) = self.origin;
        let puck = ((cx + dx - ox) / size, (cy + dy - oy) / size);
        (rgb, puck)
    }
}

fn hue(dx: f64, dy: f64) -> f64 {
    (dy.atan2(dx) / TAU).rem_euclid(1.0)
}

fn hsv_to_rgb(hue: f64, saturation: f64) -> Rgb {
    // Match Python colorsys.hsv_to_rgb with value fixed at 1.
    let f = hue * 6.0;
    let sector = f as usize;
    let f = f - sector as f64;
    let p = 1.0 - saturation;
    let q = 1.0 - saturation * f;
    let t = 1.0 - saturation * (1.0 - f);
    match sector % 6 {
        0 => [1.0, t, p],
        1 => [q, 1.0, p],
        2 => [p, 1.0, t],
        3 => [p, q, 1.0],
        4 => [t, p, 1.0],
        _ => [1.0, p, q],
    }
    .map(|component| (component * 255.0) as u8)
}

fn rgb_to_puck(rgb: Rgb) -> Point {
    let [red, green, blue] = rgb.map(|c| f64::from(c) / 255.0);
    let maximum = red.max(green).max(blue);
    let minimum = red.min(green).min(blue);
    if maximum == minimum {
        return CENTER;
    }

    // Same channel normalization, tie order and offsets as colorsys.rgb_to_hsv.
    let range = maximum - minimum;
    let (rc, gc, bc) = (
        (maximum - red) / range,
        (maximum - green) / range,
        (maximum - blue) / range,
    );
    let h = if maximum == red {
        bc - gc
    } else if maximum == green {
        2.0 + rc - bc
    } else {
        4.0 + gc - rc
    };
    let angle = (h / 6.0).rem_euclid(1.0) * TAU;
    let scale = 0.43 * (range / maximum);
    (0.5 + scale * angle.cos(), 0.5 + scale * angle.sin())
}

fn animate_step((cx, cy): Point, (tx, ty): Point) -> (Point, bool) {
    let (dx, dy) = (tx - cx, ty - cy);
    if dx.hypot(dy) < 0.002 {
        ((tx, ty), true)
    } else {
        ((cx + dx * 0.28, cy + dy * 0.28), false)
    }
}

fn make_hsv_surface(size: i32) -> Option<ImageSurface> {
    let mut surface = ImageSurface::create(Format::ARgb32, size, size).ok()?;
    let stride = surface.stride() as usize;
    let center = f64::from(size) / 2.0;
    let radius = center - 8.0;
    {
        let mut data = surface.data().ok()?;
        for y in 0..size {
            let dy = f64::from(y) - center;
            for x in 0..size {
                let dx = f64::from(x) - center;
                let [r, g, b] = hsv_to_rgb(hue(dx, dy), (dx.hypot(dy) / radius).min(1.0));
                let idx = y as usize * stride + x as usize * 4;
                // Cairo ARGB32 is native-endian, BGRA on the original little-endian host.
                let argb = 0xff00_0000 | u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b);
                data[idx..idx + 4].copy_from_slice(&argb.to_ne_bytes());
            }
        }
    }
    surface.mark_dirty();
    Some(surface)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_point(actual: Point, expected: Point) {
        assert!((actual.0 - expected.0).abs() < 1e-12);
        assert!((actual.1 - expected.1).abs() < 1e-12);
    }

    #[test]
    fn original_wheel_samples_in_non_square_container() {
        assert!(Geometry::new(300, 23).is_none());
        let geometry = Geometry::new(306, 185).unwrap();
        assert_eq!(geometry.origin, (60.5, 0.0));
        assert_eq!(geometry.center(), (153.0, 92.5));
        assert_eq!(geometry.radius, 84.5);

        // Independent expected coordinates and colors from the original Python widget.
        for (point, rgb, norm) in [
            ((153.0, 92.5), [255, 255, 255], (0.5, 0.5)),
            ((253.0, 92.5), [255, 0, 0], (0.9567567567567568, 0.5)),
            ((153.0, 192.5), [127, 255, 0], (0.5, 0.9567567567567568)),
            ((53.0, 92.5), [0, 255, 255], (0.043243243243243246, 0.5)),
            ((153.0, -7.5), [127, 0, 255], (0.5, 0.043243243243243246)),
            (
                (171.0, 135.5),
                [237, 255, 114],
                (0.5972972972972973, 0.7324324324324325),
            ),
            (
                (121.0, 70.5),
                [137, 187, 255],
                (0.327027027027027, 0.3810810810810811),
            ),
        ] {
            let (actual, puck) = geometry.pick(point);
            assert_eq!(actual, rgb);
            assert_point(puck, norm);
        }
    }

    #[test]
    fn external_color_animation_matches_original() {
        for (rgb, expected) in [
            ([0, 0, 0], CENTER),
            ([50, 50, 50], CENTER),
            ([255, 255, 255], CENTER),
            ([255, 90, 31], (0.8634478517820812, 0.6028698448470597)),
            ([0, 128, 255], (0.12716839607779934, 0.285765093607976)),
            ([129, 255, 42], (0.46561840447024705, 0.857527121926505)),
            ([236, 34, 168], (0.7827592594564579, 0.2643973100622298)),
        ] {
            assert_point(rgb_to_puck(rgb), expected);
        }
        let (puck, finished) = animate_step(CENTER, (0.75, 0.25));
        assert!(!finished);
        assert_point(puck, (0.57, 0.43));
        let target = (0.501, 0.499);
        assert_eq!(animate_step(CENTER, target), (target, true));
    }

    #[test]
    fn cairo_hsv_field_keeps_opaque_pixels_and_native_channel_order() {
        let mut surface = make_hsv_surface(184).unwrap();
        let stride = surface.stride() as usize;
        let pixels = surface.data().unwrap();
        let pixel = |x: usize, y: usize| {
            let index: usize = y * stride + x * 4;
            u32::from_ne_bytes(pixels[index..index + 4].try_into().unwrap())
        };
        assert_eq!(pixel(92, 92), 0xffff_ffff);
        assert_eq!(pixel(176, 92), 0xffff_0000);
        assert_eq!(pixel(8, 92), 0xff00_ffff);
        assert_eq!(pixel(92, 8), 0xff7f_00ff);
        assert_eq!(pixel(92, 176), 0xff7f_ff00);
    }
}
