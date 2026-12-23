//! Rendu OpenGL ES 2 : une texture de grille, un atlas de caractères, un triangle.
use crate::wall::Wall;
use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};
use glow::HasContext;

const FONT: &[u8] = include_bytes!("../assets/DejaVuSansMono-Bold.ttf");
const VERT: &str = "attribute vec2 p;void main(){gl_Position=vec4(p,0.,1.);}";
/// Le même shader que la page web.
const FRAG: &str = include_str!("../assets/wall.frag");

pub struct Gfx {
    gl: glow::Context,
    prog: glow::Program,
    time: Option<glow::UniformLocation>,
    cols: f32,
    rows: f32,
    chars: Vec<char>,
    size: (u32, u32),
}

impl Gfx {
    pub fn new(gl: glow::Context, w: Wall) -> Result<Self, String> {
        unsafe {
            let max = gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE) as u32;
            if w.cols > max || w.rows > max { return Err("grille trop grande pour ce GPU".into()) }
            let prog = gl.create_program()?;
            for (kind, src) in [(glow::VERTEX_SHADER, VERT), (glow::FRAGMENT_SHADER, FRAG)] {
                let s = gl.create_shader(kind)?;
                gl.shader_source(s, src);
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) { return Err(gl.get_shader_info_log(s)) }
                gl.attach_shader(prog, s);
                gl.delete_shader(s);
            }
            gl.link_program(prog);
            if !gl.get_program_link_status(prog) { return Err(gl.get_program_info_log(prog)) }
            gl.use_program(Some(prog));
            gl.disable(glow::DITHER);

            gl.bind_buffer(glow::ARRAY_BUFFER, Some(gl.create_buffer()?));
            let tri: Vec<u8> = [-1f32, -1., 3., -1., -1., 3.].iter().flat_map(|v| v.to_ne_bytes()).collect();
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &tri, glow::STATIC_DRAW);
            let p = gl.get_attrib_location(prog, "p").ok_or("attribut absent")?;
            gl.enable_vertex_attrib_array(p);
            gl.vertex_attrib_pointer_f32(p, 2, glow::FLOAT, false, 0, 0);

            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            for unit in [glow::TEXTURE1, glow::TEXTURE0] {
                gl.active_texture(unit);
                gl.bind_texture(glow::TEXTURE_2D, Some(gl.create_texture()?));
                for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                    (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
                }
            }
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA as i32, w.cols as i32, w.rows as i32, 0,
                glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&w.data)));

            let u = |n: &str| gl.get_uniform_location(prog, n);
            gl.uniform_1_i32(u("G").as_ref(), 0);
            gl.uniform_1_i32(u("A").as_ref(), 1);
            gl.uniform_2_f32(u("grid").as_ref(), w.cols as f32, w.rows as f32);
            for (n, v) in [("n", w.chars.len() as f32), ("fx", w.fx), ("amt", w.amt), ("glow", w.glow), ("fixe", w.fixed as u8 as f32)] {
                gl.uniform_1_f32(u(n).as_ref(), v);
            }
            gl.uniform_3_f32(u("bg").as_ref(), w.bg[0], w.bg[1], w.bg[2]);
            gl.uniform_3_f32(u("tint").as_ref(), w.tint[0], w.tint[1], w.tint[2]);
            let time = u("t");
            Ok(Gfx { prog, time, cols: w.cols as f32, rows: w.rows as f32, chars: w.chars, size: (0, 0), gl })
        }
    }

    pub fn renderer(&self) -> String { unsafe { self.gl.get_parameter_string(glow::RENDERER) } }

    fn resize(&mut self, w: u32, h: u32) {
        self.size = (w, h);
        let (wf, hf) = (w as f32, h as f32);
        // La grille couvre tout l'écran, une cellule est deux fois plus haute que large.
        let cw = (wf / self.cols).max(hf / (2.0 * self.rows));
        let aw = (cw.ceil() as usize).clamp(2, 128);
        let px = atlas(&self.chars, aw);
        let gl = &self.gl;
        unsafe {
            gl.viewport(0, 0, w as i32, h as i32);
            let u = |n: &str, x: f32, y: f32| gl.uniform_2_f32(gl.get_uniform_location(self.prog, n).as_ref(), x, y);
            u("res", wf, hf);
            u("cell", cw, cw * 2.0);
            u("off", (wf - cw * self.cols) / 2.0, (hf - cw * 2.0 * self.rows) / 2.0);
            gl.active_texture(glow::TEXTURE1);
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::LUMINANCE as i32, aw as i32 * 16, aw as i32 * 32, 0,
                glow::LUMINANCE, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&px)));
        }
    }

    pub fn draw(&mut self, w: u32, h: u32, t: f32) {
        if self.size != (w, h) { self.resize(w, h) }
        unsafe {
            self.gl.uniform_1_f32(self.time.as_ref(), t);
            self.gl.draw_arrays(glow::TRIANGLES, 0, 3);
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
    #[test] fn shader_identique_a_l_editeur() {
        let editeur = include_str!("../editeur/index.html");
        assert!(editeur.contains(super::FRAG.trim()), "assets/wall.frag et FS dans editeur/index.html ont divergé");
    }
}
