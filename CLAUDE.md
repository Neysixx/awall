# awall: animated ASCII wallpapers

Goal: an animated ASCII wallpaper that looks good and is much lighter than a video or a browser.
Talk to the user in French. Everything in the repository and in the product is in English. Simple code, few dependencies.

## Target machine
Ubuntu, GNOME Shell 50.1, Wayland, Intel Lunar Lake GPU (xe driver), 32:9 screen.

## State
- `src/app.rs`: application (eframe/egui), opened by `awall` without arguments. Preview drawn by `gfx.rs`. `src/forge.rs`: image or ASCII to grid, `.awall` files (JSON with settings and source image), also reads the `.html` files of the former web editor, now removed. OLED mode by default: `#000000` background and black threshold. The glow stays on: it follows the image, so black areas stay off.
- `src/`: Rust engine (winit, glutin, glow). `view.rs` window and pace, `gfx.rs` rendering, `control.rs` socket and current wallpaper, `wall.rs` reads the `const D={...}` JSON.
- `src/install.rs`: `awall install`, system detection, embedded extension and icon. A new version of the extension needs a new login.
- `assets/cell.frag` then `assets/wall.frag`: per-character animation in a small texture, then drawing of the screen. Written in GLSL ES 2, translated to GLSL 3.30 by `gfx.rs` for the application.
- `extension/`: GNOME 50 extension. Starts `awall desktop`, makes its window a desktop window, puts a copy in the overview and on the other monitors, freezes the animation when the desktop is covered or on battery.
- `measure.py`: compares idle / awall / browser.
- `docs/`: README images, all rendered by awall from the built-in examples.

User files: wallpapers in `~/.local/share/awall/walls`, current wallpaper in `~/.local/state/awall/current`, socket `$XDG_RUNTIME_DIR/awall.sock`.

Format: RGBA grid `cols x rows`, rgb = color, a = rank of the character in `chars` (sorted by ink density).
`fine` = JPEG of the image at up to 2560 px, already at its final brightness: the shaders use it for colors and divide it by the ink of the character shown. Without it (pasted ASCII, files up to 0.2.0) the older path runs and must stay pixel identical.
`fixed` = pasted ASCII: letters do not change, only colors move. The shaders call it `still`, `fixed` is reserved in GLSL.

## Compatibility with 0.1.0
0.1.0 was in French. `control::migrate` moves its folder, `forge::english` and the serde aliases read its files, and the GSettings schema keeps its two old keys.
After an update the old extension code stays loaded until the next login and reads the schema again at every unlock: never remove or rename a key in the same release that stops using it.

## Measurements
Isolated headless GNOME session, 5120 x 1440, 15 frames/s, 2026-12-23. To redo in the real session.
|                                    | awall GPU | gnome-shell GPU | gnome-shell CPU |
|------------------------------------|-----------|-----------------|-----------------|
| wallpaper off                      | -         | 0.0             | 0.4             |
| wallpaper on                       | 2.3       | 2.8             | 1.9             |
| with blur-my-shell and ubuntu-dock | 2.3       | 13.6            | 4.2             |

With `fine`, 30 frames/s, full screen window, 2026-12-26: GPU 4.4% (3.1% without), CPU 1.3%, PSS 24 MB.
awall: CPU 0.5 to 0.7%, RAM PSS 31 MB, GPU 0 when the desktop is covered.
The extra cost comes from the dynamic blur of blur-my-shell, on the panel and on the dock, recomputed on every frame.

Blur my Shell 81, isolated session, 60 frames/s, 2026-12-26. The GPU clock varies, so gnome-shell GPU is given relative to the awall engine GPU in the same run.
|                                  | gnome-shell / engine GPU | gnome-shell CPU |
|----------------------------------|--------------------------|-----------------|
| no blur                          | 0.89                     | 7 to 9          |
| dynamic blur, panel and dock     | 1.09                     | 24              |
| static blur, still source        | 0.89                     | 11 to 14        |
| static blur, 0.3.0 (live source) | 7.6                      | 28              |

Blur my Shell is optional: `backgrounds.js` only recognizes the name of its blur sources (`bms-…-source`) and gives them a still image. The engine changes its window title when the wallpaper or its size changes, and the extension then renews that image.
Older comparison with Chrome, real session, before two-pass rendering: CPU 0.7 vs 14.6%, RAM 61 vs 503 MB, GPU 8.4 vs 12.0%.

## Extension
Original code: `~/gnome-ext-hanabi` is GPL-3.0, copy nothing from it.

Safety: the extension runs inside the GNOME Shell process, an error can break the session.
- Test in an isolated session first: `dbus-run-session gnome-shell --headless --virtual-monitor 5120x1440 --wayland-display wl-iso`, with separate `XDG_*`. `--devkit` needs `mutter-devkit`, missing here.
- Ask before installing or enabling the extension in the real session.
- Rescue from a console (Ctrl+Alt+F3): `gnome-extensions disable <uuid>`.
- Never run `gnome-extensions disable` then `enable` on a running extension: disabling waits for the other extensions to restart, and GNOME drops an `enable` received meanwhile. The installer restarts the engine process instead.

## Release
Release Please keeps a version pull request up to date from the conventional commits; merging it publishes. Do not change `version` by hand. `.github/workflows/release.yml` builds on Ubuntu 22.04 (old glibc) and publishes the binary, its SHA-256 sum and `install.sh`.

## Next
- macOS: window at desktop level, socket outside XDG_RUNTIME_DIR, `view.rs` and `glutin` without Wayland. The shaders already have their OpenGL 3.3 version.
- `layer-shell` for Hyprland, Sway and KDE.
- GL context loss: the engine stops and the extension starts it again. Not checked yet with a real suspend.

## Commands
    cargo build --release && cargo test
    ./target/release/awall install                               # install and turn on the version you built
    awall                                                        # application
    ./target/release/awall walls/jellyfish.html --fullscreen     # Esc to quit
    ./target/release/awall walls/coast.html --duration 3 --capture /tmp/x.ppm
    python3 measure.py walls/jellyfish.html                      # 50 s, do not touch anything
