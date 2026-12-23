import Clutter from 'gi://Clutter';
import Cogl from 'gi://Cogl';
import GObject from 'gi://GObject';
import Shell from 'gi://Shell';

import {InjectionManager} from 'resource:///org/gnome/shell/extensions/extension.js';
import {BackgroundManager} from 'resource:///org/gnome/shell/ui/background.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

/** Arrondit les coins comme GNOME le fait pour son propre fond dans la vue d'ensemble. */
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

    /** @param {number[]} area centre puis demi-taille de la partie visible */
    update(width, height, area, radius) {
        this.set_uniform_float(this._area, 4, area);
        this.set_uniform_float(this._size, 2, [width, height]);
        this.set_uniform_float(this._radius, 1, [radius]);
        this.queue_repaint();
    }
});

/** Copie de la fenêtre du moteur, agrandie pour couvrir toute la place sans se déformer. */
const Cover = GObject.registerClass(
class AwallCover extends Clutter.Actor {
    _init(source, background) {
        super._init({clip_to_allocation: true, x_expand: true, y_expand: true});
        this._source = source;
        this.add_child(new Clutter.Clone({source}));
        this._monitor = background.monitor;
        const content = this._content = background.content;
        this._round = new Round({enabled: false});
        this.add_effect(this._round);
        content.connectObject('notify::rounded-clip-radius', () => this._updateRound(), this);
        this.connect('notify::allocation', () => this._updateRound());
    }

    /** L'effet passe par une image intermédiaire : il reste coupé quand les coins sont droits. */
    _updateRound() {
        const radius = this._content.rounded_clip_radius;
        this._round.enabled = radius > 0;
        const monitor = Main.layoutManager.monitors[this._monitor];
        if (!radius || !monitor)
            return;
        // La vue d'ensemble ne montre que la zone de travail, sans la barre ni le dock.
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
 * GNOME recrée ses fonds à la demande : vue d'ensemble, changement d'espace de
 * travail, autres écrans. On pose une copie sur chacun, sauf là où la vraie
 * fenêtre est déjà visible.
 */
export class Backgrounds {
    constructor() {
        this._covers = new Map();
        this._source = null;
        this._injections = new InjectionManager();
        const track = (actor, container) => this._track(actor, container);
        this._injections.overrideMethod(BackgroundManager.prototype, '_createBackgroundActor', original => function (...args) {
            const actor = original.apply(this, args);
            track(actor, this._container);
            return actor;
        });
        Main.layoutManager._updateBackgrounds();
    }

    setSource(source, monitor = -1) {
        if (this._source === source && this._monitor === monitor)
            return;
        this._source = source;
        this._monitor = monitor;
        for (const actor of this._covers.keys())
            this._cover(actor);
    }

    destroy() {
        this._injections.clear();
        this.setSource(null);
        for (const actor of this._covers.keys())
            actor.disconnectObject(this);
        this._covers.clear();
    }

    _track(actor, container) {
        this._covers.set(actor, {desktop: container === Main.layoutManager._backgroundGroup, cover: null});
        actor.connectObject('destroy', () => this._covers.delete(actor), this);
        this._cover(actor);
    }

    _cover(actor) {
        const entry = this._covers.get(actor);
        entry.cover?.destroy();
        entry.cover = null;
        if (!this._source || (entry.desktop && actor.monitor === this._monitor))
            return;
        entry.cover = new Cover(this._source, actor);
        actor.layout_manager = new Clutter.BinLayout();
        actor.add_child(entry.cover);
    }
}
