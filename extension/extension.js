import Gio from 'gi://Gio';
import GObject from 'gi://GObject';

import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import * as QuickSettings from 'resource:///org/gnome/shell/ui/quickSettings.js';

import {Backgrounds} from './backgrounds.js';
import {Coverage} from './coverage.js';
import {Engine} from './engine.js';

const UPOWER = `<node><interface name="org.freedesktop.UPower">
  <property name="OnBattery" type="b" access="read"/>
</interface></node>`;

const Toggle = GObject.registerClass(
class AwallToggle extends QuickSettings.QuickMenuToggle {
    _init(settings, configure) {
        super._init({title: 'awall', iconName: 'preferences-desktop-wallpaper-symbolic', toggleMode: true});
        settings.bind('enabled', this, 'checked', Gio.SettingsBindFlags.DEFAULT);
        this.menu.setHeader('preferences-desktop-wallpaper-symbolic', 'ASCII wallpaper');
        const battery = new PopupMenu.PopupSwitchMenuItem('Freeze on battery', settings.get_boolean('pause-on-battery'));
        battery.connect('toggled', (_item, on) => settings.set_boolean('pause-on-battery', on));
        this.menu.addMenuItem(battery);
        this.menu.addAction('Settings…', configure);
    }
});

export default class AwallExtension extends Extension {
    enable() {
        this._settings = this.getSettings();
        this._backgrounds = new Backgrounds();
        this._engine = new Engine(this._backgrounds);
        this._covered = false;
        this._coverage = new Coverage(covered => {
            this._covered = covered;
            this._sync();
        });

        this._indicator = new QuickSettings.SystemIndicator();
        this._indicator.quickSettingsItems.push(new Toggle(this._settings, () => {
            Main.panel.closeQuickSettings();
            this._engine.configure();
        }));
        Main.panel.statusArea.quickSettings.addExternalIndicator(this._indicator);

        this._settings.connectObject('changed', () => this._sync(), this);
        this._cancel = new Gio.Cancellable();
        const Power = Gio.DBusProxy.makeProxyWrapper(UPOWER);
        new Power(Gio.DBus.system, 'org.freedesktop.UPower', '/org/freedesktop/UPower', (proxy, error) => {
            if (error)
                return;
            this._power = proxy;
            proxy.connectObject('g-properties-changed', () => this._sync(), this);
            this._sync();
        }, this._cancel);
        this._sync();
    }

    disable() {
        this._cancel.cancel();
        this._power?.disconnectObject(this);
        this._settings.disconnectObject(this);
        this._indicator.quickSettingsItems.forEach(item => item.destroy());
        this._indicator.destroy();
        this._coverage.destroy();
        this._engine.stop();
        this._backgrounds.destroy();
        this._cancel = this._power = this._settings = this._indicator = this._engine = this._backgrounds = this._coverage = null;
    }

    _sync() {
        const onBattery = this._settings.get_boolean('pause-on-battery') && !!this._power?.OnBattery;
        this._engine.freeze(this._covered || onBattery);
        if (this._settings.get_boolean('enabled'))
            this._engine.start();
        else
            this._engine.stop();
    }
}
