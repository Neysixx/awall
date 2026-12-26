//! Reads a wallpaper: the HTML exported by the former web page, or its JSON alone.
use std::path::Path;
use std::sync::Arc;

use base64::Engine;
use image::RgbImage;
use serde::Deserialize;

#[derive(Deserialize)]
struct Raw {
    #[serde(default, alias = "fixe")] fixed: bool,
    cols: u32, rows: u32, chars: String, data: String, tint: [f32; 3],
    fx: f32, amt: f32, glow: f32, bg: String, spd: f32, fps: f32,
    #[serde(default)] fine: Option<String>,
}

pub struct Wall {
    pub fixed: bool,
    pub cols: u32,
    pub rows: u32,
    pub chars: Vec<char>,
    /// RGBA: color, then rank of the character in `chars`.
    pub data: Vec<u8>,
    pub tint: [f32; 3],
    pub bg: [f32; 3],
    pub fx: f32,
    pub amt: f32,
    pub glow: f32,
    pub spd: f32,
    pub fps: f32,
    /// Colors finer than the characters. Missing from pasted ASCII and from files up to 0.2.0.
    pub fine: Option<Arc<RgbImage>>,
}

/// JPEG leaves faint noise in black areas, which would light OLED pixels.
fn decode_fine(jpeg: &str) -> Result<Arc<RgbImage>, String> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(jpeg).map_err(|e| e.to_string())?;
    let mut image = image::load_from_memory(&bytes).map_err(|e| e.to_string())?.to_rgb8();
    for p in image.pixels_mut() { if p.0.iter().all(|v| *v < 6) { p.0 = [0; 3] } }
    Ok(Arc::new(image))
}

pub fn load(path: &Path) -> Result<Wall, String> {
    std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|s| parse(&s)).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn parse(s: &str) -> Result<Wall, String> {
    let json = match s.rfind("const D={") { Some(i) => &s[i + 8..], None => s };
    let r = serde_json::Deserializer::from_str(json).into_iter::<Raw>().next()
        .ok_or("empty file")?.map_err(|e| format!("this is not an awall wallpaper ({e})"))?;
    let data = base64::engine::general_purpose::STANDARD.decode(&r.data).map_err(|e| e.to_string())?;
    let chars: Vec<char> = r.chars.chars().collect();
    if r.cols == 0 || r.rows == 0 || r.cols > 4096 || r.rows > 4096 || data.len() != (r.cols * r.rows * 4) as usize {
        return Err("inconsistent grid size".into());
    }
    if chars.is_empty() || chars.len() > 256 { return Err("invalid character set".into()) }
    let hex = r.bg.strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| u32::from_str_radix(h, 16).ok()).ok_or("invalid background color")?;
    let ch = |n: u32| ((hex >> n) & 255) as f32 / 255.0;
    let fine = r.fine.as_deref().map(decode_fine).transpose()?;
    Ok(Wall { fine, fixed: r.fixed, cols: r.cols, rows: r.rows, chars, data, tint: r.tint, bg: [ch(16), ch(8), ch(0)],
        fx: r.fx, amt: r.amt, glow: r.glow, spd: r.spd, fps: r.fps })
}

#[cfg(test)]
mod tests {
    use super::*;
    const J: &str = r##"{"cols":1,"rows":1,"chars":" @","data":"AQIDBA==","tint":[1,1,1],"fx":0,"amt":1,"glow":0,"bg":"#ff0080","spd":1,"fps":15}"##;
    #[test] fn html_and_json() {
        for s in [J.to_string(), format!("<script>const D={{}};\nconst D={J};\nx()</script>")] {
            let w = parse(&s).unwrap();
            assert_eq!((w.data, w.chars.len(), w.bg[0]), (vec![1, 2, 3, 4], 2, 1.0));
        }
    }
    #[test] fn rejects_bad_files() {
        for s in ["", "<html></html>", &J.replace("\"cols\":1", "\"cols\":2"), &J.replace("#ff0080", "red")] { assert!(parse(s).is_err()) }
    }
}
