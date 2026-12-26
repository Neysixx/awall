//! Installation depuis le binaire seul : il contient l'extension GNOME, l'icône et le lanceur.
use std::path::{Path, PathBuf};
use std::process::Command;

const UUID: &str = "awall@neysixx.github.io";
const SHELL: u32 = 50;
const FILES: [(&str, &str); 6] = [
    ("metadata.json", include_str!("../extension/metadata.json")),
    ("extension.js", include_str!("../extension/extension.js")),
    ("engine.js", include_str!("../extension/engine.js")),
    ("backgrounds.js", include_str!("../extension/backgrounds.js")),
    ("coverage.js", include_str!("../extension/coverage.js")),
    ("schemas/org.gnome.shell.extensions.awall.gschema.xml", include_str!("../extension/schemas/org.gnome.shell.extensions.awall.gschema.xml")),
];
const ICON: &str = include_str!("../logo/awall.svg");

#[derive(Debug, PartialEq)]
enum System { Gnome, OldGnome(String), OtherLinux(String), MacOs, Unknown }

fn detect() -> System {
    if cfg!(target_os = "macos") { return System::MacOs }
    if !cfg!(target_os = "linux") { return System::Unknown }
    let var = |n: &str| std::env::var(n).unwrap_or_default();
    let version = output("gnome-shell", &["--version"]).unwrap_or_default();
    linux(&var("XDG_CURRENT_DESKTOP"), &var("XDG_SESSION_TYPE"), &version)
}

fn linux(desktop: &str, session: &str, version: &str) -> System {
    if !desktop.split(':').any(|d| d.eq_ignore_ascii_case("gnome")) { return System::OtherLinux(if desktop.is_empty() { "bureau inconnu".into() } else { desktop.into() }) }
    let major = version.split_whitespace().find_map(|w| w.split('.').next()?.parse::<u32>().ok());
    match major {
        Some(SHELL) if session != "x11" => System::Gnome,
        Some(SHELL) => System::OldGnome("GNOME sous X11".into()),
        _ => System::OldGnome(if version.trim().is_empty() { "GNOME de version inconnue".into() } else { version.trim().into() }),
    }
}

fn home() -> Result<PathBuf, String> { std::env::var_os("HOME").map(PathBuf::from).filter(|p| p.is_absolute()).ok_or("HOME n'est pas défini".into()) }

fn data() -> Result<PathBuf, String> {
    match std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()) { Some(p) => Ok(p), None => Ok(home()?.join(".local/share")) }
}

fn binary() -> Result<PathBuf, String> { Ok(home()?.join(".local/bin/awall")) }

fn output(cmd: &str, args: &[&str]) -> Result<String, String> {
    let o = Command::new(cmd).args(args).output().map_err(|x| format!("{cmd} : {x}"))?;
    if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).into_owned()) } else { Err(format!("{cmd} : {}", String::from_utf8_lossy(&o.stderr).trim())) }
}

/// Écrit à côté puis renomme : un binaire en cours d'exécution ne peut pas être réécrit sur place.
/// Rend vrai si le contenu a changé.
fn put(path: &Path, content: &[u8], exec: bool) -> Result<bool, String> {
    if std::fs::read(path).is_ok_and(|old| old == content) { return Ok(false) }
    let fail = |x: std::io::Error| format!("{} : {x}", path.display());
    std::fs::create_dir_all(path.parent().unwrap_or(path)).map_err(fail)?;
    let tmp = path.with_extension("nouveau");
    std::fs::write(&tmp, content).map_err(fail)?;
    #[cfg(unix)]
    if exec {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).map_err(fail)?;
    }
    std::fs::rename(&tmp, path).map_err(fail)?;
    Ok(true)
}

/// Ce que l'application doit proposer : rien, installer ou mettre à jour.
pub fn offer() -> Option<&'static str> {
    if !cfg!(target_os = "linux") { return None }
    let (Ok(target), Ok(me)) = (binary(), std::env::current_exe()) else { return None };
    if !target.exists() || (detect() == System::Gnome && !data().ok()?.join("gnome-shell/extensions").join(UUID).exists()) { return Some("Installer sur ce PC") }
    let same = me == target || std::fs::read(&me).ok() == std::fs::read(&target).ok();
    (!same).then_some("Mettre à jour awall")
}

pub fn run() -> Result<String, String> {
    let system = detect();
    match system {
        System::MacOs => return Err("macOS détecté. Le fond derrière les icônes n'y est pas encore pris en charge.".into()),
        System::Unknown => return Err("Système non pris en charge pour l'instant.".into()),
        _ => {}
    }
    let (data, target) = (data()?, binary()?);
    let me = std::env::current_exe().map_err(|x| x.to_string())?;
    let updated = me != target && put(&target, &std::fs::read(&me).map_err(|x| x.to_string())?, true)?;
    put(&data.join("icons/hicolor/scalable/apps/awall.svg"), ICON.as_bytes(), false)?;
    let launcher = format!("[Desktop Entry]\nType=Application\nName=awall\nComment=Fonds d'écran ASCII animés\nExec=\"{}\"\nIcon=awall\nTerminal=false\nCategories=Utility;\nStartupWMClass=awall\n", target.display());
    put(&data.join("applications/awall.desktop"), launcher.as_bytes(), false)?;
    match system {
        System::Gnome => gnome(&data, updated),
        System::OldGnome(v) => Ok(format!("Application installée. {v} détecté : le fond de bureau demande GNOME {SHELL} sous Wayland.")),
        System::OtherLinux(d) => Ok(format!("Application installée. {d} détecté : le fond derrière les icônes n'y est pas encore pris en charge.")),
        System::MacOs | System::Unknown => unreachable!("écartés plus haut"),
    }
}

fn gnome(data: &Path, updated: bool) -> Result<String, String> {
    let dir = data.join("gnome-shell/extensions").join(UUID);
    let mut changed = false;
    for (name, content) in FILES { changed |= put(&dir.join(name), content.as_bytes(), false)? }
    let schemas = dir.join("schemas");
    if changed || !schemas.join("gschemas.compiled").exists() { output("glib-compile-schemas", &["--strict", &schemas.to_string_lossy()])?; }

    let known = output("gnome-extensions", &["info", UUID]);
    let running = crate::control::active();
    if known.is_ok() {
        // Relance le moteur pour qu'il prenne le nouveau binaire.
        if running && updated { output("gnome-extensions", &["disable", UUID])?; }
        output("gnome-extensions", &["enable", UUID])?;
    } else {
        // GNOME Shell ne découvre une extension qu'à l'ouverture de session : on l'active d'avance.
        for (key, on) in [("enabled-extensions", true), ("disabled-extensions", false)] {
            let old = output("gsettings", &["get", "org.gnome.shell", key])?;
            let new = with(&old, on);
            if new != old.trim() { output("gsettings", &["set", "org.gnome.shell", key, &new])?; }
        }
    }
    if output("gsettings", &["get", "org.gnome.shell", "disable-user-extensions"]).is_ok_and(|v| v.trim() == "true") {
        return Ok("Installé, mais les extensions sont coupées dans GNOME. Réactive-les dans l'application Extensions.".into());
    }
    Ok(match (known.is_ok(), changed) {
        (false, _) => "Installé. Déconnecte-toi puis reconnecte-toi une fois : le fond s'affichera tout seul.",
        (true, true) => "Mis à jour. L'extension prendra sa nouvelle version à ta prochaine connexion.",
        (true, false) => "Installé et actif.",
    }.into())
}

/// Ajoute ou retire l'extension d'une liste au format de gsettings.
fn with(list: &str, on: bool) -> String {
    let mut v: Vec<&str> = list.split('\'').skip(1).step_by(2).filter(|x| *x != UUID).collect();
    let had = list.contains(UUID);
    if on == had { return list.trim().into() }
    if on { v.push(UUID) }
    if v.is_empty() { return "@as []".into() }
    format!("['{}']", v.join("', '"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn reconnait_le_bureau() {
        assert_eq!(linux("ubuntu:GNOME", "wayland", "GNOME Shell 50.1"), System::Gnome);
        assert!(matches!(linux("GNOME", "wayland", "GNOME Shell 48.2"), System::OldGnome(_)));
        assert!(matches!(linux("GNOME", "x11", "GNOME Shell 50.1"), System::OldGnome(_)));
        assert!(matches!(linux("Hyprland", "wayland", ""), System::OtherLinux(_)));
    }

    #[test] fn garde_les_autres_extensions() {
        assert_eq!(with("@as []\n", true), format!("['{UUID}']"));
        assert_eq!(with("['a@b', 'c@d']\n", true), format!("['a@b', 'c@d', '{UUID}']"));
        assert_eq!(with(&format!("['a@b', '{UUID}']"), false), "['a@b']");
        assert_eq!(with(&format!("['{UUID}']"), false), "@as []");
        assert_eq!(with("['a@b']", false), "['a@b']");
    }
}
