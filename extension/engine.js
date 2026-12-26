import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const RETRY_MS = 2000;
const MAX_CRASHES = 5;
const CRASH_WINDOW_US = 120 * GLib.USEC_PER_SEC;

/** The awall process: start, desktop window, limited restarts. */
export class Engine {
    constructor(backgrounds) {
        this._backgrounds = backgrounds;
        this._frozen = false;
        this._crashes = [];
    }

    _binary() {
        const local = GLib.build_filenamev([GLib.get_home_dir(), '.local', 'bin', 'awall']);
        return GLib.file_test(local, GLib.FileTest.IS_EXECUTABLE) ? local : GLib.find_program_in_path('awall');
    }

    start() {
        if (this._process || this._retry)
            return;
        const binary = this._binary();
        if (!binary) {
            Main.notifyError('awall', 'The awall engine was not found. Run “awall install” again.');
            return;
        }
        let process;
        try {
            const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.STDIN_PIPE});
            this._client = Meta.WaylandClient.new_subprocess(global.context, launcher, [binary, 'desktop']);
            process = this._process = this._client.get_subprocess();
        } catch (e) {
            console.error(`awall: ${e.message}`);
            this._client = null;
            this._crashed();
            return;
        }
        global.display.connectObject('window-created', (_display, window) => {
            if (this._client?.owns_window(window))
                this._adopt(window);
        }, this);
        Main.layoutManager.connectObject('monitors-changed', () => this._place(), this);
        this._send();
        process.wait_async(null, () => {
            // stop() already cleaned up if this was intended.
            if (this._process !== process)
                return;
            this._release();
            this._crashed();
        });
    }

    stop() {
        if (this._retry)
            GLib.source_remove(this._retry);
        this._retry = 0;
        this._crashes = [];
        const process = this._process;
        this._release();
        process?.send_signal(15);
    }

    freeze(frozen) {
        if (this._frozen === frozen)
            return;
        this._frozen = frozen;
        this._send();
    }

    configure() {
        const binary = this._binary();
        if (binary)
            Gio.Subprocess.new([binary], Gio.SubprocessFlags.NONE);
    }

    _send() {
        try {
            this._process?.get_stdin_pipe().write_all(this._frozen ? 'hide\n' : 'show\n', null);
        } catch (e) {
            console.warn(`awall: ${e.message}`);
        }
    }

    _release() {
        global.display.disconnectObject(this);
        Main.layoutManager.disconnectObject(this);
        this._window?.disconnectObject(this);
        this._backgrounds.setSource(null);
        this._process = this._client = this._window = null;
    }

    _crashed() {
        const now = GLib.get_monotonic_time();
        this._crashes = [...this._crashes.filter(t => now - t < CRASH_WINDOW_US), now];
        if (this._crashes.length >= MAX_CRASHES) {
            Main.notifyError('awall', 'The animated wallpaper stopped several times in a row. Turn it off and on again to retry.');
            return;
        }
        this._retry = GLib.timeout_add(GLib.PRIORITY_DEFAULT, RETRY_MS, () => {
            this._retry = 0;
            this.start();
            return GLib.SOURCE_REMOVE;
        });
    }

    /** A desktop window stays below the others, out of the dock, Alt+Tab and the overview. */
    _adopt(window) {
        this._window = window;
        window.set_type(Meta.WindowType.DESKTOP);
        window.stick();
        window.connectObject(
            'raised', () => window.lower(),
            'shown', () => this._place(),
            'notify::title', () => this._backgrounds.refresh(),
            'unmanaging', () => {
                this._backgrounds.setSource(null);
                this._window = null;
            }, this);
        this._place();
    }

    _place() {
        const actor = this._window?.get_compositor_private();
        const monitors = Main.layoutManager.monitors;
        if (!actor || !monitors.length)
            return;
        // A single render, at the size of the largest monitor; the others show a copy.
        const m = monitors.reduce((a, b) => b.width * b.height > a.width * a.height ? b : a);
        this._window.move_resize_frame(false, m.x, m.y, m.width, m.height);
        this._window.lower();
        this._backgrounds.setSource(actor, m.index);
    }
}
