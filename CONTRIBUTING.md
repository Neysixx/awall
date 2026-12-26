# Contributing to awall

## Report a bug

Open an [issue](https://github.com/Neysixx/awall/issues) with your distribution, the output of `gnome-shell --version`, your GPU, and what you expected to see. For a wallpaper that does not show, add:

    gnome-extensions info awall@neysixx.github.io
    journalctl --user -b | grep -i awall

## Build

You need a recent stable Rust toolchain. On Linux, awall runs on Wayland.

    git clone https://github.com/Neysixx/awall && cd awall
    cargo build --release
    ./target/release/awall                                      # the application
    ./target/release/awall walls/jellyfish.html --fullscreen    # the engine alone, Esc to quit

| Path | Content |
|---|---|
| `src/app.rs` | the application |
| `src/forge.rs` | image or text to grid, `.awall` files |
| `src/gfx.rs`, `assets/*.frag` | rendering and motions |
| `src/view.rs`, `src/control.rs` | desktop window and commands |
| `src/install.rs` | `awall install` |
| `extension/` | GNOME Shell integration |

A new motion is a branch in `assets/cell.frag` and a name in `EFFECTS`. Character sets and palettes are entries in `SETS` and `PALETTES`. These three tables are in `src/forge.rs`.

## Test

    cargo test
    cargo clippy --all-targets -- -D warnings

**Changes to `extension/` need care**: it runs inside GNOME Shell, so an error can break your session. Try them in a separate session first, with its own home folder:

    mkdir -p /tmp/awall-home/run && chmod 700 /tmp/awall-home/run
    env -u DISPLAY -u WAYLAND_DISPLAY -u XDG_CONFIG_HOME -u XDG_DATA_HOME -u XDG_STATE_HOME -u XDG_CACHE_HOME \
        HOME=/tmp/awall-home XDG_RUNTIME_DIR=/tmp/awall-home/run \
        dbus-run-session gnome-shell --headless --virtual-monitor 1920x1080 --wayland-display wl-test

## Submit a change

1. Fork the repository and create a branch.
2. Keep the change focused and the code simple. Avoid new dependencies when a few lines are enough.
3. Title the pull request as a [conventional commit](https://www.conventionalcommits.org), such as `feat: add a snow motion` or `fix: keep the wallpaper after suspend`. The changelog and the next version come from it.
4. For a visual change, add a screenshot.

Do not edit the version or `CHANGELOG.md`: Release Please does it. Releases are published by merging its pull request.
