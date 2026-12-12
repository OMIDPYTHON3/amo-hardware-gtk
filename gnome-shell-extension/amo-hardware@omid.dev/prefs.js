// Preferences for the amo-hardware Shell extension.
// The indicator itself is configured from its panel menu; this page provides
// GNOME integration and a launcher for the GTK monitor.

import { ExtensionPreferences } from 'resource:///org/gnome/Shell/Extensions/js/extensions/prefs.js';

import Adw from 'gi://Adw';
import Gio from 'gi://Gio';
import Gtk from 'gi://Gtk';

export default class AmoPreferences extends ExtensionPreferences {
    fillPreferencesWindow(window) {
        const page = new Adw.PreferencesPage({
            title: 'amo-hardware',
            icon_name: 'utilities-system-monitor-symbolic',
        });

        const group = new Adw.PreferencesGroup({ title: 'GNOME integration' });
        group.add(new Adw.ActionRow({
            title: 'Panel indicator',
            subtitle: 'Shows aggregate CPU, memory and temperature from the running monitor over a local Unix socket.',
        }));

        const launch = new Adw.ActionRow({
            title: 'Open the hardware monitor',
            subtitle: 'Starts amo-hardware-gui if it is installed in PATH.',
        });
        const button = new Gtk.Button({ label: 'Open', valign: Gtk.Align.CENTER });
        button.connect('clicked', () => {
            try {
                Gio.Subprocess.new(['amo-hardware-gui'], Gio.SubprocessFlags.NONE);
            } catch (e) {
                // Not installed in PATH; nothing else to do from here.
            }
        });
        launch.add_suffix(button);
        group.add(launch);

        group.add(new Adw.ActionRow({
            title: 'Always on top',
            subtitle: 'Wayland does not let applications set this themselves; use the “Always on top” item in the panel menu.',
        }));

        page.add(group);
        window.add(page);
    }
}
