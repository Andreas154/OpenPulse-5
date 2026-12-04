//! The original GTK widget hierarchy and spacing. Event/state handling lives in classic.rs.
use super::{icons, wheel::ColorWheel, PRESET_COLORS};
use crate::protocol::{BRIGHTNESS_MAX, BRIGHTNESS_MIN, THEMES};
use gtk4::{
    self as gtk, gdk,
    prelude::*,
    Align,
    Orientation::{Horizontal, Vertical},
};
use libadwaita::{self as adw, prelude::*};

pub(super) struct View {
    pub window: adw::ApplicationWindow,
    pub toast: adw::ToastOverlay,
    pub title: gtk::Label,
    pub bt_icon: gtk::Image,
    pub status: gtk::Label,
    pub battery: gtk::Label,
    pub settings: gtk::MenuButton,
    pub reconnect: gtk::Button,
    pub dark: gtk::ToggleButton,
    pub light: gtk::ToggleButton,
    pub name: gtk::Entry,
    pub save: gtk::Button,
    pub hex: gtk::Label,
    pub wheel: ColorWheel,
    pub dots: gtk::Box,
    pub swatches: Vec<gtk::Button>,
    pub color_loop: adw::SwitchRow,
    pub body: adw::SwitchRow,
    pub bass: adw::SwitchRow,
    pub brightness: gtk::Scale,
    pub brightness_pct: gtk::Label,
    pub themes: Vec<(gtk::Button, gtk::Image)>,
    pub revealer: gtk::Revealer,
    pub patterns: gtk::ListBox,
    pub tempo: Vec<gtk::ToggleButton>,
    pub ambient: adw::SwitchRow,
    pub tone: adw::SwitchRow,
}
fn classes(w: &impl IsA<gtk::Widget>, classes: &[&str]) {
    for class in classes {
        w.add_css_class(class);
    }
}
fn label(text: &str, cls: &[&str]) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    classes(&label, cls);
    label
}
fn margins(w: &impl IsA<gtk::Widget>, top: i32, bottom: i32, sides: i32) {
    w.set_margin_top(top);
    w.set_margin_bottom(bottom);
    w.set_margin_start(sides);
    w.set_margin_end(sides);
}
fn grow(w: &impl IsA<gtk::Widget>) {
    w.set_hexpand(true);
    w.set_vexpand(true);
}
fn boxed_list() -> gtk::ListBox {
    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    list
}
pub(super) fn stylesheet() {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    let css = gtk::CssProvider::new();
    css.load_from_data(include_str!("style.css"));
    gtk::style_context_add_provider_for_display(
        &display,
        &css,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    for (i, &(_, [r, g, b])) in PRESET_COLORS.iter().enumerate() {
        let css = gtk::CssProvider::new();
        css.load_from_data(&format!(
            ".color-dot-{i} {{ background-color: rgb({r},{g},{b}); }}"
        ));
        gtk::style_context_add_provider_for_display(
            &display,
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
impl View {
    pub fn new(
        app: &adw::Application,
        name_value: &str,
        light_mode: bool,
        color: impl Fn([u8; 3]) + 'static,
    ) -> Self {
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("OpenPulse5")
            .default_width(980)
            .default_height(640)
            .build();
        window.set_size_request(860, 580);
        let toast = adw::ToastOverlay::new();
        let toolbar = adw::ToolbarView::new();
        toast.set_child(Some(&toolbar));
        window.set_content(Some(&toast));
        let header = adw::HeaderBar::new();
        let title = label("OpenPulse5", &["heading"]);
        header.set_title_widget(Some(&title));
        let status_box = gtk::Box::new(Horizontal, 12);
        status_box.set_margin_start(6);
        let bt_box = gtk::Box::new(Horizontal, 5);
        let bt_icon = gtk::Image::from_icon_name("bluetooth-disabled-symbolic");
        classes(&bt_icon, &["dim-label"]);
        let status = label("Connecting...", &["caption", "dim-label"]);
        bt_box.append(&bt_icon);
        bt_box.append(&status);
        let bat_box = gtk::Box::new(Horizontal, 4);
        let bat_icon = gtk::Image::from_icon_name("battery-good-symbolic");
        classes(&bat_icon, &["dim-label"]);
        let battery = label("--%", &["caption", "jbl-mono"]);
        bat_box.append(&bat_icon);
        bat_box.append(&battery);
        status_box.append(&bt_box);
        status_box.append(&bat_box);
        header.pack_start(&status_box);

        let settings = gtk::MenuButton::builder()
            .icon_name("preferences-system-symbolic")
            .tooltip_text("Settings")
            .build();
        classes(&settings, &["flat", "image-button"]);
        let popover = gtk::Popover::new();
        let options = gtk::Box::new(Vertical, 14);
        margins(&options, 12, 12, 12);
        options.set_size_request(260, -1);
        let appearance = label("Appearance", &["heading"]);
        appearance.set_xalign(0.);
        options.append(&appearance);
        let modes = gtk::Box::new(Horizontal, 0);
        modes.add_css_class("linked");
        modes.set_homogeneous(true);
        let dark = gtk::ToggleButton::with_label("Dark");
        let light = gtk::ToggleButton::with_label("Light");
        light.set_group(Some(&dark));
        if light_mode {
            light.set_active(true);
        } else {
            dark.set_active(true);
        }
        modes.append(&dark);
        modes.append(&light);
        options.append(&modes);
        let rename_title = label("Speaker Name", &["heading"]);
        rename_title.set_xalign(0.);
        options.append(&rename_title);
        let rename = gtk::Box::new(Horizontal, 8);
        let name = gtk::Entry::new();
        name.set_text(name_value);
        name.set_hexpand(true);
        let save = gtk::Button::with_label("Save");
        save.add_css_class("suggested-action");
        rename.append(&name);
        rename.append(&save);
        options.append(&rename);
        popover.set_child(Some(&options));
        settings.set_popover(Some(&popover));
        header.pack_end(&settings);
        let reconnect = gtk::Button::from_icon_name("view-refresh-symbolic");
        classes(&reconnect, &["flat", "image-button"]);
        reconnect.set_tooltip_text(Some("Reconnect Bluetooth (Ctrl+R)"));
        header.pack_end(&reconnect);
        toolbar.add_top_bar(&header);

        let columns = gtk::Box::new(Horizontal, 24);
        margins(&columns, 20, 24, 24);
        grow(&columns);
        toolbar.set_content(Some(&columns));
        let left = gtk::Box::new(Vertical, 20);
        left.set_size_request(340, -1);
        grow(&left);
        columns.append(&left);
        let colors = adw::PreferencesGroup::builder()
            .title("Color Studio")
            .vexpand(true)
            .build();
        let hex = label("#FF5A1F", &["jbl-mono"]);
        colors.set_header_suffix(Some(&hex));
        let wheel_card = boxed_list();
        wheel_card.set_vexpand(true);
        let wheel_row = adw::PreferencesRow::builder()
            .activatable(false)
            .vexpand(true)
            .build();
        let wheel_box = gtk::Box::new(Vertical, 10);
        margins(&wheel_box, 10, 10, 14);
        wheel_box.set_valign(Align::Center);
        let wheel = ColorWheel::new(move |r, g, b| color([r, g, b]));
        let area = wheel.widget();
        area.set_content_width(185);
        area.set_content_height(185);
        area.set_halign(Align::Center);
        area.set_valign(Align::Center);
        wheel_box.append(area);
        let dots = gtk::Box::new(Horizontal, 8);
        dots.set_halign(Align::Center);
        let swatches = PRESET_COLORS
            .iter()
            .enumerate()
            .map(|(i, &(name, _))| {
                let button = gtk::Button::new();
                button.set_tooltip_text(Some(name));
                classes(&button, &["color-dot", &format!("color-dot-{i}")]);
                dots.append(&button);
                button
            })
            .collect();
        wheel_box.append(&dots);
        wheel_row.set_child(Some(&wheel_box));
        wheel_card.append(&wheel_row);
        let color_loop = adw::SwitchRow::builder()
            .title("Color Loop")
            .subtitle("Cycle through spectrum")
            .build();
        wheel_card.append(&color_loop);
        colors.add(&wheel_card);
        left.append(&colors);

        let zones = adw::PreferencesGroup::builder()
            .title("Zones &amp; Brightness")
            .build();
        let brightness_pct = label("100%", &["jbl-mono"]);
        zones.set_header_suffix(Some(&brightness_pct));
        let body = adw::SwitchRow::builder()
            .title("Main Body")
            .subtitle("360° light tube")
            .active(true)
            .build();
        zones.add(&body);
        let bass = adw::SwitchRow::builder()
            .title("Bass Ring")
            .subtitle("Bottom passive radiator")
            .build();
        zones.add(&bass);
        let bri_row = adw::ActionRow::builder().title("Brightness").build();
        let brightness =
            gtk::Scale::with_range(Horizontal, BRIGHTNESS_MIN.into(), BRIGHTNESS_MAX.into(), 1.);
        brightness.set_value(BRIGHTNESS_MAX.into());
        brightness.set_draw_value(false);
        brightness.set_size_request(160, -1);
        brightness.set_valign(Align::Center);
        bri_row.add_suffix(&brightness);
        zones.add(&bri_row);
        left.append(&zones);

        let right = gtk::Box::new(Vertical, 20);
        grow(&right);
        columns.append(&right);
        let lights = adw::PreferencesGroup::builder().title("Light Show").build();
        let strip = gtk::Box::new(Horizontal, 8);
        strip.set_homogeneous(true);
        let themes = THEMES
            .iter()
            .map(|theme| {
                let button = gtk::Button::new();
                classes(&button, &["card", "theme-tile"]);
                let col = gtk::Box::new(Vertical, 6);
                col.set_halign(Align::Center);
                let icon =
                    gtk::Image::from_paintable(icons::texture(theme.id, theme.id == 1).as_ref());
                icon.set_pixel_size(24);
                col.append(&icon);
                col.append(&gtk::Label::new(Some(theme.name)));
                button.set_child(Some(&col));
                strip.append(&button);
                (button, icon)
            })
            .collect();
        lights.add(&strip);
        right.append(&lights);
        let patterns_group = adw::PreferencesGroup::builder()
            .title("Patterns")
            .vexpand(true)
            .build();
        let revealer = gtk::Revealer::builder()
            .transition_type(gtk::RevealerTransitionType::Crossfade)
            .transition_duration(220)
            .reveal_child(true)
            .build();
        let patterns = boxed_list();
        revealer.set_child(Some(&patterns));
        patterns_group.add(&revealer);
        right.append(&patterns_group);
        let playback = adw::PreferencesGroup::builder()
            .title("Playback &amp; Speaker")
            .build();
        let tempo_row = adw::ActionRow::builder()
            .title("Tempo")
            .subtitle("Light animation speed")
            .build();
        let tempo_box = gtk::Box::new(Horizontal, 0);
        tempo_box.add_css_class("linked");
        tempo_box.set_valign(Align::Center);
        let mut tempo = Vec::new();
        for (i, name) in ["Slow", "Medium", "Fast"].into_iter().enumerate() {
            let tab = gtk::ToggleButton::with_label(name);
            if let Some(first) = tempo.first() {
                tab.set_group(Some(first));
            }
            tab.set_active(i == 1);
            tempo_box.append(&tab);
            tempo.push(tab);
        }
        tempo_row.add_suffix(&tempo_box);
        playback.add(&tempo_row);
        let ambient = adw::SwitchRow::builder()
            .title("Ambient Sound Light")
            .subtitle("Dedicated ambient pattern")
            .build();
        playback.add(&ambient);
        let tone = adw::SwitchRow::builder()
            .title("Feedback Tone")
            .subtitle("Speaker button sound effects")
            .build();
        playback.add(&tone);
        right.append(&playback);
        Self {
            window,
            toast,
            title,
            bt_icon,
            status,
            battery,
            settings,
            reconnect,
            dark,
            light,
            name,
            save,
            hex,
            wheel,
            dots,
            swatches,
            color_loop,
            body,
            bass,
            brightness,
            brightness_pct,
            themes,
            revealer,
            patterns,
            tempo,
            ambient,
            tone,
        }
    }
}
