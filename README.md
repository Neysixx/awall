# awall

<img src="logo/awall.svg" width="96" alt="">

Animated ASCII wallpapers. A single Rust binary: the application, the engine and the desktop integration.

## Install

    curl -fsSL https://github.com/Neysixx/awall/releases/latest/download/install.sh | sh

The same command updates. The installer detects the system:

| System | Application | Wallpaper behind the icons |
|---|---|---|
| GNOME 50, Wayland | yes | yes, after logging out once the first time |
| Other Linux desktop on Wayland | yes | not yet |
| macOS | not yet | not yet |

## Use

    awall                         # open the application
    awall set my-wallpaper.awall  # change the wallpaper
    awall pause                   # freeze, then awall resume
    awall my-wallpaper.awall      # show a wallpaper in a window

The animation stops on its own when windows cover the desktop, and on battery (see the quick settings menu).
OLED mode, on by default, turns dark pixels off.

If something goes wrong, from a console (Ctrl+Alt+F3): `gnome-extensions disable awall@neysixx.github.io`

## Develop

    cargo build --release && cargo test
    ./target/release/awall install             # install the version you built
    python3 measure.py walls/jellyfish.html    # compare with a browser, 50 s

- `src/`: application, engine, commands and installer
- `assets/`: shaders, fonts and example images
- `extension/`: GNOME Shell integration

To publish, merge the pull request opened by Release Please. GitHub creates the release and attaches the binary.

Built-in fonts: DejaVu Sans Mono Bold (DejaVu / Bitstream Vera license) and Ubuntu Sans Mono (`assets/UbuntuSansMono-LICENSE.txt`).
