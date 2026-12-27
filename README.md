<div align="center">

<img src="logo/awall.svg" width="112" alt="awall logo">

# awall

**Turn any image into a living ASCII wallpaper.**

One small native binary: no browser, no video, almost no CPU.

[![Release](https://img.shields.io/github/v/release/Neysixx/awall?color=black)](https://github.com/Neysixx/awall/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/Neysixx/awall/release.yml?branch=main&color=black)](https://github.com/Neysixx/awall/actions/workflows/release.yml)

[Install](#install) · [Results](#results) · [How it works](#how-it-works) · [Performance](#performance) · [Contributing](#contributing)

<img src="docs/app.webp" alt="The awall application open over a desktop showing the jellyfish wallpaper">

</div>

## Features

- **Your images**: open a JPG, PNG or WebP, or paste ASCII art you already have.
- **Six motions**, with adjustable strength, speed and frame rate.
- **Detailed**: up to 1024 columns, with colors finer than the characters.
- **Six character sets and five palettes**, or your own characters and the colors of the image.
- **OLED first**: pure black background, dark areas fully off, bright colors kept.
- **Behind your icons**: a real desktop background on GNOME, on every monitor.
- **Discreet**: the animation stops when windows cover the desktop, and on battery.

## Results

The source image, then what awall draws:

<img src="docs/before-after.webp" alt="A ringed planet, first as an image, then drawn with colored ASCII characters">

Two more built-in examples, on a 32:9 screen:

<img src="docs/jellyfish.webp" alt="Pink and blue jellyfish drawn with ASCII characters">

<img src="docs/coast.webp" alt="A coast drawn with ASCII characters">

The six motions:

<img src="docs/motions.gif" alt="The same jellyfish animated with Waves, Drift, Rain, Sparkle, Sweep and Glitch">

## Install

    curl -fsSL https://github.com/Neysixx/awall/releases/latest/download/install.sh | sh

The script downloads the latest release, checks its SHA-256 sum and installs everything in your home folder, without root. Run it again to update.

| System | Application | Wallpaper behind the icons |
|---|---|---|
| GNOME 50, Wayland | yes | yes, after logging out once the first time |
| Other Linux desktop on Wayland | yes | not yet |
| macOS | not yet | not yet |

Releases are built for x86_64 and need glibc 2.35 or newer (Ubuntu 22.04 and later).

<details>
<summary>Turn it off or uninstall</summary>

Turn the wallpaper off, also from a console (Ctrl+Alt+F3) if something goes wrong:

    gnome-extensions disable awall@neysixx.github.io

Then remove the files. Your saved wallpapers stay in `~/.local/share/awall`.

    rm -r ~/.local/share/gnome-shell/extensions/awall@neysixx.github.io
    rm ~/.local/bin/awall ~/.local/share/applications/awall.desktop
    rm ~/.local/share/icons/hicolor/scalable/apps/awall.svg

</details>

## Use

Open **awall** from your applications, choose **New image…**, adjust, then **Set as wallpaper**.

From a terminal:

    awall                         # open the application
    awall set my-wallpaper.awall  # change the wallpaper
    awall pause                   # freeze, then awall resume
    awall my-wallpaper.awall      # show a wallpaper in a window
    awall --help                  # everything else

## How it works

1. **Image to grid.** The image is cropped to your screen format and reduced to one cell per character, 400 columns by default. Each cell keeps a brightness.
2. **Brightness to character.** awall measures how much ink each character of the chosen set uses, sorts them, then gives light characters to dark areas and dense ones to bright areas. In OLED mode, everything below the black threshold stays empty.
3. **Fine colors.** The image is also kept at up to 2560 pixels wide. It colors the inside of each character, and dims it to the exact brightness, so details smaller than a character still show.
4. **Animation on the GPU.** A first shader computes the motion once per character, into a tiny texture. A second one draws the characters on the screen. On a 5120 x 1440 screen, 7 million pixels only read a result computed 22,400 times.
5. **On the desktop.** A GNOME Shell extension starts the engine, keeps its window behind everything else, and tells it when to stop drawing.

A wallpaper is a single `.awall` file that holds the grid, the settings and the source image, so you can share it and edit it again.

## Performance

Intel Lunar Lake laptop, 5120 x 1440, 15 frames per second:

| | awall | Same wallpaper in Chrome |
|---|---|---|
| CPU, % of one core | **0.7** | 14.6 |
| Memory (PSS) | **61 MB** | 503 MB |
| GPU | **8.4%** | 12.0% |

This comparison dates from an early version. The engine has since moved to the two-step rendering described above: in a test session on the same machine, a detailed image at 30 frames per second takes 4.4% of the GPU, 1.3% of a core and 24 MB. It uses no GPU at all while windows cover the desktop.

GNOME also has to redraw the desktop for each frame. That is cheap on its own (2.8% of the GPU), but extensions that blur the dock or the top bar can recompute their blur every time and cost more than awall itself (13.6% in the same test).

awall needs no other extension. If you do use Blur my Shell, keep the static blur for the panel and the dock: awall gives it a still image of the wallpaper, so the blur is computed once and adds no measurable GPU load. The dynamic blur is recomputed on every frame.

Measure on your own machine: `python3 measure.py walls/jellyfish.html`

## Contributing

Bug reports, ideas and pull requests are welcome. Good places to start:

- **Hyprland, Sway and KDE**: show the wallpaper behind the icons with `layer-shell`
- **macOS**: a window at desktop level
- New motions, character sets and palettes

[CONTRIBUTING.md](CONTRIBUTING.md) explains how to build, test and submit a change.

## License

awall is released under the [MIT license](LICENSE).

Built-in fonts keep their own: DejaVu Sans Mono Bold (DejaVu / Bitstream Vera license) and Ubuntu Sans Mono ([license](assets/UbuntuSansMono-LICENSE.txt)).

## Credits

Built with [egui](https://github.com/emilk/egui), [winit](https://github.com/rust-windowing/winit), [glutin](https://github.com/rust-windowing/glutin) and [glow](https://github.com/grovesNL/glow).
