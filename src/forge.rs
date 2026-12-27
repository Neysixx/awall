//! Makes a wallpaper: image or pasted ASCII to animated grid, and the library files.
use std::path::{Path, PathBuf};
use std::sync::Arc;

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
/// Longest side of the image kept with the wallpaper, and of its fine colors.
const PHOTO: u32 = 2560;
/// Lights the gaps between characters. It follows the image, so black areas stay off.
const GLOW: f32 = 45.0;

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
            con: 115.0, lum: 110.0, glow: GLOW, bg: "#000000".into(), inv: false, oled: true, black: 12.0,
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
    pub fine: Option<Arc<RgbImage>>,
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
struct Cells { cols: usize, rows: usize, chars: Vec<char>, level: Vec<f32>, color: Option<Vec<[f32; 3]>>, fine: Option<Fine> }

/// The image at its own resolution, with the brightness each pixel must have.
struct Fine { image: RgbImage, light: Vec<f32> }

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
    Cells { cols, rows, chars, level, color: None, fine: None }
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
    let raw: Vec<f32> = color.iter().map(|c| luma(*c) / 255.0).collect();
    let mut sorted = raw.clone();
    sorted.sort_by(f32::total_cmp);
    let at = |q: f32| sorted[(sorted.len() as f32 * q) as usize];
    let lo = at(0.02);
    let hi = at(0.985).max(lo + 0.05);
    // Below the threshold the character disappears; just above it, brightness is soon back to normal.
    let cut = if s.oled { s.black / 100.0 } else { 0.0 };
    let tone = |v: f32| {
        let v = (v - lo) / (hi - lo);
        let v = if s.inv { 1.0 - v } else { v };
        let v = ((v - 0.5) * s.con / 100.0 + 0.5).clamp(0.0, 1.0).powf(100.0 / s.lum.max(1.0));
        if cut > 0.0 { v * ((v - cut) / 0.1).clamp(0.0, 1.0) } else { v }
    };
    let chars = rank(set.chars());
    let bright = gfx::brightness(&chars);
    let mut level = vec![0.0; raw.len()];
    let mut around = vec![0.0; raw.len()];
    for y in 0..rows {
        for x in 0..cols {
            let (mut sum, mut n) = (0.0, 0.0);
            for v in y.saturating_sub(1)..(y + 2).min(rows) {
                for u in x.saturating_sub(1)..(x + 2).min(cols) { sum += raw[v * cols + u]; n += 1.0 }
            }
            let i = y * cols + x;
            around[i] = sum / n;
            level[i] = position(&bright, tone(raw[i] + 0.7 * (raw[i] - around[i])));
        }
    }
    let (fw, fh) = part.dimensions();
    let steps: Vec<f32> = (0..=1024).map(|i| tone(i as f32 / 512.0 - 0.5)).collect();
    let light = part.enumerate_pixels().map(|(x, y, p)| {
        let v = luma(p.0.map(f32::from)) / 255.0;
        let near = smooth(&around, cols, rows, (x as f32 + 0.5) / fw as f32, (y as f32 + 0.5) / fh as f32);
        steps[((v + 0.7 * (v - near) + 0.5) * 512.0).clamp(0.0, 1024.0) as usize]
    }).collect();
    Cells { cols, rows, chars, level, color: Some(color), fine: Some(Fine { image: part, light }) }
}

fn luma([r, g, b]: [f32; 3]) -> f32 { r * 0.3 + g * 0.59 + b * 0.11 }

/// Where to look in a character set, from 0 to 1, for the first character bright enough.
/// Its color is then dimmed to the exact brightness.
fn position(bright: &[f32], v: f32) -> f32 {
    if v <= 0.0 { return 0.0 }
    let i = bright.partition_point(|b| *b < v).clamp(1, bright.len() - 1);
    i as f32 / (bright.len() - 1) as f32
}

/// Bilinear reading of a grid, at a place given from 0 to 1.
fn smooth(grid: &[f32], cols: usize, rows: usize, x: f32, y: f32) -> f32 {
    let (x, y) = ((x * cols as f32 - 0.5).clamp(0.0, cols as f32 - 1.0), (y * rows as f32 - 0.5).clamp(0.0, rows as f32 - 1.0));
    let (i, j, u, v) = (x as usize, y as usize, x.fract(), y.fract());
    let (i2, j2) = ((i + 1).min(cols - 1), (j + 1).min(rows - 1));
    let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
    mix(mix(grid[j * cols + i], grid[j * cols + i2], u), mix(grid[j2 * cols + i], grid[j2 * cols + i2], u), v)
}

fn paint(f: Fine, chosen: Option<Ramp>) -> RgbImage {
    let mut image = f.image;
    for (p, v) in image.pixels_mut().zip(f.light) {
        let rgb = match chosen {
            Some(r) => ramp(&r, v).map(|q| q * v.sqrt()),
            None => {
                let c = p.0.map(f32::from);
                let g = luma(c).max(1.0);
                c.map(|q| (g + (q - g) * 1.25).max(0.0) / g * v * 255.0)
            }
        };
        // Dims a color that is too bright instead of clipping it, which would change its hue.
        let over = rgb.iter().copied().fold(255.0, f32::max) / 255.0;
        p.0 = rgb.map(|q| (q / over) as u8);
    }
    image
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
    let fine = c.fine.map(|f| Arc::new(paint(f, chosen)));
    Grid { fine, fixed: matches!(src, Source::Text(_)), cols: c.cols as u32, rows: c.rows as u32, chars: c.chars, data, tint }
}

impl Settings {
    pub fn set_oled(&mut self, on: bool) {
        self.oled = on;
        self.bg = if on { "#000000" } else { "#050a12" }.into();
        // Up to 0.3.1 the OLED mode removed the glow, which made wallpapers very dark.
        if self.glow == 0.0 { self.glow = GLOW }
        if on && self.black == 0.0 { self.black = 12.0 }
    }
}

/// Estimated share of fully black pixels, so off on an OLED screen, animation aside.
pub fn dark_share(g: &Grid, s: &Settings) -> f32 {
    if s.bg != "#000000" { return 0.0 }
    if let Some(f) = g.fine.as_ref().filter(|_| s.glow > 0.0) {
        return f.pixels().filter(|p| p.0 == [0; 3]).count() as f32 / (f.width() * f.height()) as f32;
    }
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
    Wall { fine: g.fine.clone(), fixed: g.fixed, cols: g.cols, rows: g.rows, chars: g.chars.clone(), data: g.data.clone(), tint: g.tint,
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
    let grid = Grid { fine: w.fine, fixed: w.fixed, cols: w.cols, rows: w.rows, chars: w.chars, data: w.data, tint: w.tint };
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

fn jpeg(im: &RgbImage) -> Result<String, String> {
    let mut jpg = Vec::new();
    im.write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 90)).map_err(|x| x.to_string())?;
    Ok(STANDARD.encode(jpg))
}

pub fn serialize(p: &Project) -> Result<String, String> {
    let (g, s) = (&p.grid, &p.settings);
    let (mut text, mut photo) = ("", String::new());
    match &p.source {
        Source::Text(t) => text = t,
        Source::Image(im) => {
            photo = format!("data:image/jpeg;base64,{}", jpeg(im)?);
        }
        Source::Ready(_) => {}
    }
    Ok(json!({
        "fixed": g.fixed, "cols": g.cols, "rows": g.rows, "chars": g.chars.iter().collect::<String>(), "data": STANDARD.encode(&g.data), "tint": g.tint,
        "fx": s.fx, "amt": s.amt / 100.0, "glow": s.glow / 100.0, "bg": s.bg, "spd": s.spd / 100.0, "fps": s.fps, "fine": g.fine.as_deref().map(jpeg).transpose()?,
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

    #[test] fn oled_keeps_bright_colors() {
        let src = Source::Image(photo());
        let mut s = Settings::default();
        let fine = |s: &Settings| build(&src, s, 1.6).fine.unwrap();
        let oled = fine(&s);
        s.set_oled(false);
        let normal = fine(&s);
        let bright = |p: &image::Rgb<u8>| luma(p.0.map(f32::from)) > 0.25 * 255.0;
        assert!(normal.pixels().any(bright));
        assert!(normal.pixels().zip(oled.pixels()).all(|(n, o)| !bright(n) || n == o));
        s.glow = 0.0;
        s.set_oled(true);
        assert!(s.glow > 0.0 && s.bg == "#000000");
    }
    #[test] fn oled_turns_blacks_off() {
        let src = Source::Image(photo());
        let normal = build(&src, &Settings { oled: false, ..Default::default() }, 1.6);
        let s = Settings { black: 30.0, ..Default::default() };
        let oled = build(&src, &s, 1.6);
        let black = |g: &Grid| g.data.chunks(4).filter(|p| p[3] == 0).count();
        assert!(black(&oled) > black(&normal));
        assert!(dark_share(&oled, &Settings { glow: 0.0, ..s.clone() }) > dark_share(&oled, &s));
        let old: Settings = serde_json::from_str(r##"{"bg":"#050a12"}"##).unwrap();
        assert!(!old.oled && old.black == 0.0);
    }

    #[test] fn fine_colors_follow_the_image() {
        let g = build(&Source::Image(photo()), &Settings { ratio: "1.7778".into(), black: 20.0, ..Default::default() }, 1.0);
        let f = g.fine.clone().unwrap();
        assert!(f.width() > 300, "finer than the characters");
        assert_eq!(f.get_pixel(0, 0).0, [0; 3], "below the threshold, pixels are off");
        assert!(luma(f.get_pixel(f.width() - 1, f.height() - 1).0.map(f32::from)) > 200.0);
        assert!(build(&Source::Text("ab".into()), &Settings::default(), 1.0).fine.is_none());
    }

    #[test] fn picks_the_first_character_bright_enough() {
        let bright = [0.0, 0.3, 0.6, 1.0];
        for (v, i) in [(0.0, 0.0), (0.1, 1.0), (0.3, 1.0), (0.31, 2.0), (1.0, 3.0)] { assert_eq!(position(&bright, v), i / 3.0) }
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
