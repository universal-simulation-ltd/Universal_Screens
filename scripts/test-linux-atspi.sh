#!/usr/bin/env bash
# Prove the Linux host's AT-SPI focus query against a live desktop bus, from a
# Mac or Windows box: a container with Xvfb, a session bus, the accessibility
# bus and a GTK window whose text field takes the focus a moment after it opens.
# Runs crates/focus-watch's ignored `atspi_follows_a_focused_text_field`.
#
# What it shows: GTK apps answer the query with default settings, in screen
# coordinates, and a click in the field asks for the phone's keyboard. What it
# can't: Qt or Chromium apps (they need the desktop's accessibility switch),
# Wayland, or a real phone.
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
image="screens-linux-atspi"

docker info >/dev/null 2>&1 || { echo "!! Docker is not running." >&2; exit 1; }

docker build -t "$image" -f - "$repo" >/dev/null <<'DOCKERFILE'
FROM rust:1-bookworm
RUN apt-get update -qq && apt-get install -y -qq \
      xvfb dbus dbus-x11 at-spi2-core libatk-adaptor python3-gi gir1.2-gtk-3.0 \
    && rm -rf /var/lib/apt/lists/*
DOCKERFILE

docker volume create screens-cargo-registry >/dev/null
docker volume create screens-target >/dev/null

exec docker run --rm \
    -v "$repo":/src -w /src \
    -v screens-cargo-registry:/usr/local/cargo/registry \
    -v screens-target:/target \
    -e CARGO_TARGET_DIR=/target \
    "$image" bash -c '
set -euo pipefail
cargo test -q -p extender-focus-watch --no-run 2>&1 | tail -1
Xvfb :99 -screen 0 1280x800x24 >/dev/null 2>&1 &
export DISPLAY=:99
sleep 1
dbus-run-session -- bash -c "
  /usr/libexec/at-spi-bus-launcher --launch-immediately >/dev/null 2>&1 &
  sleep 1
  python3 - <<PY &
import gi
gi.require_version(\"Gtk\", \"3.0\")
from gi.repository import Gtk, GLib
w = Gtk.Window(title=\"focus test\")
box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
button = Gtk.Button(label=\"A button\")
entry = Gtk.Entry()
entry.set_text(\"type here\")
box.pack_start(button, False, False, 0)
box.pack_start(entry, False, False, 0)
w.add(box)
w.set_default_size(400, 120)
w.connect(\"destroy\", Gtk.main_quit)
w.show_all()
button.grab_focus()
# No window manager in a container: give the window the X input focus itself,
# or GTK never counts it active and nothing in it is ever focused.
GLib.timeout_add(500, lambda: (w.get_window().focus(0), False)[1])
GLib.timeout_add(3000, lambda: (entry.grab_focus(), False)[1])
GLib.timeout_add(30000, Gtk.main_quit)
Gtk.main()
PY
  sleep 1
  SCREENS_FOCUS_DEBUG=1 cargo test -q -p extender-focus-watch -- --ignored --nocapture atspi_follows_a_focused_text_field
"
'
