//! OpenGL ES 2 rendering in two passes: the animation is computed once per
//! character into a small texture, then the screen only reads it.
use std::sync::Arc;

use crate::wall::Wall;
use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};
use glow::HasContext;

const FONT: &[u8] = include_bytes!("../assets/DejaVuSansMono-Bold.ttf");
const VERT: &str = "attribute vec2 p;void main(){gl_Position=vec4(p,0.,1.);}";
const CELL: &str = include_str!("../assets/cell.frag");
const DRAW: &str = include_str!("../assets/wall.frag");

/// Texture units: source grid, atlas, animated grid.
const GRID: u32 = 0;
const ATLAS: u32 = 1;
const ANIM: u32 = 2;
/// Fine colors, displacement of the image, ink of each character.
const FINE: u32 = 3;
const MOVE: u32 = 4;
const INK: u32 = 5;

pub struct Gfx {
    gl: Arc<glow::Context>,
    vao: Option<glow::VertexArray>,
    tri: glow::Buffer,
    tex: [glow::Texture; 6],
    /// Format of a one-channel texture: (internal, data).
    mono: (u32, u32),
    cell: glow::Program,
    draw: glow::Program,
    time: Option<glow::UniformLocation>,
    moving: Option<glow::UniformLocation>,
    fbo: glow::Framebuffer,
    detail: bool,
    cols: u32,
    rows: u32,
    chars: Vec<char>,
    area: [u32; 4],
}

impl Gfx {
    pub fn new(gl: Arc<glow::Context>, w: Wall) -> Result<Self, String> {
        unsafe {
            let cell = program(&gl, CELL)?;
            let draw = program(&gl, DRAW)?;
            let es = gl.version().is_embedded;
            let vao = if es { None } else { Some(gl.create_vertex_array()?) };
            let mono = if es { (glow::LUMINANCE, glow::LUMINANCE) } else { (glow::R8, glow::RED) };
            gl.disable(glow::DITHER);
            let tri = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(tri));
            let pts: Vec<u8> = [-1f32, -1., 3., -1., -1., 3.].iter().flat_map(|v| v.to_ne_bytes()).collect();
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &pts, glow::STATIC_DRAW);

            let tex = [gl.create_texture()?, gl.create_texture()?, gl.create_texture()?, gl.create_texture()?, gl.create_texture()?, gl.create_texture()?];
            let anim = Some(tex[ANIM as usize]);
            for (unit, filter) in [(GRID, glow::LINEAR), (ATLAS, glow::LINEAR), (FINE, glow::LINEAR), (MOVE, glow::LINEAR), (INK, glow::NEAREST), (ANIM, glow::NEAREST)] {
                gl.active_texture(glow::TEXTURE0 + unit);
                gl.bind_texture(glow::TEXTURE_2D, Some(tex[unit as usize]));
                for (k, v) in [(glow::TEXTURE_MIN_FILTER, filter), (glow::TEXTURE_MAG_FILTER, filter),
                    (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
                }
            }
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA as i32, 1, 1, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
            let fbo = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, anim, 0);
            if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE { return Err("animation texture refused by the GPU".into()) }

            let time = gl.get_uniform_location(cell, "t");
            let moving = gl.get_uniform_location(cell, "move");
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            let mut g = Gfx { gl, vao, tri, tex, mono, cell, draw, time, moving, fbo, detail: false, cols: 0, rows: 0, chars: vec![], area: [0; 4] };
            g.load(w)?;
            Ok(g)
        }
    }

    /// Restores all the GL state used here: the application shares its context with the interface.
    fn bind(&self) {
        let gl = &self.gl;
        unsafe {
            if self.vao.is_some() { gl.bind_vertex_array(self.vao) }
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.tri));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 0, 0);
            for (unit, t) in self.tex.iter().enumerate() {
                gl.active_texture(glow::TEXTURE0 + unit as u32);
                gl.bind_texture(glow::TEXTURE_2D, Some(*t));
            }
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.disable(glow::BLEND);
            gl.disable(glow::SCISSOR_TEST);
        }
    }

    /// Replaces the wallpaper shown, recreating nothing but the texture contents.
    pub fn load(&mut self, w: Wall) -> Result<(), String> {
        self.bind();
        let gl = &self.gl;
        unsafe {
            let max = gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE) as u32;
            if w.cols > max || w.rows > max { return Err("grid too large for this GPU".into()) }
            for (unit, px) in [(GRID, Some(&w.data[..])), (ANIM, None), (MOVE, None)] {
                gl.active_texture(glow::TEXTURE0 + unit);
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA as i32, w.cols as i32, w.rows as i32, 0,
                    glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(px));
            }
            if let Some(f) = w.fine.as_ref().filter(|f| f.width() <= max && f.height() <= max) {
                gl.active_texture(glow::TEXTURE0 + FINE);
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGB as i32, f.width() as i32, f.height() as i32, 0,
                    glow::RGB, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(f.as_raw())));
                let mut light = [0u8; 256];
                for (l, v) in light.iter_mut().zip(brightness(&w.chars)) { *l = (v * 255.0) as u8 }
                gl.active_texture(glow::TEXTURE0 + INK);
                gl.tex_image_2d(glow::TEXTURE_2D, 0, self.mono.0 as i32, 256, 1, 0, self.mono.1, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&light)));
                self.detail = true;
            } else { self.detail = false }
            // Largest displacement of each motion, in cells, so that 8 bits are enough to store it.
            let k = w.cols as f32 / 200.0;
            let range = match w.fx as u32 { 0 => 5.0 * w.amt * k, 1 => 4.2 * w.amt * k, _ => 18.0 * k }.max(0.01);
            let split = if w.fx as u32 == 5 { w.amt * k } else { 0.0 };
            for prog in [self.cell, self.draw] {
                gl.use_program(Some(prog));
                let u = |n: &str| gl.get_uniform_location(prog, n);
                for (n, v) in [("G", GRID), ("A", ATLAS), ("C", ANIM), ("F", FINE), ("M", MOVE), ("K", INK)] { gl.uniform_1_i32(u(n).as_ref(), v as i32) }
                for (n, v) in [("n", w.chars.len() as f32), ("fx", w.fx), ("amt", w.amt), ("glow", w.glow), ("still", w.fixed as u8 as f32), ("detail", self.detail as u8 as f32), ("range", range), ("split", split)] {
                    gl.uniform_1_f32(u(n).as_ref(), v);
                }
                gl.uniform_2_f32(u("grid").as_ref(), w.cols as f32, w.rows as f32);
                gl.uniform_3_f32_slice(u("bg").as_ref(), &w.bg);
                gl.uniform_3_f32_slice(u("tint").as_ref(), &w.tint);
            }
        }
        (self.cols, self.rows, self.chars, self.area) = (w.cols, w.rows, w.chars, [0; 4]);
        Ok(())
    }

    /// True if the driver reset the GPU: nothing will show with this context any more.
    pub fn lost(&self) -> bool {
        const CONTEXT_LOST: u32 = 0x0507;
        unsafe { self.gl.get_error() == CONTEXT_LOST }
    }

    pub fn renderer(&self) -> String { unsafe { self.gl.get_parameter_string(glow::RENDERER) } }

    fn resize(&mut self, [x, y, w, h]: [u32; 4]) {
        self.area = [x, y, w, h];
        let (wf, hf, cols, rows) = (w as f32, h as f32, self.cols as f32, self.rows as f32);
        // The grid covers the whole screen, a cell is twice as tall as it is wide.
        let cw = (wf / cols).max(hf / (2.0 * rows));
        let aw = (cw.ceil() as usize).clamp(2, 128);
        let px = atlas(&self.chars, aw);
        let gl = &self.gl;
        unsafe {
            gl.use_program(Some(self.draw));
            let u = |n: &str, x: f32, y: f32| gl.uniform_2_f32(gl.get_uniform_location(self.draw, n).as_ref(), x, y);
            // gl_FragCoord starts at the corner of the window, not of the area drawn.
            u("res", wf, hf + y as f32);
            u("cell", cw, cw * 2.0);
            u("off", x as f32 + (wf - cw * cols) / 2.0, (hf - cw * 2.0 * rows) / 2.0);
            gl.active_texture(glow::TEXTURE0 + ATLAS);
            gl.tex_image_2d(glow::TEXTURE_2D, 0, self.mono.0 as i32, aw as i32 * 16, aw as i32 * 32, 0,
                self.mono.1, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&px)));
        }
    }

    pub fn draw(&mut self, w: u32, h: u32, t: f32) { self.draw_in([0, 0, w, h], t) }

    /// Draws in a part of the window: left, bottom, width, height.
    pub fn draw_in(&mut self, area: [u32; 4], t: f32) {
        self.bind();
        if self.area != area { self.resize(area) }
        let [x, y, w, h] = area.map(|v| v as i32);
        unsafe {
            let gl = &self.gl;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.viewport(0, 0, self.cols as i32, self.rows as i32);
            gl.use_program(Some(self.cell));
            gl.uniform_1_f32(self.time.as_ref(), t);
            for (unit, on) in [(MOVE, 1.0), (ANIM, 0.0)] {
                if unit == MOVE && !self.detail { continue }
                gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(self.tex[unit as usize]), 0);
                gl.uniform_1_f32(self.moving.as_ref(), on);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.viewport(x, y, w, h);
            gl.use_program(Some(self.draw));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            if self.vao.is_some() { gl.bind_vertex_array(None) }
        }
    }

    pub fn capture(&self, path: &str, w: u32, h: u32) -> std::io::Result<()> {
        let mut px = vec![0u8; (w * h * 4) as usize];
        unsafe { self.gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px))) };
        let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
        for row in px.chunks(w as usize * 4).rev() { for p in row.chunks(4) { out.extend(&p[..3]) } }
        std::fs::write(path, out)
    }
}

/// The shaders are written for OpenGL ES 2 and WebGL; OpenGL 3.3 (macOS) renames a few words.
fn dialect(src: &str, es: bool) -> String {
    if es { return src.into() }
    format!("#version 330 core\n{}{}", if src.contains("gl_FragColor") { "out vec4 pixel;\n" } else { "" },
        src.replace("gl_FragColor", "pixel").replace("texture2D", "texture").replace("attribute", "in"))
}

fn program(gl: &glow::Context, frag: &str) -> Result<glow::Program, String> {
    let es = gl.version().is_embedded;
    unsafe {
        let prog = gl.create_program()?;
        for (kind, src) in [(glow::VERTEX_SHADER, VERT), (glow::FRAGMENT_SHADER, frag)] {
            let s = gl.create_shader(kind)?;
            gl.shader_source(s, &dialect(src, es));
            gl.compile_shader(s);
            if !gl.get_shader_compile_status(s) { return Err(gl.get_shader_info_log(s)) }
            gl.attach_shader(prog, s);
            gl.delete_shader(s);
        }
        gl.bind_attrib_location(prog, 0, "p");
        gl.link_program(prog);
        if !gl.get_program_link_status(prog) { return Err(gl.get_program_info_log(prog)) }
        Ok(prog)
    }
}

/// Amount of ink of each character, to sort them from lightest to densest.
pub fn ink(c: char) -> u32 {
    const W: usize = 20;
    let px = atlas(&[c], W);
    (0..W * 2).flat_map(|y| &px[y * W * 16..][..W]).map(|&v| v as u32).sum()
}

/// How bright each character looks on black, relative to the densest one.
pub fn brightness(chars: &[char]) -> Vec<f32> {
    let ink: Vec<f32> = chars.iter().map(|&c| ink(c) as f32).collect();
    let max = ink.iter().copied().fold(1.0, f32::max);
    ink.iter().map(|v| (v / max).powf(1.0 / 2.2)).collect()
}

/// Share of pixels lit by a character, at the size it has on a wide screen.
pub fn lit(c: char) -> f32 {
    const W: usize = 13;
    let px = atlas(&[c], W);
    (0..W * 2).flat_map(|y| &px[y * W * 16..][..W]).filter(|v| **v > 0).count() as f32 / (W * W * 2) as f32
}

/// 16 x 16 slots, drawn at the real cell size to stay sharp.
fn atlas(chars: &[char], aw: usize) -> Vec<u8> {
    let (ah, stride) = (aw * 2, aw * 16);
    let mut px = vec![0u8; stride * ah * 16];
    let font = FontRef::try_from_slice(FONT).expect("built-in font");
    // PxScale counts ascent + descent, not the em: convert.
    let em = aw as f32 / 0.602;
    let scale = PxScale::from(em * font.height_unscaled() / font.units_per_em().unwrap_or(2048.0));
    let sf = font.as_scaled(scale);
    let base = ah as f32 / 2.0 + (sf.ascent() + sf.descent()) / 2.0;
    for (i, &c) in chars.iter().enumerate() {
        let (x0, y0) = (i % 16 * aw, i / 16 * ah);
        if let Some(q) = "░▒▓█".chars().position(|b| b == c) {
            for y in y0..y0 + ah { px[y * stride + x0..][..aw].fill(((q + 1) * 255 / 4) as u8) }
            continue;
        }
        let id = font.glyph_id(c);
        let g = id.with_scale_and_position(scale, point((aw as f32 - sf.h_advance(id)) / 2.0, base));
        if let Some(o) = font.outline_glyph(g) {
            let b = o.px_bounds();
            o.draw(|x, y, v| {
                let (x, y) = (x as i32 + b.min.x as i32, y as i32 + b.min.y as i32);
                if x >= 0 && y >= 0 && (x as usize) < aw && (y as usize) < ah {
                    px[(y0 + y as usize) * stride + x0 + x as usize] = (v.min(1.0) * 255.0) as u8;
                }
            });
        }
    }
    px
}
