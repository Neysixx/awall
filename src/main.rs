//! awall : fonds d'écran ASCII animés.
mod app;
mod control;
mod forge;
mod gfx;
mod install;
mod view;
mod wall;

use std::path::Path;

const AIDE: &str = "\
Usage :
  awall                 ouvre l'application : crée, règle et applique les fonds
  awall install         installe awall et l'active sur le bureau
  awall set <fond>      change le fond du bureau
  awall pause | resume  fige ou relance l'animation du bureau
  awall <fond> [options]  affiche un fond dans une fenêtre
  awall desktop         fond de bureau, lancé par l'extension GNOME

Options de la fenêtre :
  --fullscreen     plein écran
  --fps <n>        remplace les images par seconde du fichier
  --duration <s>   quitte après s secondes
  --capture <f>    enregistre en PPM l'image prévue à cet instant

Touches : F plein écran, Échap ou Q pour quitter";

fn window(first: String, mut it: impl Iterator<Item = String>) -> Result<(), String> {
    let (mut file, mut o) = (None, view::Options::default());
    let mut next = Some(first);
    while let Some(x) = next {
        let mut val = |n: &str| it.next().ok_or(format!("{n} attend une valeur"));
        let num = |s: String| s.parse::<f32>().ok().filter(|v| v.is_finite() && *v > 0.0).ok_or(format!("nombre invalide : {s}"));
        match x.as_str() {
            "--fullscreen" => o.fullscreen = true,
            "--fps" => o.fps = Some(num(val("--fps")?)?),
            "--duration" => o.duration = Some(num(val("--duration")?)?),
            "--capture" => o.capture = Some(val("--capture")?),
            _ if x.starts_with('-') => return Err(format!("option inconnue : {x}")),
            _ => file = Some(x),
        }
        next = it.next();
    }
    view::run(o, wall::load(Path::new(&file.ok_or("il manque le fichier à afficher")?))?)
}

fn run() -> Result<(), String> {
    let mut it = std::env::args().skip(1);
    let Some(cmd) = it.next() else { return app::run() };
    match cmd.as_str() {
        "-h" | "--help" => { println!("{AIDE}"); Ok(()) }
        // Ancien nom, encore appelé par une extension déjà chargée.
        "config" => app::run(),
        "install" => { println!("{}", install::run()?); Ok(()) }
        "pause" | "resume" => control::send(&cmd),
        "set" => {
            let live = control::set(Path::new(&it.next().ok_or("il manque le fichier du fond")?))?;
            println!("{}", if live { "Fond changé." } else { "Fond mémorisé. Il s'affichera quand l'extension sera active." });
            Ok(())
        }
        "desktop" => view::run(view::Options { desktop: true, ..Default::default() }, control::current_wall()?),
        _ => window(cmd, it),
    }
}

fn main() {
    if let Err(x) = run() { eprintln!("awall : {x}"); std::process::exit(1) }
}
