"""Custom Cairo widgets for JBL Pulse 5 controller (anti-aliased ColorWheel)."""

from __future__ import annotations

import colorsys
import math
from typing import Callable, Tuple

import cairo
from gi.repository import GLib, Gtk


class ColorWheelWidget(Gtk.DrawingArea):
    """Razor-sharp anti-aliased HSV circular color picker with 50 ms drag throttling."""

    def __init__(self, on_color_selected: Callable[[int, int, int], None]) -> None:
        super().__init__()
        self._on_color_selected = on_color_selected
        self.set_content_width(184)
        self.set_content_height(184)
        self._rgb: Tuple[int, int, int] = (255, 90, 31)
        self._puck_xy: Tuple[float, float] = (0.5, 0.5)
        self._target_puck_xy: Tuple[float, float] = (0.5, 0.5)
        self._anim_id: int = 0
        self._surface: cairo.ImageSurface | None = None
        self._surface_size: int = 0
        self._throttle_id: int = 0
        self._pending_rgb: Tuple[int, int, int] | None = None

        self.set_draw_func(self._on_draw)

        drag = Gtk.GestureDrag()
        drag.connect("drag-begin", self._on_drag_begin)
        drag.connect("drag-update", self._on_drag_update)
        self.add_controller(drag)

        click = Gtk.GestureClick()
        click.connect("pressed", self._on_click)
        self.add_controller(click)

        self._drag_start = (0.0, 0.0)

    def set_rgb(self, r: int, g: int, b: int) -> None:
        self._rgb = (r, g, b)
        h, s, _v = colorsys.rgb_to_hsv(r / 255.0, g / 255.0, b / 255.0)
        angle = h * 2.0 * math.pi
        self._target_puck_xy = (0.5 + 0.43 * s * math.cos(angle), 0.5 + 0.43 * s * math.sin(angle))
        if self._anim_id == 0:
            self._anim_id = GLib.timeout_add(16, self._animate_puck)

    def _animate_puck(self) -> bool:
        cx, cy = self._puck_xy
        tx, ty = self._target_puck_xy
        dx, dy = tx - cx, ty - cy
        if math.hypot(dx, dy) < 0.002:
            self._puck_xy = (tx, ty)
            self._anim_id = 0
            self.queue_draw()
            return False
        self._puck_xy = (cx + dx * 0.28, cy + dy * 0.28)
        self.queue_draw()
        return True

    def _ensure_surface(self, size: int) -> None:
        if self._surface is not None and self._surface_size == size:
            return
        self._surface_size = size
        # Render opaque full-square HSV field; Cairo's anti-aliased cr.arc + cr.clip()
        # handles the circular edge cleanly with zero pixelation or alpha fringe.
        surf = cairo.ImageSurface(cairo.FORMAT_ARGB32, size, size)
        data = surf.get_data()
        cx = cy = size / 2.0
        radius = size / 2.0 - 8.0
        for y in range(size):
            dy = y - cy
            for x in range(size):
                dx = x - cx
                dist = math.hypot(dx, dy)
                sat = min(1.0, dist / radius)
                hue = (math.atan2(dy, dx) / (2.0 * math.pi)) % 1.0
                rf, gf, bf = colorsys.hsv_to_rgb(hue, sat, 1.0)
                idx = (y * size + x) * 4
                data[idx + 0] = int(bf * 255)
                data[idx + 1] = int(gf * 255)
                data[idx + 2] = int(rf * 255)
                data[idx + 3] = 255
        surf.mark_dirty()
        self._surface = surf

    def _on_draw(self, _area: Gtk.DrawingArea, cr: cairo.Context, width: int, height: int) -> None:
        size = min(width, height)
        if size < 24:
            return
        self._ensure_surface(size)
        ox = (width - size) / 2.0
        oy = (height - size) / 2.0
        cx = ox + size / 2.0
        cy = oy + size / 2.0
        radius = size / 2.0 - 8.0

        # Anti-aliased circular clip
        cr.save()
        cr.arc(cx, cy, radius, 0, 2 * math.pi)
        cr.clip()
        cr.set_source_surface(self._surface, ox, oy)
        cr.paint()
        cr.restore()

        # Subtle hardware bezel ring around wheel
        cr.arc(cx, cy, radius, 0, 2 * math.pi)
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.14)
        cr.set_line_width(1.5)
        cr.stroke()

        # Selector puck
        px = ox + self._puck_xy[0] * size
        py = oy + self._puck_xy[1] * size
        r, g, b = self._rgb
        cr.arc(px, py, 9.0, 0, 2 * math.pi)
        cr.set_source_rgb(r / 255.0, g / 255.0, b / 255.0)
        cr.fill_preserve()
        cr.set_source_rgb(0.98, 0.98, 0.99)
        cr.set_line_width(2.5)
        cr.stroke()

    def _pick_at(self, x: float, y: float) -> None:
        w = self.get_width()
        h = self.get_height()
        size = min(w, h)
        if size < 24:
            return
        ox = (w - size) / 2.0
        oy = (h - size) / 2.0
        cx = ox + size / 2.0
        cy = oy + size / 2.0
        radius = size / 2.0 - 8.0
        dx = x - cx
        dy = y - cy
        dist = math.hypot(dx, dy)
        if dist > radius:
            dx = dx * (radius / dist)
            dy = dy * (radius / dist)
            dist = radius
        sat = dist / radius
        hue = (math.atan2(dy, dx) / (2.0 * math.pi)) % 1.0
        rf, gf, bf = colorsys.hsv_to_rgb(hue, sat, 1.0)
        r, g, b = int(rf * 255), int(gf * 255), int(bf * 255)
        self._rgb = (r, g, b)
        pt = ((cx + dx - ox) / size, (cy + dy - oy) / size)
        self._puck_xy = pt
        self._target_puck_xy = pt
        self.queue_draw()
        self._schedule_emit((r, g, b))

    def _schedule_emit(self, rgb: Tuple[int, int, int]) -> None:
        self._pending_rgb = rgb
        if self._throttle_id == 0:
            self._throttle_id = GLib.timeout_add(50, self._flush_emit)

    def _flush_emit(self) -> bool:
        self._throttle_id = 0
        if self._pending_rgb is not None:
            r, g, b = self._pending_rgb
            self._pending_rgb = None
            self._on_color_selected(r, g, b)
        return False

    def _on_click(self, _gesture: Gtk.GestureClick, _n: int, x: float, y: float) -> None:
        self._pick_at(x, y)

    def _on_drag_begin(self, _gesture: Gtk.GestureDrag, x: float, y: float) -> None:
        self._drag_start = (x, y)
        self._pick_at(x, y)

    def _on_drag_update(self, _gesture: Gtk.GestureDrag, dx: float, dy: float) -> None:
        self._pick_at(self._drag_start[0] + dx, self._drag_start[1] + dy)
