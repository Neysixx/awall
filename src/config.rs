//! La page de configuration, servie en local le temps de s'en servir.
//! Seule cette machine peut s'y connecter, et chaque appel doit porter le jeton
//! tiré au démarrage : un site ouvert à côté ne peut donc rien changer.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::{control, wall};

const PAGE: &str = include_str!("../editeur/index.html");
const MAX_BODY: usize = 32 << 20;
/// La page donne signe de vie chaque minute au pire ; sans nouvelles, on s'arrête.
const IDLE: Duration = Duration::from_secs(180);

struct Request {
    method: String,
    path: String,
    host: String,
    origin: Option<String>,
    token: String,
    body: String,
}

type Reply = Result<(&'static str, String), (u16, String)>;

pub fn run() -> Result<(), String> {
    let sock = TcpListener::bind(("127.0.0.1", 0)).map_err(|x| x.to_string())?;
    let host = sock.local_addr().map_err(|x| x.to_string())?.to_string();
    let mut raw = [0u8; 16];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut raw)).map_err(|x| x.to_string())?;
    let token: String = raw.iter().map(|b| format!("{b:02x}")).collect();
    let url = format!("http://{host}/#{token}");
    println!("Configuration : {url}\nLe serveur s'arrête tout seul quand la page est fermée.");
    if let Err(x) = Command::new("xdg-open").arg(&url).spawn() { eprintln!("Ouvre l'adresse à la main (xdg-open : {x})") }

    let start = Instant::now();
    let seen = Arc::new(AtomicU64::new(0));
    let s = seen.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(5));
        if start.elapsed().as_secs().saturating_sub(s.load(Ordering::Relaxed)) > IDLE.as_secs() { std::process::exit(0) }
    });
    for c in sock.incoming().flatten() {
        seen.store(start.elapsed().as_secs(), Ordering::Relaxed);
        let (host, token) = (host.clone(), token.clone());
        std::thread::spawn(move || serve(c, &host, &token));
    }
    Ok(())
}

fn serve(mut c: TcpStream, host: &str, token: &str) {
    let _ = c.set_read_timeout(Some(Duration::from_secs(10)));
    let (code, kind, body) = match read(&c).and_then(|r| route(&r, host, token)) {
        Ok((kind, body)) => (200, kind, body),
        Err((code, x)) => (code, "text/plain", x),
    };
    let _ = write!(c, "HTTP/1.1 {code} \r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
        X-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{body}", body.len());
}

fn read(c: &TcpStream) -> Result<Request, (u16, String)> {
    let bad = |x: &str| (400, x.to_string());
    let mut head = BufReader::new(c).take(16 << 10);
    let mut line = String::new();
    head.read_line(&mut line).map_err(|_| bad("requête illisible"))?;
    let mut first = line.split(' ');
    let (method, path) = (first.next().unwrap_or("").to_string(), first.next().unwrap_or("").to_string());
    let mut r = Request { method, path: decode(&path).ok_or(bad("adresse invalide"))?, host: String::new(), origin: None, token: String::new(), body: String::new() };
    let mut len = 0;
    loop {
        line.clear();
        if head.read_line(&mut line).map_err(|_| bad("requête illisible"))? == 0 { return Err(bad("requête incomplète")) }
        let Some((k, v)) = line.trim_end().split_once(':') else { break };
        let v = v.trim();
        match k.to_ascii_lowercase().as_str() {
            "host" => r.host = v.into(),
            "origin" => r.origin = Some(v.into()),
            "x-awall" => r.token = v.into(),
            "content-length" => len = v.parse().map_err(|_| bad("taille invalide"))?,
            _ => {}
        }
    }
    if len > MAX_BODY { return Err((413, "fond trop lourd".into())) }
    let mut body = vec![0; len];
    head.into_inner().read_exact(&mut body).map_err(|_| bad("requête incomplète"))?;
    r.body = String::from_utf8(body).map_err(|_| bad("texte invalide"))?;
    Ok(r)
}

fn decode(s: &str) -> Option<String> {
    let mut out = vec![];
    let mut it = s.bytes();
    while let Some(b) = it.next() {
        out.push(if b == b'%' { (char::from(it.next()?).to_digit(16)? * 16 + char::from(it.next()?).to_digit(16)?) as u8 } else { b });
    }
    String::from_utf8(out).ok()
}

/// Un nom de fond devient un nom de fichier : pas de chemin, pas de fichier caché.
fn file(name: &str) -> Result<PathBuf, (u16, String)> {
    let ok = !name.is_empty() && name.len() <= 120 && name.trim() == name && !name.starts_with('.') && !name.chars().any(|c| c == '/' || c.is_control());
    if !ok { return Err((400, "nom de fond invalide".into())) }
    Ok(control::library().map_err(fail)?.join(format!("{name}.html")))
}

fn fail(x: impl ToString) -> (u16, String) { (500, x.to_string()) }

fn route(r: &Request, host: &str, token: &str) -> Reply {
    if r.host != host || r.origin.as_ref().is_some_and(|o| *o != format!("http://{host}")) { return Err((403, "accès refusé".into())) }
    if r.method == "GET" && r.path == "/" { return Ok(("text/html", PAGE.into())) }
    if r.token != token { return Err((403, "jeton absent ou périmé : relance awall config".into())) }
    let done = || Ok(("application/json", "{}".to_string()));
    match (r.method.as_str(), r.path.as_str()) {
        ("GET", "/api/fonds") => Ok(("application/json", list()?)),
        (m, p) => {
            if let (true, Some(n)) = (m == "POST", p.strip_prefix("/api/appliquer/")) {
                let live = control::set(&file(n)?).map_err(fail)?;
                return Ok(("application/json", json!({ "affiche": live }).to_string()));
            }
            let f = file(p.strip_prefix("/api/fonds/").ok_or((404, "adresse inconnue".to_string()))?)?;
            match m {
                "GET" => Ok(("text/plain", std::fs::read_to_string(f).map_err(|x| (404, x.to_string()))?)),
                "PUT" => {
                    wall::parse(&r.body).map_err(|x| (400, x))?;
                    save(&f, &r.body).map_err(fail)?;
                    done()
                }
                "DELETE" => {
                    let o = Command::new("gio").arg("trash").arg(&f).output().map_err(fail)?;
                    if o.status.success() { done() } else { Err(fail(String::from_utf8_lossy(&o.stderr))) }
                }
                _ => Err((405, "méthode refusée".into())),
            }
        }
    }
}

/// Écrit à côté puis renomme : le moteur ne lit jamais un fichier à moitié écrit.
fn save(f: &Path, body: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(f.parent().unwrap_or(f))?;
    let tmp = f.with_file_name(format!(".{}.tmp", std::process::id()));
    std::fs::write(&tmp, body)?;
    std::fs::rename(tmp, f)
}

fn list() -> Result<String, (u16, String)> {
    let dir = control::library().map_err(fail)?;
    let mut names: Vec<String> = std::fs::read_dir(&dir).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".html").map(String::from))
        .filter(|n| file(n).is_ok()).collect();
    names.sort_by_key(|n| n.to_lowercase());
    let dir = dir.canonicalize().unwrap_or(dir);
    let cur = control::current().filter(|p| p.parent() == Some(&dir)).and_then(|p| Some(p.file_stem()?.to_str()?.to_string()));
    Ok(json!({ "actif": control::active(), "courant": cur, "fonds": names }).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(method: &str, path: &str, host: &str, origin: Option<&str>, token: &str) -> u16 {
        let r = Request { method: method.into(), path: path.into(), host: host.into(), origin: origin.map(Into::into), token: token.into(), body: "x".into() };
        route(&r, "127.0.0.1:1", "bon").map_or_else(|e| e.0, |_| 200)
    }

    #[test] fn refuse_les_acces_exterieurs() {
        assert_eq!(req("GET", "/", "127.0.0.1:1", None, ""), 200);
        assert_eq!(req("GET", "/", "pirate.test:1", None, ""), 403);
        assert_eq!(req("GET", "/api/fonds", "127.0.0.1:1", None, "faux"), 403);
        assert_eq!(req("GET", "/api/fonds", "127.0.0.1:1", Some("http://pirate.test"), "bon"), 403);
        assert_eq!(req("PUT", "/api/fonds/x", "127.0.0.1:1", None, "bon"), 400);
    }

    #[test] fn refuse_les_noms_dangereux() {
        for n in ["", ".", "..", "../x", "a/b", ".x", " x", "a\nb"] { assert!(file(n).is_err(), "{n:?}") }
        assert!(file("Méduse 2").is_ok());
        assert_eq!(decode("/M%C3%A9duse%202").as_deref(), Some("/Méduse 2"));
        assert!(decode("%2").is_none());
    }
}
