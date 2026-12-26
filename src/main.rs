//! awall: animated ASCII wallpapers.
mod app;
mod control;
mod forge;
mod gfx;
mod install;
mod view;
mod wall;

use std::path::Path;

const HELP: &str = "\
Usage:
  awall                    open the application: create, adjust and set wallpapers
  awall install            install awall and turn it on for the desktop
  awall set <wallpaper>    change the desktop wallpaper
  awall pause | resume     freeze or restart the desktop animation
  awall <wallpaper> [options]  show a wallpaper in a window
  awall desktop            desktop wallpaper, started by the GNOME extension

Window options:
  --fullscreen     full screen
  --fps <n>        override the frames per second of the file
  --duration <s>   quit after s seconds
  --capture <f>    save the frame due at that time as PPM

Keys: F for full screen, Esc or Q to quit";

fn window(first: String, mut it: impl Iterator<Item = String>) -> Result<(), String> {
    let (mut file, mut o) = (None, view::Options::default());
    let mut next = Some(first);
    while let Some(x) = next {
        let mut val = |n: &str| it.next().ok_or(format!("{n} needs a value"));
        let num = |s: String| s.parse::<f32>().ok().filter(|v| v.is_finite() && *v > 0.0).ok_or(format!("invalid number: {s}"));
        match x.as_str() {
            "--fullscreen" => o.fullscreen = true,
            "--fps" => o.fps = Some(num(val("--fps")?)?),
            "--duration" => o.duration = Some(num(val("--duration")?)?),
            "--capture" => o.capture = Some(val("--capture")?),
            _ if x.starts_with('-') => return Err(format!("unknown option: {x}")),
            _ => file = Some(x),
        }
        next = it.next();
    }
    view::run(o, wall::load(Path::new(&file.ok_or("missing file to show")?))?)
}

fn run() -> Result<(), String> {
    let mut it = std::env::args().skip(1);
    let Some(cmd) = it.next() else { return app::run() };
    match cmd.as_str() {
        "-h" | "--help" => { println!("{HELP}"); Ok(()) }
        // Former name, still called by an extension that is already loaded.
        "config" => app::run(),
        "install" => { println!("{}", install::run()?); Ok(()) }
        "pause" | "resume" => control::send(&cmd),
        "set" => {
            let live = control::set(Path::new(&it.next().ok_or("missing wallpaper file")?))?;
            println!("{}", if live { "Wallpaper changed." } else { "Wallpaper saved. It will show once the extension is running." });
            Ok(())
        }
        "desktop" => view::run(view::Options { desktop: true, ..Default::default() }, control::current_wall()?),
        _ => window(cmd, it),
    }
}

fn main() {
    if let Err(x) = run() { eprintln!("awall: {x}"); std::process::exit(1) }
}
