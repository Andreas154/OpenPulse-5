//! The original GTK4 / Libadwaita desktop application, with its device logic in Rust.
mod backend;
mod icons;
mod layout;
mod settings;
mod wheel;

use crate::protocol::{Command, Notification, BRIGHTNESS_MAX, BRIGHTNESS_MIN, THEMES};
use backend::{Event, Worker};
use gtk4::{self as gtk, gio, glib};
use libadwaita::{self as adw, prelude::*};
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
    time::Duration,
};

const PRESET_COLORS: [(&str, [u8; 3]); 8] = [
    ("Red", [255, 0, 0]),
    ("JBL Orange", [255, 90, 31]),
    ("Amber", [255, 200, 0]),
    ("Green", [0, 230, 64]),
    ("Cyan", [0, 210, 255]),
    ("Blue", [45, 115, 255]),
    ("Magenta", [220, 45, 255]),
    ("White", [255, 255, 255]),
];

pub fn run(preview: bool) -> glib::ExitCode {
    glib::set_prgname(Some("openpulse5"));
    let app = adw::Application::builder()
        .application_id("org.openpulse5.App")
        .flags(if preview {
            gio::ApplicationFlags::NON_UNIQUE
        } else {
            gio::ApplicationFlags::empty()
        })
        .build();
    let active = Rc::new(RefCell::new(None::<Rc<Controller>>));
    let slot = Rc::clone(&active);
    app.connect_startup(move |app| {
        layout::stylesheet();
        shortcuts(app, &slot);
    });
    let slot = Rc::clone(&active);
    app.connect_activate(move |app| {
        if let Some(ctrl) = slot.borrow().as_ref() {
            ctrl.view.window.present();
            return;
        }
        let ctrl = Controller::new(app);
        let weak = Rc::downgrade(&slot);
        ctrl.view.window.connect_close_request(move |_| {
            if let Some(slot) = weak.upgrade() {
                slot.borrow_mut().take();
            }
            glib::Propagation::Proceed
        });
        ctrl.view.window.present();
        if !preview {
            ctrl.connect();
        }
        *slot.borrow_mut() = Some(ctrl);
    });
    let status = app.run_with_args(&["openpulse5"]);
    active.borrow_mut().take();
    status
}

fn shortcuts(app: &adw::Application, slot: &Rc<RefCell<Option<Rc<Controller>>>>) {
    let register = |name: &str, accel: &str, action: WindowAction| {
        let shortcut = gio::SimpleAction::new(name, None);
        let weak = Rc::downgrade(slot);
        shortcut.connect_activate(move |_, _| {
            let ctrl = weak.upgrade().and_then(|s| s.borrow().clone());
            if let Some(c) = ctrl {
                match action {
                    WindowAction::Theme(id) => c.select_theme(id),
                    WindowAction::Lights => c.toggle_lights(),
                    WindowAction::Brightness(delta) => c
                        .view
                        .brightness
                        .set_value(c.view.brightness.value() + f64::from(delta)),
                    WindowAction::Reconnect => c.connect(),
                    WindowAction::RestoreWeather => {
                        if c.worker.write(Command::RestoreWeather) {
                            c.toast("Restored all 5 Weather patterns");
                        } else {
                            c.toast("Connect to Pulse 5 first");
                        }
                    }
                    WindowAction::PaintCanvas => {
                        if c.worker.write(Command::CanvasSolid {
                            pattern: c.pattern.get(),
                            rgb: c.rgb.get(),
                        }) {
                            c.toast("Sent color to Canvas");
                        } else {
                            c.toast("Connect to Pulse 5 first");
                        }
                    }
                }
            }
        });
        app.add_action(&shortcut);
        if !accel.is_empty() {
            app.set_accels_for_action(&format!("app.{name}"), &[accel]);
        }
    };
    for (i, t) in THEMES.iter().enumerate() {
        register(
            &format!("theme_{}", i + 1),
            &format!("<Control>{}", i + 1),
            WindowAction::Theme(t.id),
        );
    }
    for (name, key, action) in [
        ("toggle_lights", "<Control>l", WindowAction::Lights),
        ("bri_up", "<Control>Up", WindowAction::Brightness(6)),
        ("bri_down", "<Control>Down", WindowAction::Brightness(-6)),
        ("reconnect", "<Control>r", WindowAction::Reconnect),
    ] {
        register(name, key, action);
    }
    // These handlers existed in the original code but were not bound to any
    // visible button. Keep their commands available without changing the layout.
    register("restore_weather", "", WindowAction::RestoreWeather);
    register("paint_canvas", "", WindowAction::PaintCanvas);
    let quit = gio::SimpleAction::new("quit", None);
    let weak = app.downgrade();
    quit.connect_activate(move |_, _| {
        if let Some(app) = weak.upgrade() {
            app.quit();
        }
    });
    app.add_action(&quit);
    app.set_accels_for_action("app.quit", &["<Control>q"]);
}
#[derive(Clone, Copy)]
enum WindowAction {
    Theme(u8),
    Lights,
    Brightness(i32),
    Reconnect,
    RestoreWeather,
    PaintCanvas,
}

struct Controller {
    view: layout::View,
    cfg: RefCell<settings::Settings>,
    worker: Worker,
    listening: Cell<bool>,
    syncing: Cell<bool>,
    theme: Cell<u8>,
    pattern: Cell<u8>,
    checks: RefCell<Vec<(u8, gtk::Image)>>,
    rgb: Cell<[u8; 3]>,
    tempo: Cell<u8>,
    restore_theme: Cell<u8>,
    pending_brightness: Cell<Option<u8>>,
    brightness_timer: Cell<bool>,
    pending_connection: Cell<bool>,
}
impl Controller {
    fn new(app: &adw::Application) -> Rc<Self> {
        let cfg = settings::Settings::load();
        let ctrl = Rc::new_cyclic(|weak: &Weak<Self>| {
            let listener = weak.clone();
            let view = layout::View::new(
                app,
                &cfg.speaker_name,
                cfg.theme_mode == "light",
                move |rgb| {
                    if let Some(c) = listener.upgrade() {
                        c.pick_color(rgb, false);
                    }
                },
            );
            Self {
                view,
                cfg: RefCell::new(cfg),
                worker: Worker::spawn(),
                listening: Cell::new(false),
                syncing: Cell::new(false),
                theme: Cell::new(1),
                pattern: Cell::new(1),
                checks: RefCell::new(Vec::new()),
                rgb: Cell::new([255, 90, 31]),
                tempo: Cell::new(2),
                restore_theme: Cell::new(1),
                pending_brightness: Cell::new(None),
                brightness_timer: Cell::new(false),
                pending_connection: Cell::new(false),
            }
        });
        ctrl.wire();
        ctrl.rebuild_patterns();
        ctrl.refresh_buttons();
        ctrl.refresh_readouts();
        apply_theme(&ctrl.cfg.borrow().theme_mode);
        ctrl
    }
    fn wire(self: &Rc<Self>) {
        let v = &self.view;
        let w = Rc::downgrade(self);
        v.reconnect.connect_clicked(move |_| {
            if let Some(c) = w.upgrade() {
                c.connect();
            }
        });
        let w = Rc::downgrade(self);
        v.name.connect_activate(move |_| {
            if let Some(c) = w.upgrade() {
                c.rename();
            }
        });
        let w = Rc::downgrade(self);
        v.save.connect_clicked(move |_| {
            if let Some(c) = w.upgrade() {
                c.rename();
            }
        });
        for (button, mode) in [(&v.dark, "dark"), (&v.light, "light")] {
            let w = Rc::downgrade(self);
            button.connect_toggled(move |b| {
                if b.is_active() {
                    if let Some(c) = w.upgrade() {
                        c.cfg.borrow_mut().theme_mode = mode.into();
                        let _ = c.save_config();
                        apply_theme(mode);
                    }
                }
            });
        }
        for ((_, rgb), b) in PRESET_COLORS.into_iter().zip(&v.swatches) {
            let w = Rc::downgrade(self);
            b.connect_clicked(move |_| {
                if let Some(c) = w.upgrade() {
                    c.pick_color(rgb, true);
                }
            });
        }
        let w = Rc::downgrade(self);
        v.color_loop.connect_active_notify(move |_| {
            if let Some(c) = w.upgrade() {
                if !c.syncing.get() {
                    c.refresh_readouts();
                    c.send_color();
                }
            }
        });
        for row in [&v.body, &v.bass] {
            let w = Rc::downgrade(self);
            row.connect_active_notify(move |_| {
                if let Some(c) = w.upgrade() {
                    if !c.syncing.get() {
                        c.write_zones(c.view.brightness.value().round_ties_even() as u8);
                    }
                }
            });
        }
        let w = Rc::downgrade(self);
        v.brightness.connect_value_changed(move |s| {
            if let Some(c) = w.upgrade() {
                c.brightness_changed(s.value().round_ties_even() as u8);
            }
        });
        for (t, (b, _)) in THEMES.iter().zip(&v.themes) {
            let w = Rc::downgrade(self);
            b.connect_clicked(move |_| {
                if let Some(c) = w.upgrade() {
                    c.select_theme(t.id);
                }
            });
        }
        for (i, b) in v.tempo.iter().enumerate() {
            let w = Rc::downgrade(self);
            b.connect_toggled(move |b| {
                if let Some(c) = w.upgrade() {
                    if b.is_active() && !c.syncing.get() {
                        let t = i as u8 + 1;
                        c.tempo.set(t);
                        c.worker.write(Command::Tempo(t));
                    }
                }
            });
        }
        let w = Rc::downgrade(self);
        v.ambient.connect_active_notify(move |s| {
            if let Some(c) = w.upgrade() {
                if !c.syncing.get() {
                    c.worker.write(Command::Ambient {
                        enabled: s.is_active(),
                        restore_theme: c.restore_theme.get(),
                    });
                }
            }
        });
        let w = Rc::downgrade(self);
        v.tone.connect_active_notify(move |s| {
            if let Some(c) = w.upgrade() {
                if !c.syncing.get() {
                    c.worker.write(Command::FeedbackTone(s.is_active()));
                }
            }
        });
    }
    fn connect(self: &Rc<Self>) {
        self.worker.find();
        self.pending_connection.set(true);
        self.pending_brightness.set(None);
        self.status(false, "Searching...", None);
        if !self.listening.replace(true) {
            let w = Rc::downgrade(self);
            glib::timeout_add_local(Duration::from_millis(32), move || {
                let Some(c) = w.upgrade() else {
                    return glib::ControlFlow::Break;
                };
                for e in c.worker.drain() {
                    c.event(e);
                }
                if c.pending_connection.get() {
                    glib::ControlFlow::Continue
                } else {
                    c.listening.set(false);
                    glib::ControlFlow::Break
                }
            });
        }
    }
    fn status(&self, online: bool, label: &str, detail: Option<&str>) {
        self.view.status.set_label(label);
        self.view.status.set_tooltip_text(detail);
        self.view.bt_icon.set_icon_name(Some(if online {
            "bluetooth-active-symbolic"
        } else {
            "bluetooth-disabled-symbolic"
        }));
        let (add, remove) = if online {
            ("success", "dim-label")
        } else {
            ("dim-label", "success")
        };
        self.view.bt_icon.remove_css_class(remove);
        self.view.bt_icon.add_css_class(add);
        self.view.status.remove_css_class(remove);
        self.view.status.add_css_class(add);
    }
    fn event(self: &Rc<Self>, event: Event) {
        match event {
            Event::Finding => self.status(false, "Searching...", None),
            Event::Connecting(address) => {
                self.status(false, &format!("Connecting {address}..."), None)
            }
            Event::Choose(mut devices) => {
                // The original implementation uses the first matching paired speaker,
                // with devices already connected to the OS sorted first by discovery.
                if !devices.is_empty() {
                    self.worker.open(devices.remove(0));
                }
            }
            Event::Online(device) => self.status(
                true,
                "Connected",
                Some(&format!("{} ({})", device.name, device.address)),
            ),
            Event::Offline(reason) => {
                let missing = reason.to_ascii_lowercase().contains("no paired pulse 5");
                self.pending_connection.set(false);
                self.view.battery.set_label("--%");
                self.status(
                    false,
                    if missing {
                        "Pulse 5 not found"
                    } else {
                        "Disconnected"
                    },
                    Some(&reason),
                );
            }
            Event::State(state) => self.notification(state),
            Event::Note(note) => self.toast(&note),
        }
    }
    fn notification(self: &Rc<Self>, event: Notification) {
        self.syncing.set(true);
        match event {
            Notification::Battery(n) => self.view.battery.set_label(&format!("{n}%")),
            Notification::Zones {
                brightness,
                body,
                bottom,
            } => {
                if self.pending_brightness.get().is_none() {
                    self.view.brightness.set_value(brightness.into());
                }
                self.view.body.set_active(body);
                self.view.bass.set_active(bottom);
            }
            Notification::Tempo(t) => self.tempo.set(t),
            Notification::Subpattern { theme, pattern } => {
                if theme != self.theme.replace(theme) {
                    self.rebuild_patterns();
                }
                self.pattern.set(pattern);
            }
            Notification::Theme { theme, color } => {
                if theme != self.theme.replace(theme) {
                    self.rebuild_patterns();
                }
                if let Some((looping, rgb)) = color {
                    self.rgb.set(rgb);
                    let [r, g, b] = rgb;
                    self.view.wheel.set_rgb(r, g, b);
                    self.view.color_loop.set_active(looping);
                }
            }
        }
        self.refresh_buttons();
        self.refresh_readouts();
        self.syncing.set(false);
    }
    fn rebuild_patterns(self: &Rc<Self>) {
        let list = &self.view.patterns;
        while let Some(row) = list.first_child() {
            list.remove(&row);
        }
        let mut checks = self.checks.borrow_mut();
        checks.clear();
        let Some(t) = THEMES.iter().find(|t| t.id == self.theme.get()) else {
            return;
        };
        if !t.patterns.iter().any(|&(_, id)| id == self.pattern.get()) {
            if let Some(&(_, id)) = t.patterns.first() {
                self.pattern.set(id);
            }
        }
        for &(name, pattern) in t.patterns {
            let row = adw::ActionRow::builder()
                .title(name)
                .activatable(true)
                .build();
            let chk = gtk::Image::from_icon_name("object-select-symbolic");
            chk.add_css_class("accent");
            chk.set_visible(pattern == self.pattern.get());
            row.add_suffix(&chk);
            let weak = Rc::downgrade(self);
            row.connect_activated(move |_| {
                if let Some(c) = weak.upgrade() {
                    c.pattern.set(pattern);
                    c.refresh_buttons();
                    c.worker.write(Command::Subpattern {
                        theme: c.theme.get(),
                        pattern,
                    });
                }
            });
            list.append(&row);
            checks.push((pattern, chk));
        }
    }
    fn refresh_buttons(&self) {
        for (t, (btn, img)) in THEMES.iter().zip(&self.view.themes) {
            // Avoid re-decoding SVGs when neither active state nor icon has changed.
            let active = t.id == self.theme.get();
            if active != btn.has_css_class("active") {
                if active {
                    btn.add_css_class("active")
                } else {
                    btn.remove_css_class("active")
                }
                img.set_paintable(icons::texture(t.id, active).as_ref());
            }
        }
        for (id, img) in self.checks.borrow().iter() {
            img.set_visible(*id == self.pattern.get());
        }
        if let Some(btn) = self
            .tempo
            .get()
            .checked_sub(1)
            .and_then(|t| self.view.tempo.get(usize::from(t)))
        {
            if !btn.is_active() {
                btn.set_active(true);
            }
        }
    }
    fn refresh_readouts(&self) {
        let bri = self.view.brightness.value().round_ties_even();
        let pct = ((bri - f64::from(BRIGHTNESS_MIN)) / f64::from(BRIGHTNESS_MAX - BRIGHTNESS_MIN)
            * 100.)
            .round_ties_even() as i32;
        self.view.brightness_pct.set_label(&format!("{pct}%"));
        let [r, g, b] = self.rgb.get();
        let enabled = !self.view.color_loop.is_active();
        self.view.hex.set_visible(enabled);
        self.view.hex.set_label(&format!("#{r:02X}{g:02X}{b:02X}"));
        for item in [
            self.view.wheel.widget().upcast_ref::<gtk::Widget>(),
            self.view.dots.upcast_ref(),
        ] {
            item.set_sensitive(enabled);
            item.set_opacity(if enabled { 1. } else { 0.35 });
        }
    }
    fn select_theme(self: &Rc<Self>, theme: u8) {
        self.theme.set(theme);
        self.restore_theme.set(theme);
        self.view.revealer.set_reveal_child(false);
        self.rebuild_patterns();
        self.refresh_buttons();
        let weak = self.view.revealer.downgrade();
        glib::timeout_add_local_once(Duration::from_millis(40), move || {
            if let Some(rev) = weak.upgrade() {
                rev.set_reveal_child(true);
            }
        });
        self.worker.write(Command::Theme(theme));
    }
    fn pick_color(&self, rgb: [u8; 3], preset: bool) {
        self.rgb.set(rgb);
        self.syncing.set(true);
        self.view.color_loop.set_active(false);
        self.syncing.set(false);
        if preset {
            let [r, g, b] = rgb;
            self.view.wheel.set_rgb(r, g, b);
        }
        self.refresh_readouts();
        self.send_color();
    }
    fn send_color(&self) {
        self.worker.write(Command::Color {
            theme: self.theme.get(),
            rgb: self.rgb.get(),
            color_loop: self.view.color_loop.is_active(),
        });
    }
    fn write_zones(&self, brightness: u8) {
        self.worker.write(Command::Zones {
            brightness,
            body: self.view.body.is_active(),
            bottom: self.view.bass.is_active(),
        });
    }
    fn brightness_changed(self: &Rc<Self>, bri: u8) {
        self.refresh_readouts();
        if self.syncing.get() {
            return;
        }
        self.pending_brightness.set(Some(bri));
        if !self.brightness_timer.replace(true) {
            let weak = Rc::downgrade(self);
            glib::timeout_add_local_once(Duration::from_millis(50), move || {
                if let Some(c) = weak.upgrade() {
                    c.brightness_timer.set(false);
                    if let Some(b) = c.pending_brightness.take() {
                        c.write_zones(b);
                    }
                }
            });
        }
    }
    fn toggle_lights(&self) {
        let on = !(self.view.body.is_active() || self.view.bass.is_active());
        self.syncing.set(true);
        self.view.body.set_active(on);
        self.view.bass.set_active(on);
        self.syncing.set(false);
        self.write_zones(self.view.brightness.value().round_ties_even() as u8);
    }
    fn save_config(&self) -> bool {
        if let Err(err) = self.cfg.borrow().save() {
            self.toast(&format!("Could not save settings: {err}"));
            false
        } else {
            true
        }
    }
    fn rename(&self) {
        let text = self.view.name.text();
        let name = text.trim();
        if name.is_empty() {
            return;
        }
        self.cfg.borrow_mut().speaker_name = name.into();
        if !self.save_config() {
            return;
        }
        self.view.title.set_label(name);
        self.view.window.set_title(Some(&format!("JBL {name}")));
        self.worker.rename(name);
        self.view.settings.popdown();
        self.toast(&format!("Renamed to {name}"));
    }
    fn toast(&self, msg: &str) {
        self.view.toast.add_toast(adw::Toast::new(msg));
    }
}
fn apply_theme(mode: &str) {
    adw::StyleManager::default().set_color_scheme(if mode == "light" {
        adw::ColorScheme::ForceLight
    } else {
        adw::ColorScheme::ForceDark
    });
}
