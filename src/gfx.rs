//! Rendu OpenGL ES 2 en deux passes : l'animation est calculée une fois par
//! caractère dans une petite texture, puis l'écran ne fait que la lire.
use crate::wall::Wall;
use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};
use glow::HasContext;

const FONT: &[u8] = include_bytes!("../assets/DejaVuSansMono-Bold.ttf");
const VERT: &str = "attribute vec2 p;void main(){gl_Position=vec4(p,0.,1.);}";
/// Les mêmes shaders que la page web.
const CELL: &str = include_str!("../assets/cell.frag");
const DRAW: &str = include_str!("../assets/wall.frag");

/// Unités de texture : grille source, atlas, grille animée.
const GRID: u32 = 0;
const ATLAS: u32 = 1;
const ANIM: u32 = 2;

pub struct Gfx {
    gl: glow::Context,
    cell: glow::Program,
    draw: glow::Program,
    time: Option<glow::UniformLocation>,
    fbo: glow::Framebuffer,
    cols: u32,
    rows: u32,
    chars: Vec<char>,
    size: (u32, u32),
}

impl Gfx {
    pub fn new(gl: glow::Context, w: Wall) -> Result<Self, String> {
        unsafe {
            let cell = program(&gl, CELL)?;
            let draw = program(&gl, DRAW)?;
            gl.disable(glow::DITHER);
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(gl.create_buffer()?));
            let tri: Vec<u8> = [-1f32, -1., 3., -1., -1., 3.].iter().flat_map(|v| v.to_ne_bytes()).collect();
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &tri, glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 0, 0);

            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            let mut anim = None;
            for (unit, filter) in [(GRID, glow::LINEAR), (ATLAS, glow::LINEAR), (ANIM, glow::NEAREST)] {
                gl.active_texture(glow::TEXTURE0 + unit);
                anim = Some(gl.create_texture()?);
                gl.bind_texture(glow::TEXTURE_2D, anim);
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
            let mut g = Gfx { gl, cell, draw, time, fbo, cols: 0, rows: 0, chars: vec![], size: (0, 0) };
            g.load(w)?;
            Ok(g)
        }
    }

    /// Remplace le fond affiché, sans rien recréer d'autre que le contenu des textures.
    pub fn load(&mut self, w: Wall) -> Result<(), String> {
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
        (self.cols, self.rows, self.chars, self.size) = (w.cols, w.rows, w.chars, (0, 0));
        Ok(())
    }

    /// Vrai si le pilote a réinitialisé le GPU : plus rien ne s'affichera avec ce contexte.
    pub fn lost(&self) -> bool {
        const CONTEXT_LOST: u32 = 0x0507;
        unsafe { self.gl.get_error() == CONTEXT_LOST }
    }

    pub fn renderer(&self) -> String { unsafe { self.gl.get_parameter_string(glow::RENDERER) } }

    fn resize(&mut self, w: u32, h: u32) {
        self.size = (w, h);
        let (wf, hf, cols, rows) = (w as f32, h as f32, self.cols as f32, self.rows as f32);
        // La grille couvre tout l'écran, une cellule est deux fois plus haute que large.
        let cw = (wf / cols).max(hf / (2.0 * rows));
        let aw = (cw.ceil() as usize).clamp(2, 128);
        let px = atlas(&self.chars, aw);
        let gl = &self.gl;
        unsafe {
            gl.use_program(Some(self.draw));
            let u = |n: &str, x: f32, y: f32| gl.uniform_2_f32(gl.get_uniform_location(self.draw, n).as_ref(), x, y);
            u("res", wf, hf);
            u("cell", cw, cw * 2.0);
            u("off", (wf - cw * cols) / 2.0, (hf - cw * 2.0 * rows) / 2.0);
            gl.active_texture(glow::TEXTURE0 + ATLAS);
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::LUMINANCE as i32, aw as i32 * 16, aw as i32 * 32, 0,
                glow::LUMINANCE, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&px)));
        }
    }

    pub fn draw(&mut self, w: u32, h: u32, t: f32) {
        if self.size != (w, h) { self.resize(w, h) }
        unsafe {
            let gl = &self.gl;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.viewport(0, 0, self.cols as i32, self.rows as i32);
            gl.use_program(Some(self.cell));
            gl.uniform_1_f32(self.time.as_ref(), t);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.viewport(0, 0, w as i32, h as i32);
            gl.use_program(Some(self.draw));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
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

fn program(gl: &glow::Context, frag: &str) -> Result<glow::Program, String> {
    unsafe {
        let prog = gl.create_program()?;
        for (kind, src) in [(glow::VERTEX_SHADER, VERT), (glow::FRAGMENT_SHADER, frag)] {
            let s = gl.create_shader(kind)?;
            gl.shader_source(s, src);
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

#[cfg(test)]
mod tests {
    #[test] fn shaders_identiques_a_l_editeur() {
        let editeur = include_str!("../editeur/index.html");
        for (nom, src) in [("cell.frag", super::CELL), ("wall.frag", super::DRAW)] {
            assert!(editeur.contains(src.trim()), "assets/{nom} et editeur/index.html ont divergé");
        }
    }
}
