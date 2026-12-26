import Clutter from 'gi://Clutter';
import Cogl from 'gi://Cogl';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';

import {InjectionManager} from 'resource:///org/gnome/shell/extensions/extension.js';
import {BackgroundManager} from 'resource:///org/gnome/shell/ui/background.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

/** Time for the compositor to show the frame that the engine has just announced. */
const SETTLE_MS = 200;

/** Blur my Shell gives this name to what it blurs once and keeps. A live copy would make it blur every frame. */
const BLUR_SOURCE = /^bms-.*-source$/;

/** Rounds the corners as GNOME does for its own background in the overview. */
const Round = GObject.registerClass(
class AwallRound extends Shell.GLSLEffect {
    _init(params) {
        super._init(params);
        this._size = this.get_uniform_location('size');
        this._area = this.get_uniform_location('area');
        this._radius = this.get_uniform_location('radius');
    }

    vfunc_build_pipeline() {
        this.add_glsl_snippet(Cogl.SnippetHook.FRAGMENT, 'uniform vec2 size; uniform vec4 area; uniform float radius;', `
            vec2 q = abs(cogl_tex_coord_in[0].xy * size - area.xy) - area.zw + radius;
            cogl_color_out *= clamp(radius + 0.5 - length(max(q, 0.0)), 0.0, 1.0);`, false);
    }

    /** @param {number[]} area center then half size of the visible part */
    update(width, height, area, radius) {
        this.set_uniform_float(this._area, 4, area);
        this.set_uniform_float(this._size, 2, [width, height]);
        this.set_uniform_float(this._radius, 1, [radius]);
        this.queue_repaint();
    }
});

/** Live or still copy of the engine window, enlarged to cover all the space without distortion. */
const Cover = GObject.registerClass(
class AwallCover extends Clutter.Actor {
    _init(source, background, copy) {
        super._init({clip_to_allocation: true, x_expand: true, y_expand: true});
        this._source = source;
        this.add_child(copy);
        this._monitor = background.monitor;
        const content = this._content = background.content;
        this._round = new Round({enabled: false});
        this.add_effect(this._round);
        content.connectObject('notify::rounded-clip-radius', () => this._updateRound(), this);
        this.connect('notify::allocation', () => this._updateRound());
    }

    /** The effect goes through an intermediate image: it stays off when corners are square. */
    _updateRound() {
        const radius = this._content.rounded_clip_radius;
        this._round.enabled = radius > 0;
        const monitor = Main.layoutManager.monitors[this._monitor];
        if (!radius || !monitor)
            return;
        // The overview only shows the work area, without the top bar or the dock.
        const work = Main.layoutManager.getWorkAreaForMonitor(this._monitor);
        const [kx, ky] = [this.width / monitor.width, this.height / monitor.height];
        const [hw, hh] = [work.width * kx / 2, work.height * ky / 2];
        this._round.update(this.width, this.height,
            [(work.x - monitor.x) * kx + hw, (work.y - monitor.y) * ky + hh, hw, hh], radius);
    }

    vfunc_get_preferred_width() {
        return [0, 0];
    }

    vfunc_get_preferred_height() {
        return [0, 0];
    }

    vfunc_allocate(box) {
        this.set_allocation(box);
        const [w, h] = [box.get_width(), box.get_height()];
        const [sw, sh] = this._source.get_size();
        const k = sw && sh ? Math.max(w / sw, h / sh) : 0;
        const inner = new Clutter.ActorBox();
        inner.set_origin((w - sw * k) / 2, (h - sh * k) / 2);
        inner.set_size(sw * k, sh * k);
        this.get_first_child().allocate(inner);
    }
});

/**
 * GNOME recreates its backgrounds on demand: overview, workspace switch, other
 * monitors. Each one gets a copy, except where the real window is already
 * visible.
 */
export class Backgrounds {
    constructor() {
        this._covers = new Map();
        this._source = null;
        this._still = null;
        this._timer = 0;
        this._injections = new InjectionManager();
        const track = (actor, container) => this._track(actor, container);
        this._injections.overrideMethod(BackgroundManager.prototype, '_createBackgroundActor', original => function (...args) {
            const actor = original.apply(this, args);
            track(actor, this._container);
            return actor;
        });
        Main.layoutManager._updateBackgrounds();
        this._trackBlurs(global.stage);
    }

    setSource(source, monitor = -1) {
        if (this._source === source && this._monitor === monitor)
            return;
        if (this._source !== source)
            this._forget();
        this._source = source;
        this._monitor = monitor;
        for (const actor of this._covers.keys())
            this._cover(actor);
    }

    /** The engine shows another wallpaper, or the same one at another size. */
    refresh() {
        this._forget();
        this._timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, SETTLE_MS, () => {
            this._timer = 0;
            for (const {blurred, cover} of this._covers.values()) {
                if (!blurred || !cover)
                    continue;
                cover.get_first_child().content = this._snapshot();
                // Unlike a clone, an image does not follow the size of the window.
                cover.queue_relayout();
            }
            return GLib.SOURCE_REMOVE;
        });
    }

    _forget() {
        if (this._timer)
            GLib.source_remove(this._timer);
        this._timer = 0;
        this._still = null;
    }

    /** One image shared by all the blurs, null until the engine has drawn. */
    _snapshot() {
        try {
            this._still ??= this._source.paint_to_content(null);
        } catch (e) {
            console.warn(`awall: ${e.message}`);
        }
        return this._still;
    }

    destroy() {
        this._injections.clear();
        this.setSource(null);
        for (const actor of this._covers.keys())
            actor.disconnectObject(this);
        this._covers.clear();
    }

    /** Blurs made before this extension started: nothing recreates them. */
    _trackBlurs(parent) {
        const blurs = BLUR_SOURCE.test(parent.name ?? '');
        for (const actor of parent.get_children()) {
            if (blurs && actor instanceof Meta.BackgroundActor)
                this._track(actor, parent);
            else
                this._trackBlurs(actor);
        }
    }

    _track(actor, container) {
        this._covers.set(actor, {
            desktop: container === Main.layoutManager._backgroundGroup,
            blurred: BLUR_SOURCE.test(container.name ?? ''),
            cover: null,
        });
        actor.connectObject('destroy', () => this._covers.delete(actor), this);
        this._cover(actor);
    }

    _cover(actor) {
        const entry = this._covers.get(actor);
        entry.cover?.destroy();
        entry.cover = null;
        if (!this._source || (entry.desktop && actor.monitor === this._monitor))
            return;
        const copy = entry.blurred
            ? new Clutter.Actor({content: this._snapshot()})
            : new Clutter.Clone({source: this._source});
        entry.cover = new Cover(this._source, actor, copy);
        actor.layout_manager = new Clutter.BinLayout();
        actor.add_child(entry.cover);
    }
}
