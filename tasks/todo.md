# Goal: a real ASCII wallpaper on the desktop, clean and light

## Done
- [x] Two-pass rendering: engine GPU use divided by 2.7
- [x] Engine controlled through a socket, current wallpaper remembered
- [x] GNOME 50 extension, tested in an isolated session, then installed in the real one
- [x] Native application instead of the web page, OLED mode, logo
- [x] `awall install`: system detection, launcher, icon, embedded extension
- [x] GitHub releases with Release Please, one-line install

## English version and update fixes
- [x] Interface, commands, messages, comments, docs and file names in English
- [x] Wallpapers and settings from 0.1.0 still open, folders renamed
- [x] Launcher icon shows right after the installation
- [x] An update no longer leaves the wallpaper turned off, and repairs one that is
- [x] Update from 0.1.0 tested in an isolated session

## Blur my Shell
- [x] Still image for its static blur, renewed when the wallpaper or its size changes
- [x] Tested: both load orders, engine crash, awall off and on, frozen, two monitors, overview, Blur my Shell absent

## Open
- [ ] Real session: file picker, trash, suspend, lock and battery
- [ ] macOS port, to test on a Mac
- [ ] `layer-shell` for Hyprland, Sway and KDE
