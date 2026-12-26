//! Installs from the binary alone: it holds the GNOME extension, the icon and the launcher.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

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
    if !desktop.split(':').any(|d| d.eq_ignore_ascii_case("gnome")) { return System::OtherLinux(if desktop.is_empty() { "unknown desktop".into() } else { desktop.into() }) }
    let major = version.split_whitespace().find_map(|w| w.split('.').next()?.parse::<u32>().ok());
    match major {
        Some(SHELL) if session != "x11" => System::Gnome,
        Some(SHELL) => System::OldGnome("GNOME on X11".into()),
        _ => System::OldGnome(if version.trim().is_empty() { "unknown GNOME version".into() } else { version.trim().into() }),
    }
}

fn home() -> Result<PathBuf, String> { std::env::var_os("HOME").map(PathBuf::from).filter(|p| p.is_absolute()).ok_or("HOME is not set".into()) }

fn data() -> Result<PathBuf, String> {
    match std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()) { Some(p) => Ok(p), None => Ok(home()?.join(".local/share")) }
}

fn binary() -> Result<PathBuf, String> { Ok(home()?.join(".local/bin/awall")) }

fn output(cmd: &str, args: &[&str]) -> Result<String, String> {
    let o = Command::new(cmd).args(args).env("LC_ALL", "C").output().map_err(|x| format!("{cmd}: {x}"))?;
    if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).into_owned()) } else { Err(format!("{cmd}: {}", String::from_utf8_lossy(&o.stderr).trim())) }
}

/// Writes next to the file then renames: a running binary cannot be rewritten in place.
/// Returns true if the content changed.
fn put(path: &Path, content: &[u8], exec: bool) -> Result<bool, String> {
    if std::fs::read(path).is_ok_and(|old| old == content) { return Ok(false) }
    let fail = |x: std::io::Error| format!("{}: {x}", path.display());
    std::fs::create_dir_all(path.parent().unwrap_or(path)).map_err(fail)?;
    let tmp = path.with_extension("new");
    std::fs::write(&tmp, content).map_err(fail)?;
    #[cfg(unix)]
    if exec {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).map_err(fail)?;
    }
    std::fs::rename(&tmp, path).map_err(fail)?;
    Ok(true)
}

/// What the application should offer: nothing, install or update.
pub fn offer() -> Option<&'static str> {
    if !cfg!(target_os = "linux") { return None }
    let (Ok(target), Ok(me)) = (binary(), std::env::current_exe()) else { return None };
    if !target.exists() || (detect() == System::Gnome && !data().ok()?.join("gnome-shell/extensions").join(UUID).exists()) { return Some("Install on this computer") }
    let same = me == target || std::fs::read(&me).ok() == std::fs::read(&target).ok();
    (!same).then_some("Update awall")
}

pub fn run() -> Result<String, String> {
    let system = detect();
    match system {
        System::MacOs => return Err("macOS detected. The wallpaper behind the icons is not supported there yet.".into()),
        System::Unknown => return Err("This system is not supported yet.".into()),
        _ => {}
    }
    crate::control::migrate();
    let (data, target) = (data()?, binary()?);
    let me = std::env::current_exe().map_err(|x| x.to_string())?;
    let updated = me != target && put(&target, &std::fs::read(&me).map_err(|x| x.to_string())?, true)?;
    let icons = data.join("icons/hicolor");
    put(&icons.join("scalable/apps/awall.svg"), ICON.as_bytes(), false)?;
    // GNOME Shell only looks for new icons when the date of this folder changes.
    std::fs::File::open(&icons).and_then(|d| d.set_modified(SystemTime::now())).map_err(|x| format!("{}: {x}", icons.display()))?;
    let launcher = format!("[Desktop Entry]\nType=Application\nName=awall\nComment=Animated ASCII wallpapers\nExec=\"{}\"\nIcon=awall\nTerminal=false\nCategories=Utility;\nStartupWMClass=awall\n", target.display());
    put(&data.join("applications/awall.desktop"), launcher.as_bytes(), false)?;
    match system {
        System::Gnome => gnome(&data, &target, updated),
        System::OldGnome(v) => Ok(format!("Application installed. {v} detected: the desktop wallpaper needs GNOME {SHELL} on Wayland.")),
        System::OtherLinux(d) => Ok(format!("Application installed. {d} detected: the wallpaper behind the icons is not supported there yet.")),
        System::MacOs | System::Unknown => unreachable!("ruled out above"),
    }
}

fn gnome(data: &Path, target: &Path, updated: bool) -> Result<String, String> {
    let dir = data.join("gnome-shell/extensions").join(UUID);
    let mut changed = false;
    for (name, content) in FILES { changed |= put(&dir.join(name), content.as_bytes(), false)? }
    let schemas = dir.join("schemas");
    if changed || !schemas.join("gschemas.compiled").exists() { output("glib-compile-schemas", &["--strict", &schemas.to_string_lossy()])?; }

    let info = || output("gnome-extensions", &["info", UUID]);
    let active = || info().is_ok_and(|s| s.contains("State: ACTIVE"));
    let known = info().is_ok();
    if known && active() {
        // The extension starts the engine again within two seconds, from the new binary.
        if updated { let _ = output("pkill", &["-xf", &format!("{} desktop", target.display())]); }
    } else if known {
        // GNOME ignores "enable" for an extension it already lists as enabled, even a stopped one.
        for cmd in ["disable", "enable"] { output("gnome-extensions", &[cmd, UUID])?; }
    } else {
        // GNOME Shell only discovers an extension at login: turn it on ahead of time.
        for (key, on) in [("enabled-extensions", true), ("disabled-extensions", false)] {
            let old = output("gsettings", &["get", "org.gnome.shell", key])?;
            let new = with(&old, on);
            if new != old.trim() { output("gsettings", &["set", "org.gnome.shell", key, &new])?; }
        }
    }
    if output("gsettings", &["get", "org.gnome.shell", "disable-user-extensions"]).is_ok_and(|v| v.trim() == "true") {
        return Ok("Installed, but extensions are turned off in GNOME. Turn them back on in the Extensions application.".into());
    }
    if known && !(0..25).any(|_| active() || { std::thread::sleep(Duration::from_millis(200)); false }) {
        return Err("Installed, but GNOME did not start the extension. Log out and back in.".into());
    }
    Ok(match (known, changed) {
        (false, _) => "Installed. Log out and back in once: the wallpaper will then show on its own.",
        (true, true) => "Updated. The wallpaper already runs the new version, its quick settings menu will follow at your next login.",
        (true, false) => "Installed and running.",
    }.into())
}

/// Adds the extension to a list in gsettings format, or removes it.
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

    #[test] fn detects_the_desktop() {
        assert_eq!(linux("ubuntu:GNOME", "wayland", "GNOME Shell 50.1"), System::Gnome);
        assert!(matches!(linux("GNOME", "wayland", "GNOME Shell 48.2"), System::OldGnome(_)));
        assert!(matches!(linux("GNOME", "x11", "GNOME Shell 50.1"), System::OldGnome(_)));
        assert!(matches!(linux("Hyprland", "wayland", ""), System::OtherLinux(_)));
    }

    #[test] fn keeps_other_extensions() {
        assert_eq!(with("@as []\n", true), format!("['{UUID}']"));
        assert_eq!(with("['a@b', 'c@d']\n", true), format!("['a@b', 'c@d', '{UUID}']"));
        assert_eq!(with(&format!("['a@b', '{UUID}']"), false), "['a@b']");
        assert_eq!(with(&format!("['{UUID}']"), false), "@as []");
        assert_eq!(with("['a@b']", false), "['a@b']");
    }
}
