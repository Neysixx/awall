import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Mtk from 'gi://Mtk';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

/** Dit si des fenêtres cachent entièrement le bureau, sur tous les écrans. */
export class Coverage {
    constructor(onChange) {
        this._onChange = onChange;
        this._covered = false;
        const later = () => this._later();
        global.display.connectObject('restacked', later, 'grab-op-end', later, 'workareas-changed', later, this);
        global.window_manager.connectObject('map', later, 'destroy', later, 'minimize', later, 'unminimize', later,
            'size-changed', later, 'switch-workspace', later, this);
        Main.overview.connectObject('showing', later, 'hidden', later, this);
        this._later();
    }

    destroy() {
        if (this._idle)
            GLib.source_remove(this._idle);
        this._idle = 0;
        global.display.disconnectObject(this);
        global.window_manager.disconnectObject(this);
        Main.overview.disconnectObject(this);
    }

    /** Une action déclenche souvent plusieurs signaux : un seul calcul suffit. */
    _later() {
        this._idle ||= GLib.idle_add(GLib.PRIORITY_DEFAULT_IDLE, () => {
            this._idle = 0;
            const covered = !Main.overview.visible && this._isCovered();
            if (covered !== this._covered) {
                this._covered = covered;
                this._onChange(covered);
            }
            return GLib.SOURCE_REMOVE;
        });
    }

    _isCovered() {
        const workspace = global.workspace_manager.get_active_workspace();
        const frames = global.get_window_actors()
            .map(actor => actor.meta_window)
            .filter(w => w && w.window_type !== Meta.WindowType.DESKTOP && !w.minimized && w.located_on_workspace(workspace))
            .map(w => w.get_frame_rect());
        return Main.layoutManager.monitors.every(monitor => {
            const free = Mtk.Region.create_rectangle(workspace.get_work_area_for_monitor(monitor.index));
            frames.forEach(frame => free.subtract_rectangle(frame));
            return free.is_empty();
        });
    }
}
