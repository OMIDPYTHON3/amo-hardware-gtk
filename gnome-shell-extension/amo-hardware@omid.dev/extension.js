// amo-hardware GNOME Shell indicator.
//
// Connects to the running amo-hardware GTK application over a Unix socket in
// $XDG_RUNTIME_DIR and displays aggregate CPU/temperature information in the
// top panel. No hardware is collected here: the Rust engine stays the single
// source of truth.
//
// Protocol (see gui/amo-hardware-gui-core/src/ipc.rs):
//   server -> client: "HELLO 1", "T <ms> cpu=.. mem=.. gpu=.. temp=.."
//   client -> server: "CMD show|hide|toggle|mode normal|floating|compact|pin 0|1"

import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

const SOCKET_NAME = 'amo-hardware-gui.sock';
const RECONNECT_SECONDS = 3;

class AmoIndicator extends PanelMenu.Button {
    constructor(extension) {
        super(0.0, 'amo-hardware', false);
        this._extension = extension;
        this._connection = null;
        this._input = null;
        this._reconnectId = 0;
        this._alwaysOnTop = false;

        this._label = new St.Label({
            text: 'amo …',
            y_align: Clutter.ActorAlign.CENTER,
            style_class: 'amo-panel-label',
        });
        this.add_child(this._label);

        this._buildMenu();
        this._connect();
    }

    _buildMenu() {
        this.menu.addMenuItem(new PopupMenu.PopupMenuItem('Open monitor', { reactive: true }));
        this.menu.items[0].connect('activate', () => this._launchApp());

        this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

        const show = new PopupMenu.PopupMenuItem('Show dashboard');
        show.connect('activate', () => this._send('CMD show'));
        this.menu.addMenuItem(show);

        const hide = new PopupMenu.PopupMenuItem('Hide dashboard');
        hide.connect('activate', () => this._send('CMD hide'));
        this.menu.addMenuItem(hide);

        const compact = new PopupMenu.PopupMenuItem('Compact panel mode');
        compact.connect('activate', () => this._send('CMD mode compact'));
        this.menu.addMenuItem(compact);

        const normal = new PopupMenu.PopupMenuItem('Normal window mode');
        normal.connect('activate', () => this._send('CMD mode normal'));
        this.menu.addMenuItem(normal);

        this._pinItem = new PopupMenu.PopupSwitchMenuItem('Pin widget layout', false);
        this._pinItem.connect('toggled', (_item, state) => this._send(state ? 'CMD pin 1' : 'CMD pin 0'));
        this.menu.addMenuItem(this._pinItem);

        this._aboveItem = new PopupMenu.PopupSwitchMenuItem('Always on top', false);
        this._aboveItem.connect('toggled', (_item, state) => this._setAlwaysOnTop(state));
        this.menu.addMenuItem(this._aboveItem);

        this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

        const prefs = new PopupMenu.PopupMenuItem('Extension preferences');
        prefs.connect('activate', () => this._extension.openPreferences());
        this.menu.addMenuItem(prefs);

        const quit = new PopupMenu.PopupMenuItem('Quit monitor');
        quit.connect('activate', () => this._send('CMD quit'));
        this.menu.addMenuItem(quit);
    }

    _launchApp() {
        try {
            Gio.Subprocess.new(['amo-hardware-gui'], Gio.SubprocessFlags.NONE);
        } catch (e) {
            // Binary not in PATH: try the desktop entry installed by the package.
            const info = Gio.DesktopAppInfo.new('dev.omid.AmoHardware.desktop');
            if (info)
                info.launch([], null);
        }
    }

    _appWindow() {
        for (const actor of global.get_window_actors()) {
            const win = actor.meta_window;
            const title = (win.get_title() || '').toLowerCase();
            const wmClass = (win.get_wm_class() || '').toLowerCase();
            if (title.includes('amo-hardware') || wmClass.includes('amo-hardware'))
                return win;
        }
        return null;
    }

    _setAlwaysOnTop(state) {
        const win = this._appWindow();
        if (!win) {
            this._aboveItem.setToggleState(false);
            return;
        }
        if (state)
            win.make_above();
        else
            win.unmake_above();
        this._alwaysOnTop = state;
    }

    _socketPath() {
        const runtime = GLib.getenv('XDG_RUNTIME_DIR') || GLib.get_tmp_dir();
        return GLib.build_filenamev([runtime, SOCKET_NAME]);
    }

    _connect() {
        if (this._connection)
            return;
        const address = new Gio.UnixSocketAddress({ path: this._socketPath() });
        const client = new Gio.SocketClient();
        try {
            this._connection = client.connect(address, null);
            const stream = this._connection.get_input_stream();
            this._input = new Gio.DataInputStream({ base_stream: stream });
            this._readLine();
            this._label.set_text('amo');
        } catch (e) {
            this._connection = null;
            this._label.set_text('amo offline');
            this._scheduleReconnect();
        }
    }

    _readLine() {
        if (!this._input)
            return;
        this._input.read_line_async(GLib.PRIORITY_DEFAULT, null, (stream, res) => {
            try {
                const [line] = stream.read_line_finish(res);
                if (line) {
                    this._handleLine(new TextDecoder().decode(line));
                    this._readLine();
                }
            } catch (e) {
                this._disconnect();
                this._scheduleReconnect();
            }
        });
    }

    _handleLine(line) {
        if (!line.startsWith('T '))
            return;
        const parts = line.split(/\s+/);
        const values = {};
        for (const part of parts.slice(2)) {
            const index = part.indexOf('=');
            if (index > 0)
                values[part.slice(0, index)] = part.slice(index + 1);
        }
        const chunks = [];
        if (values.cpu !== undefined)
            chunks.push(`CPU ${Math.round(parseFloat(values.cpu))}%`);
        if (values.temp !== undefined)
            chunks.push(`${Math.round(parseFloat(values.temp))}°C`);
        if (values.mem !== undefined)
            chunks.push(`RAM ${Math.round(parseFloat(values.mem))}%`);
        this._label.set_text(chunks.length ? chunks.join(' · ') : 'amo');
    }

    _send(command) {
        if (!this._connection) {
            this._connect();
            return;
        }
        try {
            const data = new TextEncoder().encode(`${command}\n`);
            this._connection.get_output_stream().write_all(data, null);
        } catch (e) {
            this._disconnect();
            this._scheduleReconnect();
        }
    }

    _scheduleReconnect() {
        if (this._reconnectId)
            return;
        this._reconnectId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, RECONNECT_SECONDS, () => {
            this._reconnectId = 0;
            this._connect();
            return GLib.SOURCE_REMOVE;
        });
    }

    _disconnect() {
        if (this._input) {
            try { this._input.close(null); } catch (e) { /* already closed */ }
        }
        if (this._connection) {
            try { this._connection.close(null); } catch (e) { /* already closed */ }
        }
        this._input = null;
        this._connection = null;
    }

    destroy() {
        if (this._reconnectId) {
            GLib.source_remove(this._reconnectId);
            this._reconnectId = 0;
        }
        this._disconnect();
        super.destroy();
    }
}

export default class AmoHardwareExtension extends Extension {
    enable() {
        this._indicator = new AmoIndicator(this);
        Main.panel.addToStatusArea(this.uuid, this._indicator);
    }

    disable() {
        if (this._indicator) {
            this._indicator.destroy();
            this._indicator = null;
        }
    }
}
