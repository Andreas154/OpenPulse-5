"""Crisp Lucide/Tabler-style 24x24 SVG theme icons rendered at 2x HiDPI."""

from __future__ import annotations

import gi

gi.require_version("Gdk", "4.0")
gi.require_version("GdkPixbuf", "2.0")
from gi.repository import Gdk, GdkPixbuf

_SVG_PATHS = {
    # Nature: Crescent moon
    0x01: '<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/>',
    # Party: Double beamed music eighth-notes
    0x02: (
        '<path d="M9 18V5l12-2v13"/>'
        '<circle cx="6" cy="18" r="3"/>'
        '<circle cx="18" cy="16" r="3"/>'
    ),
    # Spiritual: Clean symmetric heart
    0x03: (
        '<path d="M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3'
        'c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5'
        'c0 2.3 1.5 4.05 3 5.5l7 7Z"/>'
    ),
    # Cocktail: Minimalist martini glass with stem and base
    0x04: (
        '<path d="M8 22h8"/>'
        '<path d="M12 11v11"/>'
        '<path d="m19 3-7 8-7-8Z"/>'
    ),
    # Weather: Cloud with two clean angled raindrop lines
    0x05: (
        '<path d="M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242"/>'
        '<path d="M16 14v6"/>'
        '<path d="M8 14v6"/>'
        '<path d="M12 16v6"/>'
    ),
    # Canvas: Artist palette with thumb hole and paint dots
    0xC1: (
        '<circle cx="13.5" cy="6.5" r=".5"/>'
        '<circle cx="17.5" cy="10.5" r=".5"/>'
        '<circle cx="8.5" cy="7.5" r=".5"/>'
        '<circle cx="6.5" cy="12.5" r=".5"/>'
        '<path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 '
        '0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668'
        'h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2Z"/>'
    ),
}


def render_theme_icon(theme_id: int, active: bool) -> Gdk.Texture:
    """Render a 48x48 (2x HiDPI) SVG icon for 24x24 logical display."""
    color = "#FFFFFF" if active else "#B0B0B0"
    paths = _SVG_PATHS.get(theme_id, _SVG_PATHS[0x01])
    svg = (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 24 24" '
        f'fill="none" stroke="{color}" stroke-width="1.75" '
        f'stroke-linecap="round" stroke-linejoin="round">{paths}</svg>'
    )
    loader = GdkPixbuf.PixbufLoader.new_with_type("svg")
    loader.write(svg.encode("utf-8"))
    loader.close()
    return Gdk.Texture.new_for_pixbuf(loader.get_pixbuf())
