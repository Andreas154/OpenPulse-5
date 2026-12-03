"""Bluetooth L2CAP ATT transport and protocol controller for JBL Pulse 5."""

from __future__ import annotations

import json
import os
import re
import socket
import struct
import subprocess
import threading
from typing import Callable, Dict, List, Optional, Tuple

from gi.repository import GLib


ATT_PSM = 0x001F
HANDLE_NOTIFY = 0x0212
HANDLE_CCCD = 0x0214
HANDLE_WRITE = 0x0222

THEMES = [
    ("Nature", 0x01),
    ("Party", 0x02),
    ("Spiritual", 0x03),
    ("Cocktail", 0x04),
    ("Weather", 0x05),
    ("Canvas", 0xC1),
]

SUB_PATTERNS: Dict[int, List[Tuple[str, int]]] = {
    0x01: [
        ("Campfire", 0x01),
        ("Aurora", 0x02),
        ("Sea Wave", 0x03),
        ("Universe", 0x04),
    ],
    0x02: [
        ("Spin", 0x08),
        ("Rhythm", 0x06),
        ("Strobe", 0x05),
        ("Geometry", 0x07),
        ("Rainbow", 0x09),
    ],
    0x03: [
        ("Hover", 0x0B),
        ("Flow", 0x0A),
        ("Focus", 0x0C),
    ],
    0x04: [
        ("Mojito", 0x14),
        ("Fruit Gin", 0x13),
        ("Tequila Sunrise", 0x15),
        ("Cherry Margarita", 0x16),
    ],
    0x05: [
        ("Sky", 0x11),
        ("Cloud", 0x0D),
        ("Rain", 0x0E),
        ("Snow", 0x0F),
        ("Storm", 0x10),
    ],
    0xC1: [
        ("Nebula", 0x00),
        ("Lullaby", 0x01),
        ("Meadow", 0x02),
        ("Marshmallow", 0x03),
        ("Poetry", 0x04),
    ],
}

BRIGHTNESS_MIN = 0x14  # 20
BRIGHTNESS_MAX = 0x50  # 80


def _load_captured_canvas_frames() -> Dict[int, bytes]:
    """Load captured 454-byte Canvas preview frames from captures/btatt_packets.json."""
    frames: Dict[int, bytes] = {}
    base = os.path.dirname(os.path.abspath(__file__))
    path = os.path.join(base, "captures", "btatt_packets.json")
    if os.path.exists(path):
        try:
            with open(path) as f:
                pkts = json.load(f)
            for p in pkts:
                vh = p.get("value_hex", "")
                if vh.startswith("aa9201c2c100") and len(vh) >= 14:
                    pid = int(vh[12:14], 16)
                    frames[pid] = bytes.fromhex(vh)
        except Exception:
            pass
    return frames


def discover_pulse5_mac() -> Optional[str]:
    """Find a connected (or paired) JBL Pulse 5 MAC address via bluetoothctl."""
    for args in (["bluetoothctl", "devices", "Connected"], ["bluetoothctl", "devices"]):
        try:
            out = subprocess.check_output(args, text=True, timeout=3.0)
        except Exception:
            continue
        for line in out.splitlines():
            if "pulse 5" in line.lower() or "jbl pul" in line.lower():
                m = re.search(r"([0-9A-Fa-f]{2}(?::[0-9A-Fa-f]{2}){5})", line)
                if m:
                    return m.group(1).upper()
    return None


class Pulse5Controller:
    """Thread-safe L2CAP ATT client for JBL Pulse 5."""

    def __init__(
        self,
        on_status: Callable[[bool, str], None],
        on_battery: Callable[[int], None],
        on_state: Callable[[dict], None],
    ) -> None:
        self._on_status = on_status
        self._on_battery = on_battery
        self._on_state = on_state

        self._sock: Optional[socket.socket] = None
        self._send_lock = threading.Lock()
        self._stop_event = threading.Event()
        self._rx_thread: Optional[threading.Thread] = None
        self._connected = False
        self._mac: Optional[str] = None
        self._last_theme: int = 0x01
        self._canvas_frames = _load_captured_canvas_frames()

    @property
    def is_connected(self) -> bool:
        return self._connected

    @property
    def mac(self) -> Optional[str]:
        return self._mac

    def connect_async(self) -> None:
        """Disconnect any existing socket and connect in a background thread."""
        self.disconnect()
        self._stop_event.clear()
        threading.Thread(target=self._connect_worker, daemon=True).start()

    def disconnect(self) -> None:
        """Close the L2CAP socket and stop the RX loop."""
        self._stop_event.set()
        self._connected = False
        with self._send_lock:
            if self._sock is not None:
                try:
                    self._sock.close()
                except OSError:
                    pass
                self._sock = None

    def _connect_worker(self) -> None:
        GLib.idle_add(self._on_status, False, "Searching...")
        mac = discover_pulse5_mac()
        if not mac:
            GLib.idle_add(self._on_status, False, "Pulse 5 not found")
            return
        self._mac = mac
        GLib.idle_add(self._on_status, False, f"Connecting {mac}...")

        sock = socket.socket(socket.AF_BLUETOOTH, socket.SOCK_SEQPACKET, socket.BTPROTO_L2CAP)
        sock.settimeout(2.0)
        try:
            sock.connect((mac, ATT_PSM))
            sock.send(struct.pack("<BHH", 0x12, HANDLE_CCCD, 0x0001))
            sock.recv(512)
        except Exception:
            try:
                sock.close()
            except OSError:
                pass
            GLib.idle_add(self._on_status, False, "Disconnected")
            return

        with self._send_lock:
            self._sock = sock
            self._connected = True

        GLib.idle_add(self._on_status, True, "Connected")
        self.query_battery()

        self._rx_thread = threading.Thread(target=self._rx_loop, daemon=True)
        self._rx_thread.start()

    def _rx_loop(self) -> None:
        while not self._stop_event.is_set():
            sock = self._sock
            if sock is None:
                break
            try:
                data = sock.recv(1024)
                if not data:
                    break
                self._handle_packet(data)
            except socket.timeout:
                continue
            except OSError:
                break

        if not self._stop_event.is_set():
            self._connected = False
            GLib.idle_add(self._on_status, False, "Disconnected")

    def _handle_packet(self, data: bytes) -> None:
        if len(data) < 3 or data[0] != 0x1B:
            return
        handle = struct.unpack("<H", data[1:3])[0]
        if handle != HANDLE_NOTIFY:
            return
        payload = data[3:]
        if len(payload) < 3 or payload[0] != 0xAA:
            return

        cmd = payload[1]
        if cmd == 0x12 and len(payload) >= 6 and payload[3:5] == b"\x00\x44":
            GLib.idle_add(self._on_battery, payload[5])
        elif cmd == 0x8C and len(payload) >= 6:
            GLib.idle_add(
                self._on_state,
                {
                    "brightness": payload[3],
                    "body_on": bool(payload[4]),
                    "bottom_on": bool(payload[5]),
                },
            )
        elif cmd == 0x8F and len(payload) >= 4:
            GLib.idle_add(self._on_state, {"tempo": payload[3]})
        elif cmd == 0x88 and len(payload) >= 5:
            theme = payload[3]
            pid = payload[4]
            if theme == 0xC1 and len(payload) >= 6:
                pid = payload[5]
            GLib.idle_add(self._on_state, {"theme": theme, "subpattern": pid})
        elif cmd == 0x87 and len(payload) >= 4:
            theme = payload[3]
            state: dict = {"theme": theme}
            if theme in (0x01, 0x02, 0x03, 0x04, 0x05) and len(payload) >= 12:
                state["color_loop"] = bool(payload[-4])
                state["rgb"] = (payload[-3], payload[-2], payload[-1])
            GLib.idle_add(self._on_state, state)

    def _send_raw(self, payload: bytes) -> bool:
        pkt = struct.pack("<BH", 0x52, HANDLE_WRITE) + payload
        with self._send_lock:
            if not self._connected or self._sock is None:
                return False
            try:
                self._sock.send(pkt)
                return True
            except OSError:
                self._connected = False
                GLib.idle_add(self._on_status, False, "Disconnected")
                return False

    def query_battery(self) -> bool:
        return self._send_raw(bytes.fromhex("aa13020044"))

    def set_theme(self, theme_id: int) -> bool:
        self._last_theme = theme_id
        return self._send_raw(bytes([0xAA, 0x90, 0x01, theme_id]))

    def set_subpattern(self, theme_id: int, pattern_id: int) -> bool:
        """Select a specific sub-pattern using verified aa 91 02 <theme> <pattern> (or aa 92 for Canvas)."""
        if theme_id == 0xC1:
            if pattern_id in self._canvas_frames:
                return self._send_raw(self._canvas_frames[pattern_id])
            return self.send_canvas_solid(255, 85, 0, pattern_id)
        return self._send_raw(bytes([0xAA, 0x91, 0x02, theme_id, pattern_id]))

    def restore_weather_playlist(self) -> bool:
        """Restore all 5 Weather patterns (Sky, Cloud, Rain, Snow, Storm) on the speaker."""
        return self._send_raw(bytes.fromhex("aa850c0501050e110d0f1001f1fb04"))

    def send_canvas_solid(self, r: int, g: int, b: int, pattern_id: int = 0x00) -> bool:
        """Send a 454-byte Canvas preview frame filled with (r, g, b)."""
        header = bytes([0xAA, 0x92, 0x01, 0xC2, 0xC1, 0x00, pattern_id & 0xFF])
        pixels = bytes([r & 0xFF, g & 0xFF, b & 0xFF]) * 149
        return self._send_raw(header + pixels)

    def set_color(self, r: int, g: int, b: int, color_loop: bool = False, theme_id: int = 0x01) -> bool:
        """Set color & Color Loop while preserving the current theme's full sub-pattern playlist."""
        if theme_id == 0xC1:
            return self.send_canvas_solid(r, g, b, 0x00)
        pids = [pid for _, pid in SUB_PATTERNS.get(theme_id, SUB_PATTERNS[0x01])]
        loop_byte = 0x01 if color_loop else 0x00
        body = bytes([theme_id, 0x01, len(pids)]) + bytes(pids) + bytes([loop_byte, r & 0xFF, g & 0xFF, b & 0xFF])
        return self._send_raw(bytes([0xAA, 0x85, len(body)]) + body)

    def set_zones_brightness(self, brightness: int, body_on: bool, bottom_on: bool) -> bool:
        bri = max(BRIGHTNESS_MIN, min(BRIGHTNESS_MAX, int(brightness)))
        return self._send_raw(bytes([
            0xAA, 0x8A, 0x03,
            bri,
            0x01 if body_on else 0x00,
            0x01 if bottom_on else 0x00,
        ]))

    def set_tempo(self, speed: int) -> bool:
        speed = max(1, min(3, int(speed)))
        return self._send_raw(bytes([0xAA, 0x8D, 0x01, speed]))

    def set_ambient_light(self, enabled: bool) -> bool:
        if enabled:
            ok = self._send_raw(bytes.fromhex("aa850a0301030c0a0b0082f286"))
            if ok:
                self._send_raw(bytes.fromhex("aa8d0101"))
            return ok
        return self.set_theme(self._last_theme)

    def set_feedback_tone(self, enabled: bool) -> bool:
        return self._send_raw(bytes([0xAA, 0x67, 0x01, 0x01 if enabled else 0x00]))
