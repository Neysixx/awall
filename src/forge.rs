//! Makes a wallpaper: image or pasted ASCII to animated grid, and the library files.
use std::path::{Path, PathBuf};

use base64::{engine::general_purpose::STANDARD, Engine};
use image::{imageops, RgbImage};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{control, gfx, wall::{self, Wall}};

pub const SETS: [(&str, &str); 6] = [
    ("Classic", " .:-=+*#%@"),
    ("Detailed", " .'`^,:;Il!i~+_-?][}{1)(|/tfjrxnuvczXYUJCLQ0OZmwqpdbkhao*#MW&8%B@$"),
    ("Blocks", " ░▒▓█"), ("Binary", " 01"),
    ("Letters", " iltcjrsvzaoneudpqbgkhmwASDRBMW"), ("Dots", " ·:∴•●"),
];
pub const CUSTOM: &str = "Custom";
type Ramp = [[u8; 3]; 3];
pub const PALETTES: [(&str, Option<Ramp>); 6] = [
    ("From the image", None),
    ("Dusk", Some([[0x5b, 0x3b, 0x8c], [0xff, 0x6b, 0x6b], [0xff, 0xe3, 0xa3]])),
    ("Glacier", Some([[0x1f, 0x5f, 0x8b], [0x5c, 0xc8, 0xd7], [0xf2, 0xff, 0xff]])),
    ("Ember", Some([[0x7a, 0x1f, 0x12], [0xff, 0x7a, 0x2e], [0xff, 0xf0, 0xb8]])),
    ("Phosphor", Some([[0x0b, 0x5a, 0x34], [0x3d, 0xdc, 0x84], [0xdc, 0xff, 0xe6]])),
    ("White", Some([[0x6d, 0x76, 0x80], [0xc3, 0xca, 0xd0], [0xff, 0xff, 0xff]])),
];
pub const EFFECTS: [&str; 6] = ["Waves", "Drift", "Rain", "Sparkle", "Sweep", "Glitch"];
/// Longest side of the image kept with the wallpaper: plenty for 640 columns.
const PHOTO: u32 = 1280;

/// Same names as the settings of the former web page, so its wallpapers still open.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub cols: f32, pub set: String, pub custom: String, pub pal: String,
    pub con: f32, pub lum: f32, pub glow: f32, pub bg: String, pub inv: bool,
    pub fx: usize, pub amt: f32, pub spd: f32, pub fps: f32, pub ratio: String,
    /// Missing from older wallpapers, which must keep their look.
    #[serde(default = "off")] pub oled: bool,
    #[serde(default, alias = "noir")] pub black: f32,
}

fn off() -> bool { false }

impl Default for Settings {
    fn default() -> Self {
        Settings { cols: 400.0, set: SETS[0].0.into(), custom: " .oO@".into(), pal: PALETTES[0].0.into(),
            con: 115.0, lum: 110.0, glow: 0.0, bg: "#000000".into(), inv: false, oled: true, black: 12.0,
            fx: 1, amt: 60.0, spd: 100.0, fps: 15.0, ratio: "screen".into() }
    }
}

#[derive(Clone)]
pub struct Grid {
    pub fixed: bool,
    pub cols: u32,
    pub rows: u32,
    pub chars: Vec<char>,
    pub data: Vec<u8>,
    pub tint: [f32; 3],
}

pub enum Source {
    Image(RgbImage),
    Text(String),
    /// Wallpaper without its original image: only motion and glow can change.
    Ready(Grid),
}

pub fn hex(s: &str) -> [u8; 3] {
    let n = s.strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| u32::from_str_radix(h, 16).ok()).unwrap_or(0);
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}

pub fn read_image(path: &Path) -> Result<RgbImage, String> {
    let im = image::ImageReader::open(path).and_then(|r| r.with_guessed_format()).map_err(|x| x.to_string())?
        .decode().map_err(|_| "This file does not open as an image. Try JPG, PNG or WebP.")?;
    let im = if im.width().max(im.height()) > PHOTO { im.resize(PHOTO, PHOTO, imageops::FilterType::Triangle) } else { im };
    // Transparency becomes black.
    let rgba = im.to_rgba8();
    Ok(RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        image::Rgb([r, g, b].map(|v| (v as u16 * a as u16 / 255) as u8))
    }))
}

fn rank(chars: impl IntoIterator<Item = char>) -> Vec<char> {
    let mut v = vec![' '];
    for c in chars { if v.len() < 250 && !v.contains(&c) { v.push(c) } }
    v.sort_by_cached_key(|&c| gfx::ink(c));
    v
}

fn ramp(p: &Ramp, v: f32) -> [f32; 3] {
    let (i, k) = if v < 0.5 { (0, v * 2.0) } else { (1, v * 2.0 - 1.0) };
    std::array::from_fn(|j| p[i][j] as f32 + (p[i + 1][j] as f32 - p[i][j] as f32) * k)
}

fn text_lines(text: &str) -> Vec<Vec<char>> {
    let mut plain = String::new();
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        // Terminal color codes: ESC [ ... m
        if c == '\x1b' && it.peek() == Some(&'[') { for d in it.by_ref() { if d.is_ascii_alphabetic() { break } } continue }
        if c == '\t' { plain.push_str("    ") } else { plain.push(c) }
    }
    let lines: Vec<Vec<char>> = plain.lines().take(400).map(|l| l.trim_end().chars().take(600).collect()).collect();
    let full = |l: &Vec<char>| !l.is_empty();
    match (lines.iter().position(full), lines.iter().rposition(full)) {
        (Some(a), Some(b)) => lines[a..=b].to_vec(),
        _ => vec![vec![' ']],
    }
}

/// Density of each character, from 0 to 1, and average color of the image below it.
struct Cells { cols: usize, rows: usize, chars: Vec<char>, level: Vec<f32>, color: Option<Vec<[f32; 3]>> }

fn from_text(text: &str, ratio: f32) -> Cells {
    let lines = text_lines(text);
    let w = lines.iter().map(Vec::len).max().unwrap_or(1);
    let cols = (w as f32 * 1.08).max(lines.len() as f32 * 2.0 * ratio * 1.08).max(24.0).ceil() as usize;
    let rows = ((cols as f32 / ratio / 2.0).round() as usize).max(2);
    let chars = rank(lines.iter().flatten().copied());
    let last = (chars.len() - 1).max(1) as f32;
    let (ox, oy) = (cols.saturating_sub(w) / 2, rows.saturating_sub(lines.len()) / 2);
    let mut level = vec![0.0; cols * rows];
    for (y, l) in lines.iter().enumerate().take(rows.saturating_sub(oy)) {
        for (x, c) in l.iter().enumerate().take(cols.saturating_sub(ox)) {
            level[(y + oy) * cols + x + ox] = chars.iter().position(|k| k == c).unwrap_or(0) as f32 / last;
        }
    }
    Cells { cols, rows, chars, level, color: None }
}

fn from_image(im: &RgbImage, s: &Settings, ratio: f32) -> Cells {
    let cols = s.cols.clamp(16.0, 1024.0) as usize;
    let rows = ((cols as f32 / ratio / 2.0).round() as usize).max(2);
    let set = SETS.iter().find(|(n, _)| *n == s.set).map_or(s.custom.as_str(), |(_, c)| c);
    // The image fills the screen, the excess is cropped around the center.
    let (w, h) = (im.width() as f32, im.height() as f32);
    let (cw, ch) = (w.min(h * ratio).max(1.0), h.min(w / ratio).max(1.0));
    let part = imageops::crop_imm(im, ((w - cw) / 2.0) as u32, ((h - ch) / 2.0) as u32, cw as u32, ch as u32).to_image();
    let small = imageops::resize(&part, cols as u32, rows as u32, imageops::FilterType::Triangle);
    let color: Vec<[f32; 3]> = small.pixels().map(|p| p.0.map(f32::from)).collect();
    let raw: Vec<f32> = color.iter().map(|[r, g, b]| (r * 0.3 + g * 0.59 + b * 0.11) / 255.0).collect();
    let mut sorted = raw.clone();
    sorted.sort_by(f32::total_cmp);
    let at = |q: f32| sorted[(sorted.len() as f32 * q) as usize];
    let lo = at(0.02);
    let hi = at(0.985).max(lo + 0.05);
    let mut level = vec![0.0; raw.len()];
    for y in 0..rows {
        for x in 0..cols {
            let (mut sum, mut n) = (0.0, 0.0);
            for v in y.saturating_sub(1)..(y + 2).min(rows) {
                for u in x.saturating_sub(1)..(x + 2).min(cols) { sum += raw[v * cols + u]; n += 1.0 }
            }
            let i = y * cols + x;
            let mut v = (raw[i] + 0.7 * (raw[i] - sum / n) - lo) / (hi - lo);
            if s.inv { v = 1.0 - v }
            let v = ((v - 0.5) * s.con / 100.0 + 0.5).clamp(0.0, 1.0).powf(100.0 / s.lum.max(1.0));
            // Below the threshold the character disappears; above it, the scale starts again from zero.
            let cut = if s.oled { s.black / 100.0 } else { 0.0 };
            level[i] = ((v - cut) / (1.0 - cut)).max(0.0);
        }
    }
    Cells { cols, rows, chars: rank(set.chars()), level, color: Some(color) }
}

pub fn build(src: &Source, s: &Settings, screen: f32) -> Grid {
    let ratio = s.ratio.parse().unwrap_or(screen).clamp(0.2, 8.0);
    let c = match src {
        Source::Ready(g) => return g.clone(),
        Source::Text(t) => from_text(t, ratio),
        Source::Image(im) => from_image(im, s, ratio),
    };
    let chosen = PALETTES.iter().find(|(n, _)| *n == s.pal).and_then(|(_, p)| *p);
    let mut data = Vec::with_capacity(c.level.len() * 4);
    let mut total = [0f32; 3];
    for (i, &v) in c.level.iter().enumerate() {
        let rgb = match (&c.color, chosen) {
            (None, p) => ramp(&p.or(PALETTES[1].1).unwrap_or_default(), (i / c.cols) as f32 / c.rows as f32),
            (Some(_), Some(p)) => ramp(&p, v),
            (Some(px), None) => {
                let p = px[i];
                let (m, g) = (p[0].max(p[1]).max(p[2]).max(1.0), p.iter().sum::<f32>() / 3.0);
                let t = 255.0 * (0.38 + 0.62 * v.max(m / 255.0 * 0.8));
                p.map(|q| (g + (q - g) * 1.25).max(0.0) / m * t)
            }
        }.map(|q| q.clamp(0.0, 255.0));
        for j in 0..3 { total[j] += rgb[j] * v; data.push(rgb[j] as u8) }
        data.push((v * 255.0).round() as u8);
    }
    let max = total.iter().copied().fold(1.0, f32::max);
    let tint = if total.iter().any(|t| *t > 0.0) { total.map(|t| t / max) } else { [1.0; 3] };
    Grid { fixed: matches!(src, Source::Text(_)), cols: c.cols as u32, rows: c.rows as u32, chars: c.chars, data, tint }
}

impl Settings {
    pub fn set_oled(&mut self, on: bool) {
        self.oled = on;
        (self.bg, self.glow) = if on { ("#000000".into(), 0.0) } else { ("#050a12".into(), 45.0) };
        if on && self.black == 0.0 { self.black = 12.0 }
    }
}

/// Estimated share of fully black pixels, so off on an OLED screen, animation aside.
pub fn dark_share(g: &Grid, s: &Settings) -> f32 {
    if s.bg != "#000000" { return 0.0 }
    let lit: Vec<f32> = g.chars.iter().map(|&c| gfx::lit(c)).collect();
    let last = (g.chars.len() - 1) as f32;
    let on: f32 = g.data.chunks(4).map(|p| match p[3] {
        0 => 0.0,
        _ if s.glow > 0.0 => 1.0,
        a => lit[(a as f32 / 255.0 * last).round() as usize],
    }).sum();
    1.0 - on / (g.cols * g.rows) as f32
}

pub fn to_wall(g: &Grid, s: &Settings) -> Wall {
    Wall { fixed: g.fixed, cols: g.cols, rows: g.rows, chars: g.chars.clone(), data: g.data.clone(), tint: g.tint,
        bg: hex(&s.bg).map(|v| v as f32 / 255.0), fx: s.fx as f32, amt: s.amt / 100.0, glow: s.glow / 100.0, spd: s.spd / 100.0, fps: s.fps }
}

/// The characters alone, without their colors.
pub fn to_text(g: &Grid) -> String {
    let last = (g.chars.len() - 1) as f32;
    g.data.chunks(g.cols as usize * 4).map(|row| {
        let l: String = row.chunks(4).map(|p| g.chars[(p[3] as f32 / 255.0 * last).round() as usize]).collect();
        l.trim_end().to_string() + "\n"
    }).collect()
}

pub struct Project { pub source: Source, pub settings: Settings, pub grid: Grid }

/// Names used up to 0.1.0, still present in saved wallpapers.
fn english(name: &str) -> &str {
    const NAMES: [(&str, &str); 12] = [
        ("Classique", "Classic"), ("Détaillé", "Detailed"), ("Blocs", "Blocks"), ("Binaire", "Binary"), ("Lettres", "Letters"), ("Points", "Dots"),
        ("Les miens", CUSTOM), ("Celles de l’image", "From the image"), ("Crépuscule", "Dusk"), ("Braise", "Ember"), ("Phosphore", "Phosphor"), ("Blanc", "White"),
    ];
    NAMES.iter().find(|(old, _)| *old == name).map_or(name, |(_, new)| new)
}

/// Reopens a wallpaper with its settings if it has them, otherwise with its grid alone.
pub fn parse(text: &str) -> Result<Project, String> {
    let w = wall::parse(text)?;
    let edition: Option<Value> = match text.split_once(r#"id="edition">"#) {
        Some((_, r)) => r.split_once("</script>").and_then(|(j, _)| serde_json::from_str(j).ok()),
        None => serde_json::from_str::<Value>(text).ok().and_then(|mut v| v.get_mut("edition").map(Value::take)),
    };
    let grid = Grid { fixed: w.fixed, cols: w.cols, rows: w.rows, chars: w.chars, data: w.data, tint: w.tint };
    let mut settings: Settings = edition.as_ref().and_then(|e| serde_json::from_value(e["S"].clone()).ok()).unwrap_or_default();
    (settings.set, settings.pal) = (english(&settings.set).into(), english(&settings.pal).into());
    if settings.ratio == "ecran" { settings.ratio = "screen".into() }
    let [r, g, b] = w.bg.map(|v| (v * 255.0).round() as u8);
    settings.bg = format!("#{r:02x}{g:02x}{b:02x}");
    (settings.fx, settings.amt, settings.glow, settings.spd, settings.fps) = (w.fx as usize, (w.amt * 100.0).round(), (w.glow * 100.0).round(), (w.spd * 100.0).round(), w.fps);
    let field = |k: &str| edition.as_ref().and_then(|e| e[k].as_str()).filter(|t| !t.trim().is_empty());
    let photo = field("photo").and_then(|p| p.split_once("base64,")).and_then(|(_, d)| STANDARD.decode(d).ok())
        .and_then(|d| image::load_from_memory(&d).ok()).map(|i| i.to_rgb8());
    let source = match (field("text"), photo) {
        (Some(t), _) => Source::Text(t.into()),
        (None, Some(p)) => Source::Image(p),
        _ => Source::Ready(grid.clone()),
    };
    Ok(Project { source, settings, grid })
}

pub fn serialize(p: &Project) -> Result<String, String> {
    let (g, s) = (&p.grid, &p.settings);
    let (mut text, mut photo) = ("", String::new());
    match &p.source {
        Source::Text(t) => text = t,
        Source::Image(im) => {
            let mut jpg = Vec::new();
            im.write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 90)).map_err(|x| x.to_string())?;
            photo = format!("data:image/jpeg;base64,{}", STANDARD.encode(jpg));
        }
        Source::Ready(_) => {}
    }
    Ok(json!({
        "fixed": g.fixed, "cols": g.cols, "rows": g.rows, "chars": g.chars.iter().collect::<String>(), "data": STANDARD.encode(&g.data), "tint": g.tint,
        "fx": s.fx, "amt": s.amt / 100.0, "glow": s.glow / 100.0, "bg": s.bg, "spd": s.spd / 100.0, "fps": s.fps,
        "edition": { "S": s, "text": text, "photo": photo },
    }).to_string())
}

pub const EXAMPLES: [(&str, &[u8]); 3] = [
    ("Jellyfish", include_bytes!("../assets/examples/jellyfish.jpg")),
    ("Planet", include_bytes!("../assets/examples/planet.jpg")),
    ("Coast", include_bytes!("../assets/examples/coast.jpg")),
];

/// One of the built-in wallpapers. The first one is the default.
pub fn example(i: usize, screen: f32) -> Result<Project, String> {
    let source = Source::Image(image::load_from_memory(EXAMPLES[i].1).map_err(|x| x.to_string())?.to_rgb8());
    let settings = Settings::default();
    let grid = build(&source, &settings, screen);
    Ok(Project { source, settings, grid })
}

pub fn list() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = control::library().and_then(|d| std::fs::read_dir(d).map_err(|x| x.to_string())).into_iter().flatten()
        .flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "awall" || e == "html")).collect();
    v.sort();
    v
}

pub fn stem(p: &Path) -> String { p.file_stem().unwrap_or_default().to_string_lossy().into_owned() }

fn clean(name: &str) -> String {
    let s: String = name.chars().map(|c| if c == '/' || c.is_control() { ' ' } else { c }).collect();
    let s: String = s.trim_start_matches(|c: char| c == '.' || c.is_whitespace()).chars().take(50).collect();
    if s.trim().is_empty() { "Untitled".into() } else { s.trim().into() }
}

/// Writes to the library, never overwriting a wallpaper other than the one that was open.
pub fn save(p: &Project, name: &str, opened: Option<&Path>) -> Result<PathBuf, String> {
    let dir = control::library()?;
    std::fs::create_dir_all(&dir).map_err(|x| x.to_string())?;
    let name = clean(name);
    let taken = |n: &str| ["awall", "html"].iter().map(|e| dir.join(format!("{n}.{e}"))).any(|f| f.exists() && !(Some(f.as_path()) == opened && f.extension().is_some_and(|e| e == "awall")));
    let free = std::iter::once(name.clone()).chain((2..).map(|i| format!("{name} {i}"))).find(|n| !taken(n)).unwrap_or(name);
    let (path, tmp) = (dir.join(format!("{free}.awall")), dir.join(".writing"));
    std::fs::write(&tmp, serialize(p)?).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|x| format!("Could not save: {x}"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn photo() -> RgbImage { RgbImage::from_fn(320, 180, |x, y| image::Rgb([(x * 255 / 319) as u8, (y * 255 / 179) as u8, 90])) }

    #[test] fn image_to_grid() {
        let g = build(&Source::Image(photo()), &Settings::default(), 32.0 / 9.0);
        assert_eq!((g.cols, g.rows, g.data.len()), (400, 56, 400 * 56 * 4));
        assert_eq!(g.chars.first(), Some(&' '));
        assert!(g.data[3] < g.data[g.data.len() - 1], "the bright corner must be denser than the dark one");
    }

    #[test] fn text_keeps_its_letters() {
        let g = build(&Source::Text("\n\x1b[31mab\x1b[0m\n c\n\n".into()), &Settings::default(), 1.7778);
        assert!(g.fixed);
        let t = to_text(&g);
        assert_eq!(t.split_whitespace().collect::<Vec<_>>(), ["ab", "c"]);
    }

    #[test] fn file_round_trip() {
        let settings = Settings { fx: 3, cols: 120.0, pal: "Glacier".into(), ..Default::default() };
        let source = Source::Image(photo());
        let grid = build(&source, &settings, 1.6);
        let p = parse(&serialize(&Project { source, settings: settings.clone(), grid: grid.clone() }).unwrap()).unwrap();
        assert!(matches!(p.source, Source::Image(_)));
        assert!(p.settings == settings && p.grid.data == grid.data);
    }

    #[test] fn oled_turns_blacks_off() {
        let src = Source::Image(photo());
        let normal = build(&src, &Settings { oled: false, ..Default::default() }, 1.6);
        let s = Settings { black: 30.0, ..Default::default() };
        let oled = build(&src, &s, 1.6);
        let black = |g: &Grid| g.data.chunks(4).filter(|p| p[3] == 0).count();
        assert!(black(&oled) > black(&normal));
        assert!(dark_share(&oled, &s) > dark_share(&oled, &Settings { glow: 40.0, ..s.clone() }));
        let old: Settings = serde_json::from_str(r##"{"bg":"#050a12"}"##).unwrap();
        assert!(!old.oled && old.black == 0.0);
    }

    #[test] fn opens_files_with_french_names() {
        let source = Source::Image(photo());
        let settings = Settings { set: "Blocks".into(), pal: "Ember".into(), black: 30.0, ..Default::default() };
        let grid = build(&source, &settings, 1.6);
        let new = serialize(&Project { source, settings: settings.clone(), grid }).unwrap();
        let old = new.replace("\"Blocks\"", "\"Blocs\"").replace("\"Ember\"", "\"Braise\"").replace("\"black\"", "\"noir\"").replace("\"screen\"", "\"ecran\"").replace("\"fixed\"", "\"fixe\"");
        assert_ne!(old, new);
        assert!(parse(&old).unwrap().settings == settings);
    }

    #[test] fn file_names() {
        for (a, b) in [("../../x", "x"), ("  ", "Untitled"), ("a/b", "a b")] { assert!(!clean(a).contains('/')); if a != "../../x" { assert_eq!(clean(a), b) } }
    }
}
