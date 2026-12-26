//! Rendu OpenGL ES 2 en deux passes : l'animation est calculée une fois par
//! caractère dans une petite texture, puis l'écran ne fait que la lire.
use std::sync::Arc;

use crate::wall::Wall;
use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};
use glow::HasContext;

const FONT: &[u8] = include_bytes!("../assets/DejaVuSansMono-Bold.ttf");
const VERT: &str = "attribute vec2 p;void main(){gl_Position=vec4(p,0.,1.);}";
const CELL: &str = include_str!("../assets/cell.frag");
const DRAW: &str = include_str!("../assets/wall.frag");

/// Unités de texture : grille source, atlas, grille animée.
const GRID: u32 = 0;
const ATLAS: u32 = 1;
const ANIM: u32 = 2;

pub struct Gfx {
    gl: Arc<glow::Context>,
    vao: Option<glow::VertexArray>,
    tri: glow::Buffer,
    tex: [glow::Texture; 3],
    /// Format d'une texture à un canal : (interne, données).
    mono: (u32, u32),
    cell: glow::Program,
    draw: glow::Program,
    time: Option<glow::UniformLocation>,
    fbo: glow::Framebuffer,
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

            let tex = [gl.create_texture()?, gl.create_texture()?, gl.create_texture()?];
            let anim = Some(tex[ANIM as usize]);
            for (unit, filter) in [(GRID, glow::LINEAR), (ATLAS, glow::LINEAR), (ANIM, glow::NEAREST)] {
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
            if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE { return Err("texture d'animation refusée par le GPU".into()) }

            let time = gl.get_uniform_location(cell, "t");
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            let mut g = Gfx { gl, vao, tri, tex, mono, cell, draw, time, fbo, cols: 0, rows: 0, chars: vec![], area: [0; 4] };
            g.load(w)?;
            Ok(g)
        }
    }

    /// Remet tout l'état GL utilisé ici : l'application partage son contexte avec l'interface.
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

    /// Remplace le fond affiché, sans rien recréer d'autre que le contenu des textures.
    pub fn load(&mut self, w: Wall) -> Result<(), String> {
        self.bind();
        let gl = &self.gl;
        unsafe {
            let max = gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE) as u32;
            if w.cols > max || w.rows > max { return Err("grille trop grande pour ce GPU".into()) }
            for (unit, px) in [(GRID, Some(&w.data[..])), (ANIM, None)] {
                gl.active_texture(glow::TEXTURE0 + unit);
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA as i32, w.cols as i32, w.rows as i32, 0,
                    glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(px));
            }
            for prog in [self.cell, self.draw] {
                gl.use_program(Some(prog));
                let u = |n: &str| gl.get_uniform_location(prog, n);
                for (n, v) in [("G", GRID), ("A", ATLAS), ("C", ANIM)] { gl.uniform_1_i32(u(n).as_ref(), v as i32) }
                for (n, v) in [("n", w.chars.len() as f32), ("fx", w.fx), ("amt", w.amt), ("glow", w.glow), ("fixe", w.fixed as u8 as f32)] {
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

    /// Vrai si le pilote a réinitialisé le GPU : plus rien ne s'affichera avec ce contexte.
    pub fn lost(&self) -> bool {
        const CONTEXT_LOST: u32 = 0x0507;
        unsafe { self.gl.get_error() == CONTEXT_LOST }
    }

    pub fn renderer(&self) -> String { unsafe { self.gl.get_parameter_string(glow::RENDERER) } }

    fn resize(&mut self, [x, y, w, h]: [u32; 4]) {
        self.area = [x, y, w, h];
        let (wf, hf, cols, rows) = (w as f32, h as f32, self.cols as f32, self.rows as f32);
        // La grille couvre tout l'écran, une cellule est deux fois plus haute que large.
        let cw = (wf / cols).max(hf / (2.0 * rows));
        let aw = (cw.ceil() as usize).clamp(2, 128);
        let px = atlas(&self.chars, aw);
        let gl = &self.gl;
        unsafe {
            gl.use_program(Some(self.draw));
            let u = |n: &str, x: f32, y: f32| gl.uniform_2_f32(gl.get_uniform_location(self.draw, n).as_ref(), x, y);
            // gl_FragCoord part du coin de la fenêtre, pas de celui de la zone dessinée.
            u("res", wf, hf + y as f32);
            u("cell", cw, cw * 2.0);
            u("off", x as f32 + (wf - cw * cols) / 2.0, (hf - cw * 2.0 * rows) / 2.0);
            gl.active_texture(glow::TEXTURE0 + ATLAS);
            gl.tex_image_2d(glow::TEXTURE_2D, 0, self.mono.0 as i32, aw as i32 * 16, aw as i32 * 32, 0,
                self.mono.1, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&px)));
        }
    }

    pub fn draw(&mut self, w: u32, h: u32, t: f32) { self.draw_in([0, 0, w, h], t) }

    /// Dessine dans une partie de la fenêtre : gauche, bas, largeur, hauteur.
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
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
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

/// Les shaders sont écrits pour OpenGL ES 2 et WebGL ; OpenGL 3.3 (macOS) renomme quelques mots.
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

/// Part d'encre de chaque caractère, pour les ranger du plus clair au plus dense.
pub fn ink(c: char) -> u32 {
    const W: usize = 20;
    let px = atlas(&[c], W);
    (0..W * 2).flat_map(|y| &px[y * W * 16..][..W]).map(|&v| v as u32).sum()
}

/// Part des pixels allumés par un caractère, à la taille qu'il a sur un écran large.
pub fn lit(c: char) -> f32 {
    const W: usize = 13;
    let px = atlas(&[c], W);
    (0..W * 2).flat_map(|y| &px[y * W * 16..][..W]).filter(|v| **v > 0).count() as f32 / (W * W * 2) as f32
}

/// 16 x 16 cases, dessinées à la taille réelle des cellules pour rester nettes.
fn atlas(chars: &[char], aw: usize) -> Vec<u8> {
    let (ah, stride) = (aw * 2, aw * 16);
    let mut px = vec![0u8; stride * ah * 16];
    let font = FontRef::try_from_slice(FONT).expect("police intégrée");
    // PxScale compte ascendante + descendante, pas le cadratin : on convertit.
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
