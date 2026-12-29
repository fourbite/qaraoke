"""Stands in for the desktop in try.sh: writes down who keeps the display on, as `on` and `over`."""

import sys

import dbus
import dbus.mainloop.glib
import dbus.service
from gi.repository import GLib

NAME = "org.freedesktop.ScreenSaver"


class ScreenSaver(dbus.service.Object):
    @dbus.service.method(NAME, in_signature="ss", out_signature="u")
    def Inhibit(self, app, reason):
        print("on", app, reason, flush=True)
        return 7

    @dbus.service.method(NAME, in_signature="u")
    def UnInhibit(self, number):
        print("over", int(number), flush=True)


dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
name = dbus.service.BusName(NAME, bus)
saver = ScreenSaver(bus, "/org/freedesktop/ScreenSaver")
print("ready", file=sys.stderr, flush=True)
GLib.MainLoop().run()
