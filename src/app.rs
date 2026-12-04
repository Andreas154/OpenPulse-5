//! Native, event-driven lighting studio. Preview changes are never replayed on connect.
mod settings;
mod widgets;
mod worker;
use crate::protocol::{
    has_canvas_palette, Command, Notification, BRIGHTNESS_MAX, BRIGHTNESS_MIN, THEMES,
};
use crate::transport::Device;
use eframe::egui::{self, RichText, Ui};
use settings::Settings;
use std::time::{Duration, Instant};
use widgets::{accent, caption, card, hex, muted};
use worker::{Event, Request, Worker};

#[derive(Default)]
enum Link {
    #[default]
    Finding,
    Connecting(String),
    Choose(Vec<Device>),
    Ready(Device),
    Offline(String),
}
struct Studio {
    theme: u8,
    pattern: u8,
    rgb: [u8; 3],
    color_loop: bool,
    brightness: u8,
    body: bool,
    bottom: bool,
    tempo: u8,
    ambient: bool,
    tone: bool,
}
impl Default for Studio {
    fn default() -> Self {
        Self {
            theme: 1,
            pattern: 1,
            rgb: [255, 90, 31],
            color_loop: false,
            brightness: BRIGHTNESS_MAX,
            body: true,
            bottom: false,
            tempo: 2,
            ambient: false,
            tone: false,
        }
    }
}
impl Studio {
    fn set_theme(&mut self, id: u8) {
        if self.theme == id {
            return;
        }
        self.theme = id;
        self.pattern = THEMES
            .iter()
            .find(|t| t.id == id)
            .and_then(|t| t.patterns.first())
            .map(|p| p.1)
            .unwrap_or(0);
        if id == 0xc1 {
            self.color_loop = false;
        }
    }
    fn zones(&self) -> Command {
        Command::Zones {
            brightness: self.brightness,
            body: self.body,
            bottom: self.bottom,
        }
    }
    fn color(&self) -> Command {
        if self.theme == 0xc1 {
            Command::CanvasSolid {
                pattern: self.pattern,
                rgb: self.rgb,
            }
        } else {
            Command::Color {
                theme: self.theme,
                rgb: self.rgb,
                color_loop: self.color_loop,
            }
        }
    }
}
const SWATCHES: [(&str, [u8; 3]); 8] = [
    ("Red", [255, 0, 0]),
    ("JBL orange", [255, 90, 31]),
    ("Amber", [255, 200, 0]),
    ("Green", [0, 230, 64]),
    ("Cyan", [0, 210, 255]),
    ("Blue", [45, 115, 255]),
    ("Magenta", [220, 45, 255]),
    ("White", [255, 255, 255]),
];

pub struct OpenPulseApp {
    settings: Settings,
    name_input: String,
    settings_open: bool,
    color_input: String,
    worker: Worker,
    generation: u64,
    link: Link,
    battery: Option<u8>,
    studio: Studio,
    // Per-channel coalescing for continuous controls. First change starts a short window;
    // final drag positions always flush even after the pointer stops moving.
    pending_color: Option<(Instant, Command)>,
    pending_zones: Option<(Instant, Command)>,
    note: Option<(Instant, String)>,
    ambient_restore: u8,
}
impl OpenPulseApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::start(&cc.egui_ctx, false)
    }
    pub fn preview(cc: &eframe::CreationContext<'_>) -> Self {
        Self::start(&cc.egui_ctx, true)
    }
    fn start(ctx: &egui::Context, preview: bool) -> Self {
        let settings = Settings::load();
        apply_appearance(ctx, &settings.theme_mode);
        let studio = Studio::default();
        let worker = Worker::spawn(ctx.clone());
        let link = if preview {
            Link::Offline("Use Reconnect when you are ready to control a paired speaker.".into())
        } else {
            let _ = worker.tx.send((1, Request::Find));
            Link::Finding
        };
        Self {
            color_input: hex(studio.rgb),
            name_input: settings.speaker_name.clone(),
            settings,
            settings_open: false,
            worker,
            generation: 1,
            link,
            battery: None,
            studio,
            pending_color: None,
            pending_zones: None,
            note: None,
            ambient_restore: 1,
        }
    }
    fn online(&self) -> bool {
        matches!(self.link, Link::Ready(_))
    }
    fn send(&mut self, cmd: Command) {
        if self.online()
            && self
                .worker
                .tx
                .send((self.generation, Request::Write(cmd)))
                .is_err()
        {
            self.link =
                Link::Offline("Bluetooth worker stopped. Relaunch OpenPulse to retry.".into());
        }
    }
    fn say(&mut self, msg: impl Into<String>) {
        self.note = Some((Instant::now(), msg.into()));
    }
    fn connect(&mut self, dev: Option<Device>) {
        self.generation = self.generation.wrapping_add(1);
        self.battery = None;
        self.note = None;
        self.pending_color = None;
        self.pending_zones = None;
        let req = match dev {
            Some(d) => {
                self.link = Link::Connecting(d.name.clone());
                Request::Open(d)
            }
            None => {
                self.link = Link::Finding;
                Request::Find
            }
        };
        if self.worker.tx.send((self.generation, req)).is_err() {
            self.link =
                Link::Offline("Bluetooth worker stopped. Relaunch OpenPulse to retry.".into());
        }
    }
    fn read_events(&mut self) {
        while let Ok((id, e)) = self.worker.rx.try_recv() {
            if id != self.generation {
                continue;
            }
            match e {
                Event::Finding => self.link = Link::Finding,
                Event::Choose(d) => self.link = Link::Choose(d),
                Event::Connecting(name) => self.link = Link::Connecting(name),
                Event::Online(d) => {
                    self.link = Link::Ready(d);
                    self.studio = Studio::default();
                    self.color_input = hex(self.studio.rgb);
                    self.ambient_restore = self.studio.theme;
                }
                Event::Offline(reason) => {
                    self.link = Link::Offline(reason);
                    self.battery = None;
                    self.pending_color = None;
                    self.pending_zones = None;
                }
                Event::Note(note) => self.say(note),
                Event::State(n) => match n {
                    Notification::Battery(n) => self.battery = Some(n.min(100)),
                    Notification::Zones {
                        brightness,
                        body,
                        bottom,
                    } => {
                        if self.pending_zones.is_none() {
                            self.studio.brightness =
                                brightness.clamp(BRIGHTNESS_MIN, BRIGHTNESS_MAX);
                            self.studio.body = body;
                            self.studio.bottom = bottom;
                        }
                    }
                    Notification::Tempo(n) => self.studio.tempo = n,
                    Notification::Subpattern { theme, pattern } => {
                        self.studio.set_theme(theme);
                        self.studio.pattern = pattern;
                    }
                    Notification::Theme { theme, color } => {
                        self.studio.set_theme(theme);
                        if self.pending_color.is_none() {
                            if let Some((l, c)) = color {
                                self.studio.color_loop = l && theme != 0xc1;
                                self.studio.rgb = c;
                                self.color_input = hex(c);
                            }
                        }
                    }
                },
            }
        }
    }
    fn flush(&mut self, force: bool, ctx: &egui::Context) {
        let tick = Duration::from_millis(75);
        for zones in [false, true] {
            let slot = if zones {
                &mut self.pending_zones
            } else {
                &mut self.pending_color
            };
            if let Some((t, _)) = slot {
                let remaining = tick.saturating_sub(t.elapsed());
                if force || remaining.is_zero() {
                    let (_, cmd) = slot.take().unwrap();
                    self.send(cmd);
                } else {
                    ctx.request_repaint_after(remaining);
                }
            }
        }
    }
    fn select_theme(&mut self, id: u8, ctx: &egui::Context) {
        self.flush(true, ctx);
        self.studio.set_theme(id);
        self.studio.ambient = false;
        self.ambient_restore = id;
        self.send(Command::Theme(id));
    }
    fn set_color(&mut self, c: [u8; 3]) {
        self.studio.rgb = c;
        self.color_input = hex(c);
        if self.online() {
            let cmd = self.studio.color();
            self.pending_color.get_or_insert((Instant::now(), cmd)).1 = cmd;
        }
    }
    fn queue_zones(&mut self) {
        if self.online() {
            let cmd = self.studio.zones();
            self.pending_zones.get_or_insert((Instant::now(), cmd)).1 = cmd;
        }
    }
    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.settings_open || ctx.memory(|m| m.focused() == Some(egui::Id::new("color_hex"))) {
            return;
        }
        use egui::Key::*;
        let key = |k| {
            ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::COMMAND, k)
                    || i.consume_key(egui::Modifiers::CTRL, k)
            })
        };
        if key(Q) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close)
        }
        if key(R) {
            self.connect(None)
        }
        if key(L) {
            let on = !(self.studio.body || self.studio.bottom);
            self.studio.body = on;
            self.studio.bottom = on;
            self.queue_zones();
        }
        let delta = if key(ArrowUp) {
            6
        } else if key(ArrowDown) {
            -6
        } else {
            0
        };
        if delta != 0 {
            self.studio.brightness = (self.studio.brightness as i32 + delta)
                .clamp(BRIGHTNESS_MIN as i32, BRIGHTNESS_MAX as i32)
                as u8;
            self.queue_zones();
        }
        for (t, k) in THEMES.iter().zip([Num1, Num2, Num3, Num4, Num5, Num6]) {
            if key(k) {
                self.select_theme(t.id, ctx)
            }
        }
    }
    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            widgets::brand(ui);
            ui.vertical(|ui| {
                ui.label(RichText::new("OpenPulse 5").size(23.).strong());
                caption(ui, "SPEAKER LIGHTING STUDIO");
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Settings").clicked() {
                    self.settings_open = true;
                    self.name_input = self.settings.speaker_name.clone();
                }
                if ui
                    .add_enabled(
                        !matches!(self.link, Link::Finding | Link::Connecting(_)),
                        egui::Button::new("Reconnect"),
                    )
                    .on_hover_text("Search for your paired Pulse 5")
                    .clicked()
                {
                    self.connect(None);
                }
            });
        });
        ui.add_space(8.);
        ui.separator();
        ui.add_space(4.);
        ui.horizontal_wrapped(|ui| {
            let (label, color) = match &self.link {
                Link::Ready(_) => (
                    "CONNECTED",
                    if ui.visuals().dark_mode {
                        egui::Color32::from_rgb(113, 225, 164)
                    } else {
                        egui::Color32::from_rgb(24, 111, 63)
                    },
                ),
                Link::Offline(_) => ("PREVIEW", accent(ui)),
                Link::Choose(_) => ("SELECT A DEVICE", accent(ui)),
                _ => ("CONNECTING", accent(ui)),
            };
            ui.label(
                RichText::new(label)
                    .size(12.)
                    .monospace()
                    .strong()
                    .color(color),
            );
            ui.separator();
            match &self.link {
                Link::Ready(dev) => {
                    ui.label(&self.settings.speaker_name)
                        .on_hover_text(format!("{} · {}", dev.name, dev.address));
                    let text = self
                        .battery
                        .map(|b| format!("Battery {b}%"))
                        .unwrap_or_else(|| "Battery unknown".into());
                    if ui
                        .small_button(text)
                        .on_hover_text("Refresh battery level")
                        .clicked()
                    {
                        self.send(Command::QueryBattery);
                    }
                }
                Link::Finding => {
                    ui.spinner();
                    ui.label("Looking for a paired Pulse 5…");
                }
                Link::Connecting(name) => {
                    ui.spinner();
                    ui.label(format!("Opening {name}…"));
                }
                Link::Choose(_) => {
                    ui.label("Choose which paired speaker to control.");
                }
                Link::Offline(_) => {
                    ui.label("No active connection. Changes here stay in preview.");
                }
            }
        });
        if let Link::Offline(reason) = &self.link {
            ui.label(RichText::new(reason).small().color(muted(ui)));
        }
        let mut selected = None;
        if let Link::Choose(devices) = &self.link {
            ui.horizontal_wrapped(|ui| {
                for d in devices {
                    if ui.button(format!("{} · {}", d.name, d.address)).clicked() {
                        selected = Some(d.clone());
                    }
                }
            });
        }
        if selected.is_some() {
            self.connect(selected)
        }
    }
    fn color_card(&mut self, ui: &mut Ui) {
        card(ui, "01", "Color studio", |ui| {
            ui.add_enabled_ui(!self.studio.color_loop, |ui| {
                ui.horizontal(|ui| {
                    let size = (ui.available_width() * 0.43).clamp(74., 185.);
                    if let Some(c) = widgets::wheel(ui, self.studio.rgb, size) {
                        self.set_color(c);
                    }
                    ui.vertical(|ui| {
                        caption(ui, "HEX COLOR");
                        let edit = ui.add(
                            egui::TextEdit::singleline(&mut self.color_input)
                                .id(egui::Id::new("color_hex"))
                                .desired_width(80.)
                                .char_limit(8)
                                .font(egui::TextStyle::Monospace),
                        );
                        let enter =
                            edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if ui.small_button("Apply hex").clicked() || enter {
                            if let Some(c) = widgets::parse_hex(&self.color_input) {
                                self.set_color(c)
                            } else {
                                self.say("Use six hexadecimal digits, e.g. #FF5A1F.")
                            }
                        }
                        ui.add_space(5.);
                        caption(ui, "PALETTE");
                        egui::Grid::new("presets").spacing([3., 3.]).show(ui, |ui| {
                            for (i, (name, c)) in SWATCHES.into_iter().enumerate() {
                                let (r, resp) = ui.allocate_exact_size(
                                    egui::vec2(20., 20.),
                                    egui::Sense::click(),
                                );
                                resp.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::WidgetType::Button,
                                        ui.is_enabled(),
                                        name,
                                    )
                                });
                                ui.painter().circle_filled(r.center(), 7., widgets::rgb(c));
                                if c == self.studio.rgb || resp.has_focus() {
                                    ui.painter().circle_stroke(
                                        r.center(),
                                        9.,
                                        egui::Stroke::new(1.2_f32, ui.visuals().text_color()),
                                    );
                                }
                                if resp.on_hover_text(name).clicked() {
                                    self.set_color(c)
                                }
                                if i % 4 == 3 {
                                    ui.end_row()
                                }
                            }
                        });
                    });
                });
            });
            if self.studio.theme != 0xc1 {
                if ui
                    .checkbox(&mut self.studio.color_loop, "Color loop")
                    .on_hover_text("Let the selected light show cycle through the spectrum")
                    .changed()
                {
                    self.set_color(self.studio.rgb);
                }
            } else {
                ui.label(
                    RichText::new("Canvas uses a solid color or a captured palette.")
                        .small()
                        .weak(),
                );
            }
        });
    }
    fn zones_card(&mut self, ui: &mut Ui) {
        card(ui, "02", "Zones & brightness", |ui| {
            ui.horizontal_wrapped(|ui| {
                let body = ui.checkbox(&mut self.studio.body, "Main body").changed();
                let bass = ui.checkbox(&mut self.studio.bottom, "Bass ring").changed();
                if body || bass {
                    self.queue_zones();
                }
            });
            let max = u16::from(BRIGHTNESS_MAX - BRIGHTNESS_MIN);
            let mut percent =
                ((u16::from(self.studio.brightness - BRIGHTNESS_MIN) * 100 + max / 2) / max) as u8;
            ui.label("Brightness");
            ui.spacing_mut().slider_width = (ui.available_width() - 66.).clamp(90., 330.);
            if ui
                .add(egui::Slider::new(&mut percent, 0..=100).suffix("%"))
                .changed()
            {
                self.studio.brightness =
                    BRIGHTNESS_MIN + ((u16::from(percent) * max + 50) / 100) as u8;
                self.queue_zones();
            }
        });
    }
    fn shows_card(&mut self, ui: &mut Ui) {
        card(ui, "03", "Light shows", |ui| {
            let n = if ui.available_width() >= 310. { 3 } else { 2 };
            let w = (ui.available_width() - (n - 1) as f32 * 6.) / n as f32;
            egui::Grid::new("show_tiles")
                .spacing([6., 5.])
                .show(ui, |ui| {
                    for (i, t) in THEMES.iter().enumerate() {
                        if widgets::theme_tile(ui, i, t.name, self.studio.theme == t.id, w)
                            .on_hover_text(format!("Select {} · Ctrl+{}", t.name, i + 1))
                            .clicked()
                        {
                            self.select_theme(t.id, ui.ctx())
                        }
                        if (i + 1) % n == 0 {
                            ui.end_row();
                        }
                    }
                });
            ui.add_space(6.);
            if let Some(t) = THEMES.iter().find(|t| t.id == self.studio.theme) {
                caption(ui, &format!("{} PATTERNS", t.name.to_uppercase()));
                ui.horizontal_wrapped(|ui|{for &(name,id) in t.patterns {
                    let mut r=ui.selectable_label(self.studio.pattern==id,name);
                    if t.id==0xc1 && !has_canvas_palette(id){r=r.on_hover_text("The original capture has no palette for this pattern. Uses solid amber.");}
                    if r.clicked(){self.flush(true,ui.ctx());self.studio.pattern=id;self.send(Command::Subpattern{theme:t.id,pattern:id});}
                }});
                if t.id == 0xc1 && !has_canvas_palette(self.studio.pattern) {
                    ui.label(
                        RichText::new(
                            "No captured palette for this pattern; selecting it sends solid amber.",
                        )
                        .small()
                        .weak(),
                    );
                }
                if t.id == 5
                    && ui
                        .button("Restore full Weather playlist")
                        .on_hover_text("Restore Sky, Cloud, Rain, Snow and Storm on the speaker")
                        .clicked()
                {
                    if self.online() {
                        self.send(Command::RestoreWeather);
                        self.say("Weather playlist command queued.")
                    } else {
                        self.say("Connect a speaker to restore its Weather playlist.")
                    }
                }
                if t.id == 0xc1 && ui.button("Paint Canvas with this color").clicked() {
                    if self.online() {
                        self.flush(true, ui.ctx());
                        self.send(self.studio.color());
                        self.say("Canvas color command queued.")
                    } else {
                        self.say("Connect a speaker to paint its Canvas.")
                    }
                }
            } else {
                ui.label("Speaker reported an unknown show. Select a theme above.");
            }
        });
    }
    fn playback_card(&mut self, ui: &mut Ui) {
        card(ui, "04", "Playback & speaker", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Tempo");
                for (s, label) in [(1, "Slow"), (2, "Medium"), (3, "Fast")] {
                    if ui.selectable_label(self.studio.tempo == s, label).clicked() {
                        self.studio.tempo = s;
                        self.send(Command::Tempo(s));
                    }
                }
            });
            ui.separator();
            if ui
                .checkbox(&mut self.studio.ambient, "Ambient sound light")
                .on_hover_text("A dedicated, slow ambient light pattern")
                .changed()
            {
                if self.studio.ambient {
                    self.ambient_restore = self.studio.theme;
                    self.studio.tempo = 1;
                }
                self.send(Command::Ambient {
                    enabled: self.studio.ambient,
                    restore_theme: self.ambient_restore,
                });
            }
            if ui
                .checkbox(&mut self.studio.tone, "Feedback tone")
                .on_hover_text("Speaker button sound effects")
                .changed()
            {
                self.send(Command::FeedbackTone(self.studio.tone));
            }
        });
    }
    fn settings(&mut self, ctx: &egui::Context) {
        let mut open = self.settings_open;
        if !open {
            return;
        }
        egui::Window::new("Settings")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                caption(ui, "APPEARANCE");
                ui.horizontal(|ui| {
                    for mode in ["dark", "light"] {
                        let title = if mode == "dark" { "Dark" } else { "Light" };
                        if ui
                            .selectable_label(self.settings.theme_mode == mode, title)
                            .clicked()
                        {
                            self.settings.theme_mode = mode.into();
                            apply_appearance(ctx, mode);
                            if let Err(e) = self.settings.save() {
                                self.say(format!("Could not save appearance: {e}"));
                            }
                        }
                    }
                });
                ui.add_space(8.);
                caption(ui, "SPEAKER NAME");
                let resp = ui.add(egui::TextEdit::singleline(&mut self.name_input).char_limit(64));
                #[cfg(target_os = "linux")]
                ui.label(
                    RichText::new("Also updates the BlueZ alias on direct Linux connections.")
                        .small()
                        .weak(),
                );
                #[cfg(not(target_os = "linux"))]
                ui.label(
                    RichText::new("A local display name, not a firmware rename.")
                        .small()
                        .weak(),
                );
                let confirm = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let name = self.name_input.trim().to_owned();
                if !name.is_empty() && (ui.button("Save name").clicked() || confirm) {
                    self.settings.speaker_name = name.clone();
                    match self.settings.save() {
                        Ok(()) => {
                            #[cfg(target_os = "linux")]
                            if self.online() {
                                let _ =
                                    self.worker.tx.send((self.generation, Request::Alias(name)));
                            }
                            self.say("Speaker name saved.");
                        }
                        Err(err) => self.say(format!("Could not save name: {err}")),
                    }
                }
                ui.add_space(8.);
                caption(ui, "KEYBOARD");
                #[cfg(target_os = "macos")]
                let modifier = "Cmd";
                #[cfg(not(target_os = "macos"))]
                let modifier = "Ctrl";
                for (key, act) in [
                    ("1–6", "Select theme"),
                    ("L", "Toggle both light zones"),
                    ("↑ / ↓", "Adjust brightness"),
                    ("R", "Reconnect"),
                    ("Q", "Quit"),
                ] {
                    ui.horizontal(|ui| {
                        ui.monospace(format!("{modifier}+{key}"));
                        ui.label(act);
                    });
                }
            });
        self.settings_open = open;
    }
}
fn apply_appearance(ctx: &egui::Context, mode: &str) {
    use egui::Color32 as C;
    let dark = mode != "light";
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = if dark {
        C::from_rgb(19, 22, 29)
    } else {
        C::from_rgb(246, 246, 243)
    };
    v.faint_bg_color = if dark {
        C::from_rgb(30, 34, 43)
    } else {
        C::WHITE
    };
    v.extreme_bg_color = if dark {
        C::from_rgb(21, 24, 32)
    } else {
        C::from_rgb(239, 240, 236)
    };
    v.selection.bg_fill = if dark {
        C::from_rgb(72, 49, 44)
    } else {
        C::from_rgb(255, 221, 202)
    };
    v.selection.stroke = egui::Stroke::new(
        1.2_f32,
        if dark {
            C::from_rgb(255, 181, 137)
        } else {
            C::from_rgb(137, 53, 18)
        },
    );
    let body = if dark {
        C::from_rgb(220, 225, 234)
    } else {
        C::from_rgb(41, 49, 61)
    };
    v.widgets.noninteractive.fg_stroke.color = body;
    v.widgets.inactive.fg_stroke.color = body;
    v.widgets.inactive.weak_bg_fill = if dark {
        C::from_rgb(48, 54, 67)
    } else {
        C::from_rgb(228, 231, 236)
    };
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(15.));
        s.text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(15.));
        s.text_styles
            .insert(egui::TextStyle::Small, egui::FontId::proportional(12.));
        s.spacing.item_spacing = egui::vec2(9., 7.);
        s.spacing.button_padding = egui::vec2(9., 4.);
    });
}
impl OpenPulseApp {
    fn render(&mut self, ctx: &egui::Context) {
        self.read_events();
        self.shortcuts(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).inner_margin(18))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.header(ui);
                        ui.add_space(9.);
                        if ui.available_width() >= 720. {
                            ui.columns(2, |cols| {
                                self.color_card(&mut cols[0]);
                                self.zones_card(&mut cols[0]);
                                self.shows_card(&mut cols[1]);
                                self.playback_card(&mut cols[1]);
                            });
                        } else {
                            self.color_card(ui);
                            self.zones_card(ui);
                            self.shows_card(ui);
                            self.playback_card(ui);
                        }
                        ui.add_space(6.);
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            caption(ui, "QUICK KEYS");
                            #[cfg(target_os = "macos")]
                            let modkey = "Cmd";
                            #[cfg(not(target_os = "macos"))]
                            let modkey = "Ctrl";
                            for (k, v) in
                                [("1–6", "themes"), ("L", "lights"), ("↑ / ↓", "brightness")]
                            {
                                ui.monospace(format!("{modkey}+{k}"));
                                ui.label(RichText::new(v).small().color(muted(ui)));
                                ui.add_space(3.);
                            }
                        });
                        if let Some((t, msg)) = &self.note {
                            let life = Duration::from_secs(8).saturating_sub(t.elapsed());
                            if !life.is_zero() {
                                ui.label(RichText::new(msg).color(accent(ui)));
                                ctx.request_repaint_after(life);
                            }
                        }
                    });
            });
        self.settings(ctx);
        self.flush(false, ctx);
    }
}

impl eframe::App for OpenPulseApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render(ctx);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    #[test]
    fn preview_frames_draw_at_wide_and_narrow_sizes_without_writes() {
        let ctx = egui::Context::default();
        let mut app = OpenPulseApp::start(&ctx, true);
        let (tx, requests) = mpsc::channel();
        app.worker.tx = tx;
        for (i, width) in [1056., 620.].into_iter().enumerate() {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 765.),
                )),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                app.select_theme(THEMES[i].id, ctx);
                app.set_color([42, 61, 83]);
                app.queue_zones();
                app.render(ctx)
            });
            assert!(!output.shapes.is_empty());
            assert!(requests.try_recv().is_err());
        }
    }
    #[test]
    fn reconnect_drops_pending_writes_and_stale_state() {
        let ctx = egui::Context::default();
        let mut app = OpenPulseApp::start(&ctx, true);
        let (tx, requests) = mpsc::channel();
        let (events, rx) = mpsc::channel();
        app.worker = Worker { tx, rx };
        let d = Device {
            address: "00:11:22:33:44:55".into(),
            name: "JBL Pulse 5".into(),
        };
        app.link = Link::Ready(d.clone());
        app.set_color([1, 2, 3]);
        app.queue_zones();
        assert!(app.pending_color.is_some());
        let stale = app.generation;
        app.connect(None);
        events
            .send((stale, Event::State(Notification::Battery(72))))
            .unwrap();
        app.read_events();
        assert!(app.battery.is_none());
        assert!(matches!(requests.try_recv(), Ok((_, Request::Find))));
        app.flush(true, &ctx);
        assert!(requests.try_recv().is_err());
        let id = app.generation;
        events.send((id, Event::Online(d))).unwrap();
        events
            .send((id, Event::State(Notification::Battery(35))))
            .unwrap();
        app.read_events();
        assert_eq!(app.battery, Some(35));
        assert_eq!(app.studio.rgb, Studio::default().rgb);
        assert!(requests.try_recv().is_err());
    }
    #[test]
    fn theme_shortcut_survives_button_focus_but_not_text_editing() {
        let ctx = egui::Context::default();
        let mut app = OpenPulseApp::start(&ctx, true);
        let key_input = || {
            let modifiers = egui::Modifiers {
                ctrl: true,
                command: true,
                ..Default::default()
            };
            egui::RawInput {
                modifiers,
                events: vec![egui::Event::Key {
                    key: egui::Key::Num2,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..Default::default()
            }
        };
        let _ = ctx.run(key_input(), |ctx| {
            ctx.memory_mut(|m| m.request_focus(egui::Id::new("a_button")));
            app.shortcuts(ctx);
        });
        assert_eq!(app.studio.theme, 2);
        app.studio.set_theme(1);
        let _ = ctx.run(key_input(), |ctx| {
            ctx.memory_mut(|m| m.request_focus(egui::Id::new("color_hex")));
            app.shortcuts(ctx);
        });
        assert_eq!(app.studio.theme, 1);
    }
    #[test]
    fn canvas_uses_selected_slot_not_hardcoded_zero() {
        let mut s = Studio {
            color_loop: true,
            ..Studio::default()
        };
        s.set_theme(0xc1);
        s.pattern = 3;
        assert!(!s.color_loop);
        assert_eq!(
            s.color(),
            Command::CanvasSolid {
                pattern: 3,
                rgb: s.rgb
            }
        );
    }
}
