#!/usr/bin/env python3
"""OpenPulse5 — Open-source Linux lighting controller for JBL Pulse 5 (GTK4 + Libadwaita)."""

from __future__ import annotations

import json
import os
import shutil
import subprocess
from typing import Dict, Tuple

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
from gi.repository import Adw, Gdk, Gio, GLib, Gtk

from pulse5_bt import BRIGHTNESS_MAX, BRIGHTNESS_MIN, SUB_PATTERNS, THEMES, Pulse5Controller
from theme_icons import render_theme_icon
from widgets import ColorWheelWidget

APP_DIR = os.path.dirname(os.path.abspath(__file__))
OLD_CONFIG_PATH = os.path.expanduser("~/.config/jbl-pulse5/config.json")
CONFIG_PATH = os.path.expanduser("~/.config/openpulse5/config.json")

PRESET_COLORS = [
    ("Red", (255, 0, 0)),
    ("JBL Orange", (255, 90, 31)),
    ("Amber", (255, 200, 0)),
    ("Green", (0, 230, 64)),
    ("Cyan", (0, 210, 255)),
    ("Blue", (45, 115, 255)),
    ("Magenta", (220, 45, 255)),
    ("White", (255, 255, 255)),
]

THEME_ICONS = {
    0x01: "weather-clear-night-symbolic",
    0x02: "audio-x-generic-symbolic",
    0x03: "emblem-favorite-symbolic",
    0x04: "emoji-food-symbolic",
    0x05: "weather-showers-symbolic",
    0xC1: "applications-graphics-symbolic",
}


def _load_config() -> dict:
    if not os.path.exists(CONFIG_PATH) and os.path.exists(OLD_CONFIG_PATH):
        try:
            os.makedirs(os.path.dirname(CONFIG_PATH), exist_ok=True)
            shutil.copy2(OLD_CONFIG_PATH, CONFIG_PATH)
        except Exception:
            pass
    try:
        with open(CONFIG_PATH) as f:
            return json.load(f)
    except Exception:
        return {"theme_mode": "dark", "speaker_name": "OpenPulse5"}


def _save_config(cfg: dict) -> None:
    os.makedirs(os.path.dirname(CONFIG_PATH), exist_ok=True)
    with open(CONFIG_PATH, "w") as f:
        json.dump(cfg, f, indent=2)


class Pulse5Window(Adw.ApplicationWindow):
    def __init__(self, app: Adw.Application) -> None:
        super().__init__(application=app, title="OpenPulse5")
        self.set_default_size(980, 640)
        self.set_size_request(860, 580)

        self._cfg = _load_config()
        self._rgb: Tuple[int, int, int] = (255, 90, 31)
        self._brightness: int = BRIGHTNESS_MAX
        self._body_on: bool = True
        self._bottom_on: bool = False
        self._color_loop: bool = False
        self._theme: int = 0x01
        self._subpattern_id: int = SUB_PATTERNS[0x01][0][1]
        self._tempo: int = 2
        self._syncing_ui: bool = False
        self._bri_throttle_id: int = 0
        self._pending_bri: int | None = None

        self._theme_buttons: Dict[int, Tuple[Gtk.Button, Gtk.Image]] = {}
        self._subpattern_checks: Dict[int, Gtk.Image] = {}
        self._tempo_buttons: Dict[int, Gtk.ToggleButton] = {}

        self._bt = Pulse5Controller(
            on_status=self._on_bt_status,
            on_battery=self._on_bt_battery,
            on_state=self._on_bt_state,
        )

        self._build_ui()
        self._apply_theme_mode(self._cfg.get("theme_mode", "dark"))
        self._bt.connect_async()

    def _build_ui(self) -> None:
        self._toast_overlay = Adw.ToastOverlay()
        toolbar_view = Adw.ToolbarView()
        self._toast_overlay.set_child(toolbar_view)
        self.set_content(self._toast_overlay)

        # Native Adw.HeaderBar
        header = Adw.HeaderBar()
        self._title_lbl = Gtk.Label(label="OpenPulse5")
        self._title_lbl.add_css_class("heading")
        header.set_title_widget(self._title_lbl)

        status_box = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=12)
        status_box.set_margin_start(6)

        bt_box = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=5)
        self._bt_icon = Gtk.Image.new_from_icon_name("bluetooth-disabled-symbolic")
        self._bt_icon.add_css_class("dim-label")
        self._status_lbl = Gtk.Label(label="Connecting...")
        self._status_lbl.add_css_class("caption")
        self._status_lbl.add_css_class("dim-label")
        bt_box.append(self._bt_icon)
        bt_box.append(self._status_lbl)

        bat_box = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=4)
        self._bat_icon = Gtk.Image.new_from_icon_name("battery-good-symbolic")
        self._bat_icon.add_css_class("dim-label")
        self._battery_lbl = Gtk.Label(label="--%")
        self._battery_lbl.add_css_class("caption")
        self._battery_lbl.add_css_class("jbl-mono")
        bat_box.append(self._bat_icon)
        bat_box.append(self._battery_lbl)

        status_box.append(bt_box)
        status_box.append(bat_box)
        header.pack_start(status_box)

        self._settings_btn = Gtk.MenuButton()
        self._settings_btn.set_icon_name("preferences-system-symbolic")
        self._settings_btn.add_css_class("flat")
        self._settings_btn.add_css_class("image-button")
        self._settings_btn.set_tooltip_text("Settings")
        self._settings_btn.set_popover(self._build_settings_popover())
        header.pack_end(self._settings_btn)

        reconnect_btn = Gtk.Button(icon_name="view-refresh-symbolic")
        reconnect_btn.add_css_class("flat")
        reconnect_btn.add_css_class("image-button")
        reconnect_btn.set_tooltip_text("Reconnect Bluetooth (Ctrl+R)")
        reconnect_btn.connect("clicked", lambda _b: self._bt.connect_async())
        header.pack_end(reconnect_btn)

        toolbar_view.add_top_bar(header)

        # Responsive 2-column layout that expands cleanly in fullscreen
        columns = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=24)
        columns.set_margin_top(20)
        columns.set_margin_bottom(24)
        columns.set_margin_start(24)
        columns.set_margin_end(24)
        columns.set_hexpand(True)
        columns.set_vexpand(True)
        toolbar_view.set_content(columns)

        # --- LEFT COLUMN: Color Studio + Light Zones & Brightness ---
        left_col = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=20)
        left_col.set_size_request(340, -1)
        left_col.set_hexpand(True)
        left_col.set_vexpand(True)
        columns.append(left_col)

        color_group = Adw.PreferencesGroup(title="Color Studio")
        color_group.set_vexpand(True)
        self._hex_lbl = Gtk.Label(label="#FF5A1F")
        self._hex_lbl.add_css_class("jbl-mono")
        color_group.set_header_suffix(self._hex_lbl)

        wheel_card = Gtk.ListBox()
        wheel_card.add_css_class("boxed-list")
        wheel_card.set_selection_mode(Gtk.SelectionMode.NONE)
        wheel_card.set_vexpand(True)
        wheel_row = Adw.PreferencesRow()
        wheel_row.set_activatable(False)
        wheel_row.set_vexpand(True)
        wheel_box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10)
        wheel_box.set_margin_top(10)
        wheel_box.set_margin_bottom(10)
        wheel_box.set_margin_start(14)
        wheel_box.set_margin_end(14)
        wheel_box.set_valign(Gtk.Align.CENTER)

        self._wheel = ColorWheelWidget(self._on_wheel_color)
        self._wheel.set_content_width(185)
        self._wheel.set_content_height(185)
        self._wheel.set_halign(Gtk.Align.CENTER)
        self._wheel.set_valign(Gtk.Align.CENTER)
        wheel_box.append(self._wheel)

        self._dots_row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
        self._dots_row.set_halign(Gtk.Align.CENTER)
        for i, (cname, (r, g, b)) in enumerate(PRESET_COLORS):
            dot = Gtk.Button()
            dot.set_tooltip_text(cname)
            cls_name = f"color-dot-{i}"
            dot.add_css_class("color-dot")
            dot.add_css_class(cls_name)
            css = Gtk.CssProvider()
            css.load_from_data(f".{cls_name} {{ background-color: rgb({r},{g},{b}); }}".encode())
            Gtk.StyleContext.add_provider_for_display(
                Gdk.Display.get_default(), css, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION
            )
            dot.connect("clicked", self._on_preset_color_clicked, r, g, b)
            self._dots_row.append(dot)
        wheel_box.append(self._dots_row)
        wheel_row.set_child(wheel_box)
        wheel_card.append(wheel_row)

        self._loop_row = Adw.SwitchRow(title="Color Loop", subtitle="Cycle through spectrum")
        self._loop_row.connect("notify::active", self._on_loop_toggled)
        wheel_card.append(self._loop_row)
        color_group.add(wheel_card)
        left_col.append(color_group)

        # Light Zones & Brightness (Native PreferencesGroup)
        zones_group = Adw.PreferencesGroup(title="Zones &amp; Brightness")
        self._bri_val_lbl = Gtk.Label(label="100%")
        self._bri_val_lbl.add_css_class("jbl-mono")
        zones_group.set_header_suffix(self._bri_val_lbl)

        self._body_row = Adw.SwitchRow(title="Main Body", subtitle="360° light tube")
        self._body_row.set_active(True)
        self._body_row.connect("notify::active", self._on_zone_toggled)
        zones_group.add(self._body_row)

        self._bottom_row = Adw.SwitchRow(title="Bass Ring", subtitle="Bottom passive radiator")
        self._bottom_row.connect("notify::active", self._on_zone_toggled)
        zones_group.add(self._bottom_row)

        bri_row = Adw.ActionRow(title="Brightness")
        self._bri_scale = Gtk.Scale.new_with_range(
            Gtk.Orientation.HORIZONTAL, BRIGHTNESS_MIN, BRIGHTNESS_MAX, 1
        )
        self._bri_scale.set_value(BRIGHTNESS_MAX)
        self._bri_scale.set_draw_value(False)
        self._bri_scale.set_size_request(160, -1)
        self._bri_scale.set_valign(Gtk.Align.CENTER)
        self._bri_scale.connect("value-changed", self._on_brightness_changed)
        bri_row.add_suffix(self._bri_scale)
        zones_group.add(bri_row)
        left_col.append(zones_group)

        # --- RIGHT COLUMN: Themes + Patterns + Tempo & Speaker ---
        right_col = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=20)
        right_col.set_hexpand(True)
        right_col.set_vexpand(True)
        columns.append(right_col)

        # Light Show Theme Strip
        theme_group = Adw.PreferencesGroup(title="Light Show")
        theme_strip = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
        theme_strip.set_homogeneous(True)
        for label, tid in THEMES:
            btn = Gtk.Button()
            btn.add_css_class("card")
            btn.add_css_class("theme-tile")
            box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
            box.set_halign(Gtk.Align.CENTER)
            icon = Gtk.Image.new_from_paintable(render_theme_icon(tid, tid == self._theme))
            icon.set_pixel_size(24)
            lbl = Gtk.Label(label=label)
            box.append(icon)
            box.append(lbl)
            btn.set_child(box)
            btn.connect("clicked", self._on_theme_clicked, tid)
            theme_strip.append(btn)
            self._theme_buttons[tid] = (btn, icon)
        theme_group.add(theme_strip)
        right_col.append(theme_group)

        # Patterns Group (native boxed-list with smooth revealer)
        self._pat_group = Adw.PreferencesGroup(title="Patterns")
        self._pat_group.set_vexpand(True)

        self._sub_revealer = Gtk.Revealer()
        self._sub_revealer.set_transition_type(Gtk.RevealerTransitionType.CROSSFADE)
        self._sub_revealer.set_transition_duration(220)
        self._sub_revealer.set_reveal_child(True)

        self._sub_list = Gtk.ListBox()
        self._sub_list.add_css_class("boxed-list")
        self._sub_list.set_selection_mode(Gtk.SelectionMode.NONE)
        self._sub_revealer.set_child(self._sub_list)
        self._pat_group.add(self._sub_revealer)
        right_col.append(self._pat_group)

        # Tempo & Speaker Preferences
        ctrl_group = Adw.PreferencesGroup(title="Playback &amp; Speaker")

        tempo_row = Adw.ActionRow(title="Tempo", subtitle="Light animation speed")
        tempo_box = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL)
        tempo_box.add_css_class("linked")
        tempo_box.set_valign(Gtk.Align.CENTER)
        first_btn = None
        for speed, tlabel in ((1, "Slow"), (2, "Medium"), (3, "Fast")):
            tbtn = Gtk.ToggleButton(label=tlabel)
            if first_btn is None:
                first_btn = tbtn
            else:
                tbtn.set_group(first_btn)
            if speed == self._tempo:
                tbtn.set_active(True)
            tbtn.connect("toggled", self._on_tempo_toggled, speed)
            tempo_box.append(tbtn)
            self._tempo_buttons[speed] = tbtn
        tempo_row.add_suffix(tempo_box)
        ctrl_group.add(tempo_row)

        self._ambient_row = Adw.SwitchRow(title="Ambient Sound Light", subtitle="Dedicated ambient pattern")
        self._ambient_row.connect("notify::active", self._on_ambient_toggled)
        ctrl_group.add(self._ambient_row)

        self._feedback_row = Adw.SwitchRow(title="Feedback Tone", subtitle="Speaker button sound effects")
        self._feedback_row.connect("notify::active", self._on_feedback_toggled)
        ctrl_group.add(self._feedback_row)
        right_col.append(ctrl_group)

        self._rebuild_subpatterns()
        self._refresh_active_buttons()
        self._refresh_readouts()

    def _build_settings_popover(self) -> Gtk.Popover:
        pop = Gtk.Popover()
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=14)
        box.set_margin_top(12)
        box.set_margin_bottom(12)
        box.set_margin_start(12)
        box.set_margin_end(12)
        box.set_size_request(260, -1)

        app_lbl = Gtk.Label(label="Appearance", xalign=0)
        app_lbl.add_css_class("heading")
        box.append(app_lbl)

        theme_box = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL)
        theme_box.add_css_class("linked")
        theme_box.set_homogeneous(True)
        self._dark_btn = Gtk.ToggleButton(label="Dark")
        self._light_btn = Gtk.ToggleButton(label="Light", group=self._dark_btn)
        if self._cfg.get("theme_mode", "dark") == "light":
            self._light_btn.set_active(True)
        else:
            self._dark_btn.set_active(True)
        self._dark_btn.connect("toggled", lambda b: b.get_active() and self._set_theme_mode("dark"))
        self._light_btn.connect("toggled", lambda b: b.get_active() and self._set_theme_mode("light"))
        theme_box.append(self._dark_btn)
        theme_box.append(self._light_btn)
        box.append(theme_box)

        ren_lbl = Gtk.Label(label="Speaker Name", xalign=0)
        ren_lbl.add_css_class("heading")
        box.append(ren_lbl)

        ren_row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
        self._name_entry = Gtk.Entry()
        self._name_entry.set_text(self._cfg.get("speaker_name", "Pulse 5"))
        self._name_entry.set_hexpand(True)
        self._name_entry.connect("activate", lambda _e: self._on_rename_speaker())
        save_btn = Gtk.Button(label="Save")
        save_btn.add_css_class("suggested-action")
        save_btn.connect("clicked", lambda _b: self._on_rename_speaker())
        ren_row.append(self._name_entry)
        ren_row.append(save_btn)
        box.append(ren_row)

        pop.set_child(box)
        return pop

    def _show_toast(self, msg: str) -> None:
        self._toast_overlay.add_toast(Adw.Toast.new(msg))

    def _set_theme_mode(self, mode: str) -> None:
        self._cfg["theme_mode"] = mode
        _save_config(self._cfg)
        self._apply_theme_mode(mode)

    def _apply_theme_mode(self, mode: str) -> None:
        mgr = Adw.StyleManager.get_default()
        mgr.set_color_scheme(
            Adw.ColorScheme.FORCE_LIGHT if mode == "light" else Adw.ColorScheme.FORCE_DARK
        )

    def _on_rename_speaker(self) -> None:
        new_name = self._name_entry.get_text().strip()
        if not new_name:
            return
        self._cfg["speaker_name"] = new_name
        _save_config(self._cfg)
        self._title_lbl.set_text(new_name)
        self.set_title(f"JBL {new_name}")
        mac = self._bt.mac
        if mac:
            dev_path = f"/org/bluez/hci0/dev_{mac.replace(':', '_')}"
            try:
                subprocess.Popen([
                    "gdbus", "call", "--system",
                    "--dest", "org.bluez",
                    "--object-path", dev_path,
                    "--method", "org.freedesktop.DBus.Properties.Set",
                    "org.bluez.Device1", "Alias", f"<{repr(new_name)}>",
                ])
            except Exception:
                pass
        self._settings_btn.popdown()
        self._show_toast(f"Renamed to {new_name}")

    def _rebuild_subpatterns(self) -> None:
        while (child := self._sub_list.get_first_child()) is not None:
            self._sub_list.remove(child)
        self._subpattern_checks.clear()

        patterns = SUB_PATTERNS.get(self._theme, [])
        if patterns and self._subpattern_id not in [pid for _, pid in patterns]:
            self._subpattern_id = patterns[0][1]

        for pname, pid in patterns:
            row = Adw.ActionRow(title=pname)
            row.set_activatable(True)
            chk = Gtk.Image.new_from_icon_name("object-select-symbolic")
            chk.add_css_class("accent")
            chk.set_visible(pid == self._subpattern_id)
            row.add_suffix(chk)
            row.connect("activated", self._on_subpattern_activated, pid)
            self._sub_list.append(row)
            self._subpattern_checks[pid] = chk

    def _refresh_active_buttons(self) -> None:
        for tid, (btn, icon) in self._theme_buttons.items():
            active = tid == self._theme
            btn.add_css_class("active") if active else btn.remove_css_class("active")
            icon.set_from_paintable(render_theme_icon(tid, active))
        for pid, chk in self._subpattern_checks.items():
            chk.set_visible(pid == self._subpattern_id)
        for spd, btn in self._tempo_buttons.items():
            if spd == self._tempo and not btn.get_active():
                btn.set_active(True)

    def _refresh_readouts(self) -> None:
        pct = int(round((self._brightness - BRIGHTNESS_MIN) / (BRIGHTNESS_MAX - BRIGHTNESS_MIN) * 100))
        self._bri_val_lbl.set_text(f"{pct}%")
        r, g, b = self._rgb
        self._hex_lbl.set_visible(not self._color_loop)
        self._hex_lbl.set_text(f"#{r:02X}{g:02X}{b:02X}")
        active = not self._color_loop
        opacity = 1.0 if active else 0.35
        self._wheel.set_sensitive(active)
        self._wheel.set_opacity(opacity)
        self._dots_row.set_sensitive(active)
        self._dots_row.set_opacity(opacity)

    # --- Bluetooth callbacks ---
    def _on_bt_status(self, connected: bool, text: str) -> None:
        self._status_lbl.set_text(text)
        if connected:
            self._bt_icon.set_from_icon_name("bluetooth-active-symbolic")
            self._bt_icon.remove_css_class("dim-label")
            self._bt_icon.add_css_class("success")
            self._status_lbl.remove_css_class("dim-label")
            self._status_lbl.add_css_class("success")
        else:
            self._bt_icon.set_from_icon_name("bluetooth-disabled-symbolic")
            self._bt_icon.remove_css_class("success")
            self._bt_icon.add_css_class("dim-label")
            self._status_lbl.remove_css_class("success")
            self._status_lbl.add_css_class("dim-label")

    def _on_bt_battery(self, pct: int) -> None:
        self._battery_lbl.set_text(f"{pct}%")

    def _on_bt_state(self, state: dict) -> None:
        self._syncing_ui = True
        try:
            if "theme" in state and state["theme"] != self._theme:
                self._theme = state["theme"]
                self._rebuild_subpatterns()
            if "subpattern" in state:
                self._subpattern_id = state["subpattern"]
            if "rgb" in state:
                self._rgb = state["rgb"]
                self._wheel.set_rgb(*self._rgb)
            if "color_loop" in state:
                self._color_loop = state["color_loop"]
                self._loop_row.set_active(self._color_loop)
            if "brightness" in state:
                self._brightness = state["brightness"]
                self._bri_scale.set_value(self._brightness)
            if "body_on" in state:
                self._body_on = state["body_on"]
                self._body_row.set_active(self._body_on)
            if "bottom_on" in state:
                self._bottom_on = state["bottom_on"]
                self._bottom_row.set_active(self._bottom_on)
            if "tempo" in state:
                self._tempo = state["tempo"]
            self._refresh_active_buttons()
            self._refresh_readouts()
        finally:
            self._syncing_ui = False

    # --- UI Handlers ---
    def select_theme(self, theme_id: int) -> None:
        self._theme = theme_id
        self._sub_revealer.set_reveal_child(False)
        self._rebuild_subpatterns()
        self._refresh_active_buttons()
        GLib.timeout_add(40, lambda: (self._sub_revealer.set_reveal_child(True), False)[1])
        self._bt.set_theme(theme_id)

    def _on_theme_clicked(self, _btn: Gtk.Button, theme_id: int) -> None:
        self.select_theme(theme_id)

    def _on_subpattern_activated(self, _row: Adw.ActionRow, pattern_id: int) -> None:
        self._subpattern_id = pattern_id
        self._refresh_active_buttons()
        self._bt.set_subpattern(self._theme, pattern_id)

    def _on_canvas_paint_clicked(self, _btn: Gtk.Button) -> None:
        r, g, b = self._rgb
        self._bt.send_canvas_solid(r, g, b, self._subpattern_id)
        self._show_toast("Sent color to Canvas")

    def _on_restore_weather_clicked(self, _btn: Gtk.Button) -> None:
        if self._bt.restore_weather_playlist():
            self._show_toast("Restored all 5 Weather patterns")
        else:
            self._show_toast("Connect to Pulse 5 first")

    def _on_wheel_color(self, r: int, g: int, b: int) -> None:
        self._rgb = (r, g, b)
        self._color_loop = False
        self._syncing_ui = True
        self._loop_row.set_active(False)
        self._syncing_ui = False
        self._refresh_readouts()
        self._bt.set_color(r, g, b, color_loop=False, theme_id=self._theme)

    def _on_preset_color_clicked(self, _btn: Gtk.Button, r: int, g: int, b: int) -> None:
        self._rgb = (r, g, b)
        self._color_loop = False
        self._syncing_ui = True
        self._loop_row.set_active(False)
        self._syncing_ui = False
        self._wheel.set_rgb(r, g, b)
        self._refresh_readouts()
        self._bt.set_color(r, g, b, color_loop=False, theme_id=self._theme)

    def _on_loop_toggled(self, row: Adw.SwitchRow, _pspec) -> None:
        if self._syncing_ui:
            return
        self._color_loop = row.get_active()
        self._refresh_readouts()
        r, g, b = self._rgb
        self._bt.set_color(r, g, b, color_loop=self._color_loop, theme_id=self._theme)

    def _on_zone_toggled(self, _row: Adw.SwitchRow, _pspec) -> None:
        if self._syncing_ui:
            return
        self._body_on = self._body_row.get_active()
        self._bottom_on = self._bottom_row.get_active()
        self._bt.set_zones_brightness(self._brightness, self._body_on, self._bottom_on)

    def _on_brightness_changed(self, scale: Gtk.Scale) -> None:
        val = int(round(scale.get_value()))
        self._brightness = val
        self._refresh_readouts()
        if self._syncing_ui:
            return
        self._pending_bri = val
        if self._bri_throttle_id == 0:
            self._bri_throttle_id = GLib.timeout_add(50, self._flush_brightness)

    def _flush_brightness(self) -> bool:
        self._bri_throttle_id = 0
        if self._pending_bri is not None:
            bri = self._pending_bri
            self._pending_bri = None
            self._bt.set_zones_brightness(bri, self._body_on, self._bottom_on)
        return False

    def _on_tempo_toggled(self, btn: Gtk.ToggleButton, speed: int) -> None:
        if self._syncing_ui or not btn.get_active():
            return
        self._tempo = speed
        self._bt.set_tempo(speed)

    def _on_ambient_toggled(self, row: Adw.SwitchRow, _pspec) -> None:
        if not self._syncing_ui:
            self._bt.set_ambient_light(row.get_active())

    def _on_feedback_toggled(self, row: Adw.SwitchRow, _pspec) -> None:
        if not self._syncing_ui:
            self._bt.set_feedback_tone(row.get_active())

    # --- Shortcut helpers ---
    def toggle_lights(self) -> None:
        any_on = self._body_on or self._bottom_on
        new_state = not any_on
        self._syncing_ui = True
        self._body_on = new_state
        self._bottom_on = new_state if new_state else False
        self._body_row.set_active(self._body_on)
        self._bottom_row.set_active(self._bottom_on)
        self._syncing_ui = False
        self._bt.set_zones_brightness(self._brightness, self._body_on, self._bottom_on)

    def step_brightness(self, delta: int) -> None:
        new_val = max(BRIGHTNESS_MIN, min(BRIGHTNESS_MAX, self._brightness + delta))
        self._bri_scale.set_value(new_val)


class Pulse5App(Adw.Application):
    def __init__(self) -> None:
        GLib.set_prgname("openpulse5")
        super().__init__(application_id="org.openpulse5.App", flags=Gio.ApplicationFlags.FLAGS_NONE)
        self._win: Pulse5Window | None = None

    def do_startup(self) -> None:
        Adw.Application.do_startup(self)

        css = Gtk.CssProvider()
        css.load_from_path(os.path.join(APP_DIR, "style.css"))
        Gtk.StyleContext.add_provider_for_display(
            Gdk.Display.get_default(), css, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION
        )

        for i, (_name, tid) in enumerate(THEMES, start=1):
            act = Gio.SimpleAction.new(f"theme_{i}", None)
            act.connect("activate", lambda _a, _p, t=tid: self._win and self._win.select_theme(t))
            self.add_action(act)
            self.set_accels_for_action(f"app.theme_{i}", [f"<Control>{i}"])

        for name, accel, cb in (
            ("toggle_lights", "<Control>l", lambda: self._win and self._win.toggle_lights()),
            ("bri_up", "<Control>Up", lambda: self._win and self._win.step_brightness(6)),
            ("bri_down", "<Control>Down", lambda: self._win and self._win.step_brightness(-6)),
            ("reconnect", "<Control>r", lambda: self._win and self._win._bt.connect_async()),
            ("quit", "<Control>q", self.quit),
        ):
            act = Gio.SimpleAction.new(name, None)
            act.connect("activate", lambda _a, _p, fn=cb: fn())
            self.add_action(act)
            self.set_accels_for_action(f"app.{name}", [accel])

    def do_activate(self) -> None:
        if self._win is None:
            self._win = Pulse5Window(self)
        self._win.present()


def main() -> int:
    app = Pulse5App()
    return app.run(None)


if __name__ == "__main__":
    raise SystemExit(main())
