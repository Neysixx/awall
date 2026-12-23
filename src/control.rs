//! Pilotage du fond de bureau : fond courant mémorisé, socket Unix pour les
//! commandes, entrée standard pour l'extension GNOME.
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use winit::event_loop::EventLoopProxy;

use crate::wall::{self, Wall};

const DEFAULT: &str = include_str!("../fonds/meduse.html");

pub enum Msg {
    Set(Box<Wall>),
    Pause(bool),
    Cover(bool),
    Quit,
}

fn dir(var: &str, home: &str) -> Result<PathBuf, String> {
    let base = std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(home))).ok_or("HOME n'est pas défini")?;
    Ok(base.join("awall"))
}

/// Dossier des fonds enregistrés par la page de configuration.
pub fn library() -> Result<PathBuf, String> { dir("XDG_DATA_HOME", ".local/share").map(|d| d.join("fonds")) }

fn state() -> Result<PathBuf, String> { dir("XDG_STATE_HOME", ".local/state").map(|d| d.join("courant")) }

fn socket() -> Result<PathBuf, String> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|d| Path::new(&d).join("awall.sock")).ok_or("XDG_RUNTIME_DIR n'est pas défini".into())
}

pub fn current() -> Option<PathBuf> { std::fs::read_to_string(state().ok()?).ok().map(PathBuf::from) }

/// Le dernier fond choisi, ou celui par défaut s'il manque ou ne se lit plus.
pub fn current_wall() -> Result<Wall, String> {
    match current().map(|p| wall::load(&p)) {
        Some(Ok(w)) => return Ok(w),
        Some(Err(x)) => eprintln!("awall : {x}, fond par défaut affiché"),
        None => {}
    }
    wall::parse(DEFAULT)
}

/// Mémorise le fond et l'affiche tout de suite si le bureau est actif.
pub fn set(path: &Path) -> Result<bool, String> {
    let path = path.canonicalize().map_err(|x| format!("{} : {x}", path.display()))?;
    wall::load(&path)?;
    let text = path.to_str().filter(|p| !p.contains('\n')).ok_or("nom de fichier non pris en charge")?;
    let file = state()?;
    std::fs::create_dir_all(file.parent().unwrap_or(&file)).and_then(|_| std::fs::write(&file, text)).map_err(|x| format!("{} : {x}", file.display()))?;
    match UnixStream::connect(socket()?) {
        Ok(s) => ask(s, &format!("set {text}")).map(|_| true),
        Err(_) => Ok(false),
    }
}

pub fn send(cmd: &str) -> Result<(), String> {
    ask(UnixStream::connect(socket()?).map_err(|_| "le fond de bureau n'est pas actif")?, cmd)
}

pub fn active() -> bool { socket().is_ok_and(|p| UnixStream::connect(p).is_ok()) }

fn ask(mut s: UnixStream, cmd: &str) -> Result<(), String> {
    let e = |x: std::io::Error| format!("fond de bureau : {x}");
    s.set_read_timeout(Some(Duration::from_secs(5))).map_err(e)?;
    writeln!(s, "{cmd}").map_err(e)?;
    let mut r = String::new();
    s.read_to_string(&mut r).map_err(e)?;
    if r == "ok" { Ok(()) } else { Err(r) }
}

fn obey(cmd: &str) -> Result<Msg, String> {
    match cmd {
        "pause" => Ok(Msg::Pause(true)),
        "resume" => Ok(Msg::Pause(false)),
        "hide" => Ok(Msg::Cover(true)),
        "show" => Ok(Msg::Cover(false)),
        _ => match cmd.strip_prefix("set ") {
            Some(p) => wall::load(Path::new(p)).map(|w| Msg::Set(Box::new(w))),
            None => Err(format!("commande inconnue : {cmd}")),
        },
    }
}

pub fn listen(proxy: EventLoopProxy<Msg>) -> Result<(), String> {
    let path = socket()?;
    if UnixStream::connect(&path).is_ok() { return Err("un fond de bureau est déjà actif".into()) }
    let _ = std::fs::remove_file(&path);
    let sock = UnixListener::bind(&path).map_err(|x| format!("{} : {x}", path.display()))?;
    let p = proxy.clone();
    std::thread::spawn(move || for s in sock.incoming().flatten() { answer(s, &p) });
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            match obey(&line) { Ok(m) => { let _ = proxy.send_event(m); } Err(x) => eprintln!("awall : {x}") }
        }
        // L'extension a fermé le tuyau, ou GNOME Shell est mort.
        let _ = proxy.send_event(Msg::Quit);
    });
    Ok(())
}

fn answer(mut s: UnixStream, proxy: &EventLoopProxy<Msg>) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(1)));
    let mut line = String::new();
    if BufReader::new((&s).take(8192)).read_line(&mut line).is_err() || line.is_empty() { return }
    let r = obey(line.trim_end_matches('\n')).and_then(|m| proxy.send_event(m).map_err(|_| "arrêt en cours".into()));
    let _ = s.write_all(r.map_or_else(|x| x, |_| "ok".into()).as_bytes());
}
