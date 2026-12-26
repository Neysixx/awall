//! L'application : bibliothèque, réglages et aperçu dessiné par le vrai moteur.
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, vec2, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Layout, Margin, Pos2, Rect, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, ViewportCommand};
use eframe::egui_glow;
use image::RgbImage;

use crate::forge::{self, Grid, Project, Settings, Source};
use crate::{control, gfx::Gfx, install, wall::Wall};

/// Noir pur : ces pixels sont éteints sur un écran OLED.
const BG: Color32 = Color32::BLACK;
const SURFACE: Color32 = Color32::from_rgb(21, 23, 26);
const RAISED: Color32 = Color32::from_rgb(36, 39, 43);
const LINE: Color32 = Color32::from_rgb(44, 47, 52);
const TEXT: Color32 = Color32::from_rgb(232, 230, 224);
const DIM: Color32 = Color32::from_rgb(152, 155, 160);
const GAP: f32 = 24.0;
const SIDE: f32 = 264.0;
/// macOS fournit sa barre de titre, GNOME laisse l'application la dessiner.
const OWN_BAR: bool = cfg!(target_os = "linux");

pub fn run() -> Result<(), String> {
    let icon = image::load_from_memory(include_bytes!("../logo/awall.png")).map_err(|x| x.to_string())?.to_rgba8();
    let icon = egui::IconData { width: icon.width(), height: icon.height(), rgba: icon.into_raw() };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("awall").with_app_id("awall").with_icon(icon).with_inner_size([1180.0, 900.0])
            .with_min_inner_size([900.0, 620.0]).with_decorations(!OWN_BAR).with_transparent(OWN_BAR),
        ..Default::default()
    };
    eframe::run_native("awall", options, Box::new(|cc| Ok(Box::new(App::new(cc)?)))).map_err(|x| x.to_string())
}

struct Preview { gfx: Gfx, next: Option<Wall> }

#[derive(Clone, PartialEq)]
enum Origin { File(PathBuf), Example(usize), New }

struct Card { origin: Origin, name: String, thumb: egui::TextureHandle }

struct App {
    preview: Arc<Mutex<Preview>>,
    cards: Vec<Card>,
    examples: Vec<Card>,
    project: Project,
    name: String,
    origin: Origin,
    current: Option<PathBuf>,
    /// Texte en cours de collage, tant que la zone est ouverte.
    paste: Option<String>,
    modified: bool,
    rebuild: bool,
    playing: bool,
    clock: f32,
    last: Instant,
    screen: f32,
    dark: f32,
    sure: Option<(PathBuf, Instant)>,
    note: String,
    offer: Option<&'static str>,
    /// Résultat de l'installation, affiché à la place du bouton.
    advice: String,
    images: (Sender<Loaded>, Receiver<Loaded>),
}

type Loaded = Result<(String, RgbImage), String>;

impl App {
    fn new(cc: &eframe::CreationContext) -> Result<Self, String> {
        style(&cc.egui_ctx);
        let gl = cc.gl.clone().ok_or("OpenGL indisponible")?;
        let current = control::current();
        let opened = current.clone().and_then(|p| Some((forge::parse(&std::fs::read_to_string(&p).ok()?).ok()?, forge::stem(&p), Origin::File(p))));
        let (project, name, origin) = match opened {
            Some(o) => o,
            None => (forge::example(0, 16.0 / 9.0)?, forge::EXAMPLES[0].0.into(), Origin::Example(0)),
        };
        let gfx = Gfx::new(gl, forge::to_wall(&project.grid, &project.settings))?;
        let examples = forge::EXAMPLES.iter().enumerate().filter_map(|(i, (n, _))| {
            let p = forge::example(i, 32.0 / 9.0).ok()?;
            Some(card(&cc.egui_ctx, Origin::Example(i), n, &forge::to_wall(&p.grid, &p.settings)))
        }).collect();
        let mut app = App { preview: Arc::new(Mutex::new(Preview { gfx, next: None })), cards: vec![], examples, project, name, origin, current,
            paste: None, modified: false, rebuild: false, playing: true, clock: 0.0, last: Instant::now(), screen: 16.0 / 9.0, dark: 0.0, sure: None,
            note: String::new(), offer: install::offer(), advice: String::new(), images: channel() };
        app.refresh(&cc.egui_ctx);
        app.show();
        Ok(app)
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        self.cards = forge::list().into_iter().filter_map(|p| {
            let w = crate::wall::load(&p).ok()?;
            Some(card(ctx, Origin::File(p.clone()), &forge::stem(&p), &w))
        }).collect();
        self.current = control::current();
    }

    fn show(&mut self) {
        self.dark = forge::dark_share(&self.project.grid, &self.project.settings);
        if let Ok(mut p) = self.preview.lock() { p.next = Some(forge::to_wall(&self.project.grid, &self.project.settings)) }
    }

    fn open(&mut self, origin: Origin, name: &str) {
        let project = match &origin {
            Origin::File(p) => std::fs::read_to_string(p).map_err(|x| x.to_string()).and_then(|s| forge::parse(&s)),
            Origin::Example(i) => forge::example(*i, self.screen),
            Origin::New => return,
        };
        match project {
            Ok(p) => {
                (self.project, self.name, self.origin) = (p, name.into(), origin);
                (self.modified, self.rebuild, self.paste) = (false, false, None);
                self.note.clear();
                self.show();
            }
            Err(x) => self.note = x,
        }
    }

    fn start(&mut self, source: Source, name: &str) {
        self.project.source = source;
        (self.origin, self.name) = (Origin::New, name.into());
        (self.modified, self.rebuild) = (true, true);
        self.note.clear();
    }

    fn save(&mut self, ctx: &egui::Context) -> Result<PathBuf, String> {
        let opened = match &self.origin { Origin::File(p) => Some(p.clone()), _ => None };
        if let Some(p) = opened.clone().filter(|p| !self.modified && forge::stem(p) == self.name) { return Ok(p) }
        let path = forge::save(&self.project, &self.name, opened.as_deref())?;
        (self.origin, self.name, self.modified) = (Origin::File(path.clone()), forge::stem(&path), false);
        self.refresh(ctx);
        Ok(path)
    }

    fn apply(&mut self, ctx: &egui::Context) {
        let done = self.save(ctx).and_then(|p| control::set(&p));
        self.current = control::current();
        self.note = match done {
            Ok(true) => "Sur ton bureau.".into(),
            Ok(false) => "Choisi. Il s’affichera quand le fond de bureau sera actif.".into(),
            Err(x) => x,
        };
    }

    fn trash(&mut self, ctx: &egui::Context, path: PathBuf) {
        let ok = std::process::Command::new("gio").args(["trash", "--"]).arg(&path).status().is_ok_and(|s| s.success());
        self.note = if ok { format!("« {} » est dans la corbeille.", forge::stem(&path)) } else { "La mise à la corbeille a échoué.".into() };
        if ok && self.origin == Origin::File(path) { (self.origin, self.modified) = (Origin::New, true) }
        self.refresh(ctx);
    }

    fn pick(&self, ctx: &egui::Context) {
        let (tx, ctx) = (self.images.0.clone(), ctx.clone());
        let ask = rfd::AsyncFileDialog::new().set_title("Choisir une image").add_filter("Images", &["png", "jpg", "jpeg", "webp"]).pick_file();
        std::thread::spawn(move || {
            if let Some(f) = pollster::block_on(ask) { load(f.path(), &tx) }
            ctx.request_repaint();
        });
    }

    fn hero(&mut self, ui: &mut Ui, rect: Rect) {
        ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
        let ratio = self.project.settings.ratio.parse().unwrap_or(self.screen);
        let size = if rect.aspect_ratio() > ratio { vec2(rect.height() * ratio, rect.height()) } else { vec2(rect.width(), rect.width() / ratio) };
        let view = Rect::from_center_size(rect.center(), size);
        let (preview, clock) = (self.preview.clone(), self.clock);
        let draw = egui_glow::CallbackFn::new(move |info, _| {
            let Ok(mut p) = preview.lock() else { return };
            if let Some(w) = p.next.take() { if let Err(x) = p.gfx.load(w) { eprintln!("awall : {x}") } }
            let v = info.viewport_in_pixels();
            p.gfx.draw_in([v.left_px.max(0) as u32, v.from_bottom_px.max(0) as u32, v.width_px.max(1) as u32, v.height_px.max(1) as u32], clock);
        });
        ui.painter().add(egui::PaintCallback { rect: view, callback: Arc::new(draw) });
    }

    fn actions(&mut self, ui: &mut Ui, accent: Color32) {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let applied = matches!(&self.origin, Origin::File(p) if Some(p) == self.current.as_ref()) && !self.modified;
            let main = egui::Button::new(RichText::new(if applied { "Sur le bureau" } else { "Appliquer au bureau" }).color(if applied { DIM } else { BG }))
                .fill(if applied { SURFACE } else { accent }).min_size(vec2(168.0, 34.0));
            if ui.add_enabled(!applied, main).clicked() { self.apply(ui.ctx()) }
            let saved = matches!(self.origin, Origin::File(_)) && !self.modified;
            if ui.add_enabled(!saved, egui::Button::new("Enregistrer").min_size(vec2(0.0, 34.0))).clicked() {
                self.note = match self.save(ui.ctx()) { Ok(_) => "Enregistré.".into(), Err(x) => x };
            }
            if ui.add(egui::Button::new("Copier").min_size(vec2(0.0, 34.0))).on_hover_text("Copie l’ASCII, sans les couleurs").clicked() {
                ui.ctx().copy_text(forge::to_text(&self.project.grid));
                self.note = "ASCII copié, sans les couleurs.".into();
            }
            if ui.add(egui::Button::new(if self.playing { "Pause" } else { "Lecture" }).min_size(vec2(0.0, 34.0))).clicked() { self.playing = !self.playing }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let edit = egui::TextEdit::singleline(&mut self.name).font(FontId::new(19.0, FontFamily::Name("titre".into()))).char_limit(50)
                    .desired_width((ui.available_width() * 0.6).min(380.0)).frame(Frame::NONE.inner_margin(Margin::symmetric(0, 4)));
                let r = ui.add(edit).on_hover_text("Nom du fond");
                if r.changed() { self.modified = true }
                if r.has_focus() || r.hovered() { ui.painter().hline(r.rect.x_range(), r.rect.bottom(), Stroke::new(1.0, if r.has_focus() { accent } else { LINE })); }
                ui.add_space(12.0);
                ui.add(egui::Label::new(RichText::new(&self.note).color(DIM)).truncate());
            });
        });
    }

    fn library(&mut self, ui: &mut Ui, accent: Color32) {
        let (mut open, mut delete) = (None, None);
        if let Some(label) = self.offer {
            let b = egui::Button::new(RichText::new(label).color(BG)).fill(accent).min_size(vec2(ui.available_width(), 34.0));
            if ui.add(b).clicked() {
                match install::run() { Ok(x) => (self.advice, self.offer) = (x, None), Err(x) => self.advice = x }
            }
            ui.add_space(4.0);
        }
        if !self.advice.is_empty() {
            ui.label(RichText::new(&self.advice).color(accent));
            ui.add_space(10.0);
        }
        if wide(ui, "Nouvelle image…").clicked() { self.pick(ui.ctx()) }
        ui.add_space(4.0);
        if wide(ui, "Coller de l’ASCII").clicked() { self.paste = Some(match &self.project.source { Source::Text(t) => t.clone(), _ => String::new() }) }
        ui.add_space(18.0);
        if self.sure.as_ref().is_some_and(|(_, t)| t.elapsed() > Duration::from_secs(4)) { self.sure = None }
        for (title, cards) in [("Tes fonds", &self.cards), ("Exemples", &self.examples)] {
            if cards.is_empty() { continue }
            heading(ui, title);
            for c in cards {
                let on = c.origin == self.origin;
                let w = ui.available_width();
                let t = c.thumb.resolution_vec2();
                let h = (w * t.y / t.x).min(w * 0.6);
                let (rect, r) = ui.allocate_exact_size(vec2(w, h), Sense::click());
                let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Ouvrir {}", c.name)));
                let crop = (h / w) / (t.y / t.x);
                egui::Image::new(&c.thumb).uv(Rect::from_min_max(Pos2::new(0.0, 0.5 - crop / 2.0), Pos2::new(1.0, 0.5 + crop / 2.0))).corner_radius(5).paint_at(ui, rect);
                let edge = if on || r.has_focus() { Stroke::new(2.0, accent) } else if r.hovered() { Stroke::new(1.0, DIM) } else { Stroke::NONE };
                ui.painter().rect_stroke(rect, 5.0, edge, StrokeKind::Outside);
                if r.clicked() { open = Some((c.origin.clone(), c.name.clone())) }
                ui.horizontal(|ui| {
                    ui.set_min_height(22.0);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Origin::File(p) = &c.origin {
                            let sure = self.sure.as_ref().is_some_and(|(q, _)| q == p);
                            let b = egui::Button::new(RichText::new(if sure { "Confirmer" } else { "Supprimer" }).size(11.5).color(if sure { TEXT } else { DIM })).frame(false);
                            if ui.add(b).clicked() { delete = Some((p.clone(), sure)) }
                            if Some(p) == self.current.as_ref() { ui.label(RichText::new("à l’écran").size(11.5).color(accent)); }
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(&c.name).color(if on { TEXT } else { DIM })).truncate()));
                    });
                });
                ui.add_space(8.0);
            }
            ui.add_space(12.0);
        }
        if let Some((o, n)) = open { self.open(o, &n) }
        match delete {
            Some((p, true)) => { self.sure = None; self.trash(ui.ctx(), p) }
            Some((p, false)) => self.sure = Some((p, Instant::now())),
            None => {}
        }
    }

    fn settings(&mut self, ui: &mut Ui) {
        let before = self.project.settings.clone();
        let s = &mut self.project.settings;
        let (image, ready) = (matches!(self.project.source, Source::Image(_)), matches!(self.project.source, Source::Ready(_)));
        ui.spacing_mut().item_spacing.x = GAP;
        ui.columns(3, |c| {
            for ui in c.iter_mut() { ui.spacing_mut().item_spacing.x = 6.0 }
            let ui = &mut c[0];
            heading(ui, "Mouvement");
            chips(ui, forge::EFFECTS.iter().enumerate().map(|(i, n)| (i, *n)), &mut s.fx);
            ui.add_space(8.0);
            slider(ui, "Force", &mut s.amt, 0.0..=100.0, 1.0, " %");
            slider(ui, "Vitesse", &mut s.spd, 10.0..=300.0, 5.0, " %");
            slider(ui, "Images par seconde", &mut s.fps, 4.0..=60.0, 1.0, "");
            note(ui, RichText::new("15 suffisent souvent. Plus haut consomme plus.").size(11.5).color(DIM));
            ui.add_space(14.0);
            heading(ui, "Écran OLED");
            let mut oled = s.oled;
            if ui.checkbox(&mut oled, "Noir pur, pixels éteints").changed() { s.set_oled(oled) }
            if s.oled {
                ui.add_space(6.0);
                ui.add_enabled_ui(image, |ui| slider(ui, "Seuil de noir", &mut s.noir, 0.0..=60.0, 1.0, " %"));
                note(ui, RichText::new(format!("Environ {:.0} % des pixels éteints.{}", self.dark * 100.0, if s.glow > 0.0 { " La lueur en rallume." } else { "" })).size(11.5).color(DIM));
            }

            let ui = &mut c[1];
            heading(ui, "Caractères");
            ui.add_enabled_ui(image, |ui| {
                let mut set = s.set.clone();
                chips(ui, forge::SETS.iter().map(|(n, _)| *n).chain([forge::CUSTOM]).map(|n| (n.to_string(), n)), &mut set);
                s.set = set;
                if s.set == forge::CUSTOM { ui.add(egui::TextEdit::singleline(&mut s.custom).char_limit(120).desired_width(f32::INFINITY)); }
                ui.add_space(8.0);
                slider(ui, "Finesse", &mut s.cols, 60.0..=640.0, 4.0, " colonnes");
            });
            ui.add_enabled_ui(!ready, |ui| {
                ui.label(RichText::new("Format d’écran").color(DIM));
                let mut ratio = s.ratio.clone();
                chips(ui, [("ecran", "Ton écran"), ("1.7778", "16:9"), ("1.6", "16:10"), ("2.3333", "21:9"), ("3.5556", "32:9")].map(|(k, n)| (k.to_string(), n)).into_iter(), &mut ratio);
                s.ratio = ratio;
            });
            if ready {
                ui.add_space(8.0);
                note(ui, RichText::new("Ce fond n’a pas gardé son image. Son mouvement, sa lueur et son arrière-plan se règlent.").size(11.5).color(DIM));
            }

            let ui = &mut c[2];
            heading(ui, "Couleurs");
            ui.add_enabled_ui(!ready, |ui| palettes(ui, &mut s.pal));
            ui.add_space(8.0);
            ui.add_enabled_ui(image, |ui| {
                slider(ui, "Contraste", &mut s.con, 50.0..=200.0, 1.0, " %");
                slider(ui, "Luminosité", &mut s.lum, 50.0..=200.0, 1.0, " %");
            });
            slider(ui, "Lueur", &mut s.glow, 0.0..=100.0, 1.0, " %");
            ui.horizontal(|ui| {
                let mut bg = forge::hex(&s.bg);
                ui.add_enabled_ui(!s.oled, |ui| if ui.color_edit_button_srgb(&mut bg).changed() { s.bg = format!("#{:02x}{:02x}{:02x}", bg[0], bg[1], bg[2]) });
                ui.label(RichText::new("Arrière-plan").color(DIM));
                ui.add_enabled_ui(image, |ui| ui.checkbox(&mut s.inv, "Inverser"));
            });
        });
        if *s != before {
            let light = Settings { fx: s.fx, amt: s.amt, spd: s.spd, fps: s.fps, glow: s.glow, bg: s.bg.clone(), ..before };
            self.modified = true;
            if *s == light { self.show() } else { self.rebuild = true }
        }
    }

    fn paste_box(&mut self, ui: &mut Ui) {
        let Some(mut text) = self.paste.take() else { return };
        heading(ui, "Coller de l’ASCII");
        let h = (ui.available_height() - 60.0).max(80.0);
        let mut close = false;
        ScrollArea::both().id_salt("ascii").max_height(h).show(ui, |ui| {
            let r = ui.add(egui::TextEdit::multiline(&mut text).code_editor().desired_rows(14).desired_width(f32::INFINITY).hint_text("Colle ton dessin ici, Ctrl+V"));
            if text.is_empty() { r.request_focus() }
            if r.changed() && !text.trim().is_empty() {
                let name = if matches!(self.project.source, Source::Text(_)) { self.name.clone() } else { "ASCII".into() };
                self.start(Source::Text(text.clone()), &name);
            }
        });
        ui.add_space(10.0);
        if ui.button("Régler le mouvement et les couleurs").clicked() { close = true }
        if !close { self.paste = Some(text) }
    }

    fn title_bar(&self, ui: &mut Ui, rect: Rect) {
        let drag = ui.interact(rect, ui.scope_id().with("barre"), Sense::click_and_drag());
        let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        if drag.double_clicked() { ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!max)) }
        else if drag.drag_started() { ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag) }
        // Le logo : trois colonnes de carrés, du clair au dense.
        for (x, size) in [(1.0, 1.5), (5.0, 3.0), (11.5, 5.0)] {
            for y in [-6.0, 0.0, 6.0] { ui.painter().rect_filled(Rect::from_center_size(rect.left_center() + vec2(GAP + x, y), vec2(size, size)), 0.0, TEXT); }
        }
        ui.painter().text(rect.left_center() + vec2(GAP + 24.0, 0.0), Align2::LEFT_CENTER, "awall", FontId::new(14.0, FontFamily::Name("titre".into())), TEXT);
        for (i, name) in ["Fermer", "Agrandir", "Réduire"].into_iter().enumerate() {
            let r = Rect::from_center_size(rect.right_center() - vec2(26.0 + i as f32 * 34.0, 0.0), vec2(26.0, 26.0));
            let b = ui.interact(r, ui.scope_id().with(name), Sense::click());
            b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
            if b.hovered() || b.has_focus() { ui.painter().circle_filled(r.center(), 13.0, RAISED); }
            let (c, k, pen) = (r.center(), 4.5, Stroke::new(1.4, if b.hovered() { TEXT } else { DIM }));
            match i {
                0 => for d in [vec2(k, k), vec2(k, -k)] { ui.painter().line_segment([c - d, c + d], pen); },
                1 => { ui.painter().rect_stroke(Rect::from_center_size(c, vec2(9.0, 9.0)), 1.5, pen, StrokeKind::Middle); }
                _ => { ui.painter().line_segment([c - vec2(k, 0.0), c + vec2(k, 0.0)], pen); }
            }
            if b.clicked() { ui.ctx().send_viewport_cmd([ViewportCommand::Close, ViewportCommand::Maximized(!max), ViewportCommand::Minimized(true)][i].clone()) }
        }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] { [0.0; 4] }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let dt = self.last.elapsed().as_secs_f32().min(0.25);
        self.last = Instant::now();
        if self.playing {
            self.clock = (self.clock + dt * self.project.settings.spd / 100.0) % 7200.0;
            ctx.request_repaint_after(Duration::from_secs_f32(1.0 / self.project.settings.fps.clamp(1.0, 60.0)));
        }
        if self.sure.is_some() { ctx.request_repaint_after(Duration::from_secs(1)) }
        for f in ctx.input(|i| i.raw.dropped_files.clone()) { load(f.path(), &self.images.0) }
        while let Ok(r) = self.images.1.try_recv() {
            match r { Ok((n, im)) => { self.paste = None; self.start(Source::Image(im), &n) } Err(x) => self.note = x }
        }
        if let Some(m) = ctx.input(|i| i.viewport().monitor_size).filter(|m| m.x > 0.0 && m.y > 0.0) {
            let r = m.x / m.y;
            if (r - self.screen).abs() > 0.01 {
                self.screen = r;
                // Un fond déjà enregistré garde sa grille tant qu'on n'y touche pas.
                if !matches!(self.origin, Origin::File(_)) { self.rebuild = true }
            }
        }
        if self.rebuild {
            self.project.grid = forge::build(&self.project.source, &self.project.settings, self.screen);
            self.rebuild = false;
            self.show();
        }

        let accent = accent(&self.project.grid);
        let v = &mut ui.visuals_mut();
        v.selection.bg_fill = accent;
        v.selection.stroke = Stroke::new(1.0, BG);

        let full = ui.max_rect();
        let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false));
        let round = if OWN_BAR && !max { 12.0 } else { 0.0 };
        ui.painter().rect_filled(full, round, BG);
        let mut y = full.top();
        if OWN_BAR {
            let bar = Rect::from_min_size(full.min, vec2(full.width(), 42.0));
            self.title_bar(ui, bar);
            y = bar.bottom();
        }
        let ratio = self.project.settings.ratio.parse().unwrap_or(self.screen);
        let hero = Rect::from_min_size(Pos2::new(full.left(), y), vec2(full.width(), (full.width() / ratio).min(full.height() * 0.42)));
        self.hero(ui, hero);
        let row = Rect::from_min_size(Pos2::new(full.left() + GAP, hero.bottom() + 12.0), vec2(full.width() - 2.0 * GAP, 40.0));
        ui.scope_builder(UiBuilder::new().max_rect(row), |ui| self.actions(ui, accent));
        ui.painter().hline(full.x_range(), row.bottom() + 12.0, Stroke::new(1.0, LINE));
        let body = Rect::from_min_max(Pos2::new(row.left(), row.bottom() + 13.0), full.max - vec2(GAP, 0.0));
        let left = Rect::from_min_size(body.min, vec2(SIDE, body.height()));
        let right = Rect::from_min_max(Pos2::new(left.right() + GAP * 1.5, body.top()), body.max);
        ui.scope_builder(UiBuilder::new().id_salt("gauche").max_rect(left), |ui| {
            ScrollArea::vertical().id_salt("fonds").auto_shrink(false).show(ui, |ui| Frame::NONE.inner_margin(Margin { left: 3, right: 12, top: 18, bottom: 18 }).show(ui, |ui| self.library(ui, accent)));
        });
        ui.scope_builder(UiBuilder::new().id_salt("droite").max_rect(right), |ui| {
            ScrollArea::vertical().id_salt("reglages").auto_shrink(false).show(ui, |ui| Frame::NONE.inner_margin(Margin { left: 0, right: 12, top: 18, bottom: 18 }).show(ui, |ui| {
                if self.paste.is_some() { self.paste_box(ui) } else { self.settings(ui) }
            }));
        });
        if OWN_BAR && !max {
            ui.painter().rect_stroke(full, round, Stroke::new(1.0, LINE), StrokeKind::Inside);
            edges(&ctx, full);
        }
    }
}

/// Sans bordure système, la fenêtre se redimensionne par ses bords.
fn edges(ctx: &egui::Context, full: Rect) {
    use egui::{CursorIcon as C, ResizeDirection as D};
    let Some(p) = ctx.input(|i| i.pointer.latest_pos()) else { return };
    let (l, r, t, b) = (p.x < full.left() + 6.0, p.x > full.right() - 6.0, p.y < full.top() + 6.0, p.y > full.bottom() - 6.0);
    let (dir, icon) = match (l, r, t, b) {
        (true, _, true, _) => (D::NorthWest, C::ResizeNwSe),
        (_, true, true, _) => (D::NorthEast, C::ResizeNeSw),
        (true, _, _, true) => (D::SouthWest, C::ResizeNeSw),
        (_, true, _, true) => (D::SouthEast, C::ResizeNwSe),
        (true, ..) => (D::West, C::ResizeHorizontal),
        (_, true, ..) => (D::East, C::ResizeHorizontal),
        (_, _, true, _) => (D::North, C::ResizeVertical),
        (.., true) => (D::South, C::ResizeVertical),
        _ => return,
    };
    ctx.set_cursor_icon(icon);
    if ctx.input(|i| i.pointer.primary_pressed()) { ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir)) }
}

fn load(path: &std::path::Path, tx: &Sender<Loaded>) {
    let _ = tx.send(forge::read_image(path).map(|im| (forge::stem(path), im)));
}

fn card(ctx: &egui::Context, origin: Origin, name: &str, w: &Wall) -> Card {
    let (cols, rows) = (w.cols as usize, w.rows as usize);
    let px = (0..rows * 2).flat_map(|y| w.data[y / 2 * cols * 4..][..cols * 4].chunks(4)).map(|p| {
        let c: [u8; 3] = std::array::from_fn(|j| { let b = w.bg[j] * 255.0; (b + (p[j] as f32 - b) * p[3] as f32 / 255.0) as u8 });
        Color32::from_rgb(c[0], c[1], c[2])
    }).collect();
    let img = egui::ColorImage::new([cols, rows * 2], px);
    Card { origin, name: name.into(), thumb: ctx.load_texture(name, img, egui::TextureOptions::LINEAR) }
}

/// Couleur dominante du fond affiché, éclaircie pour rester lisible sur le noir.
fn accent(g: &Grid) -> Color32 {
    let lum = g.tint[0] * 0.3 + g.tint[1] * 0.59 + g.tint[2] * 0.11;
    let k = ((0.72 - lum) / (1.0 - lum).max(0.01)).clamp(0.0, 1.0);
    let c = g.tint.map(|v| ((v + (1.0 - v) * k) * 255.0) as u8);
    Color32::from_rgb(c[0], c[1], c[2])
}

fn heading(ui: &mut Ui, t: &str) {
    ui.label(RichText::new(t).font(FontId::new(13.0, FontFamily::Name("titre".into()))).color(TEXT));
    ui.add_space(6.0);
}

fn note(ui: &mut Ui, t: RichText) { ui.with_layout(Layout::top_down(Align::Min), |ui| ui.label(t)); }

fn wide(ui: &mut Ui, t: &str) -> Response { ui.add(egui::Button::new(t).min_size(vec2(ui.available_width(), 34.0))) }

fn chips<T: PartialEq>(ui: &mut Ui, items: impl Iterator<Item = (T, &'static str)>, value: &mut T) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        for (v, name) in items {
            let on = v == *value;
            let accent = ui.visuals().selection.bg_fill;
            let b = egui::Button::new(RichText::new(name).color(if on { BG } else { TEXT })).fill(if on { accent } else { SURFACE });
            if ui.add(b).clicked() { *value = v }
        }
    });
}

fn slider(ui: &mut Ui, name: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, step: f64, unit: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).color(DIM));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(format!("{}{unit}", v.round())));
    });
    ui.spacing_mut().slider_width = ui.available_width();
    ui.add(egui::Slider::new(v, range).step_by(step).show_value(false).trailing_fill(true));
    ui.add_space(6.0);
}

fn palettes(ui: &mut Ui, value: &mut String) {
    let accent = ui.visuals().selection.bg_fill;
    for (name, ramp) in forge::PALETTES {
        let on = value == name;
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), on, name));
        if r.hovered() || r.has_focus() { ui.painter().rect_filled(rect, 5.0, SURFACE); }
        let bar = Rect::from_min_size(rect.left_center() + vec2(4.0, -5.0), vec2(58.0, 10.0));
        let cs = ramp.unwrap_or([[0x3a, 0x7b, 0xd5], [0xe8, 0x5d, 0x75], [0xf6, 0xc4, 0x53]]).map(|c| Color32::from_rgb(c[0], c[1], c[2]));
        let mut mesh = egui::Mesh::default();
        for (i, c) in cs.iter().enumerate() {
            let x = bar.left() + bar.width() * i as f32 / 2.0;
            mesh.colored_vertex(Pos2::new(x, bar.top()), *c);
            mesh.colored_vertex(Pos2::new(x, bar.bottom()), *c);
        }
        for i in [0, 2] { mesh.add_triangle(i, i + 1, i + 2); mesh.add_triangle(i + 1, i + 2, i + 3) }
        ui.painter().add(mesh);
        ui.painter().text(rect.left_center() + vec2(74.0, 0.0), Align2::LEFT_CENTER, name, FontId::proportional(13.0), if on { accent } else { TEXT });
        if on { ui.painter().circle_filled(rect.right_center() - vec2(10.0, 0.0), 3.5, accent); }
        if r.clicked() { *value = name.into() }
    }
}

fn style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::empty();
    fonts.font_data.insert("texte".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/UbuntuSansMono.ttf"))));
    fonts.font_data.insert("gras".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/DejaVuSansMono-Bold.ttf"))));
    for (family, order) in [(FontFamily::Proportional, ["texte", "gras"]), (FontFamily::Monospace, ["gras", "texte"]), (FontFamily::Name("titre".into()), ["gras", "texte"])] {
        fonts.families.insert(family, order.map(String::from).to_vec());
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        for (k, size) in [(egui::TextStyle::Body, 13.0), (egui::TextStyle::Button, 13.0), (egui::TextStyle::Small, 11.5), (egui::TextStyle::Monospace, 12.0)] {
            if let Some(f) = s.text_styles.get_mut(&k) { f.size = size }
        }
        s.spacing.button_padding = vec2(11.0, 5.0);
        s.spacing.item_spacing = vec2(8.0, 4.0);
        s.spacing.slider_rail_height = 3.0;
        let v = &mut s.visuals;
        v.override_text_color = None;
        v.panel_fill = BG;
        v.window_fill = SURFACE;
        v.extreme_bg_color = SURFACE;
        for (w, fill, text) in [(&mut v.widgets.noninteractive, BG, TEXT), (&mut v.widgets.inactive, SURFACE, TEXT), (&mut v.widgets.hovered, RAISED, TEXT), (&mut v.widgets.active, LINE, TEXT), (&mut v.widgets.open, RAISED, TEXT)] {
            (w.bg_fill, w.weak_bg_fill, w.fg_stroke, w.bg_stroke, w.corner_radius, w.expansion) = (fill, fill, Stroke::new(1.0, text), Stroke::NONE, CornerRadius::same(6), 0.0);
        }
        // Rail et poignée des curseurs, repère de focus au clavier.
        v.widgets.inactive.bg_fill = LINE;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, LINE);
        v.widgets.active.bg_stroke = Stroke::new(1.0, DIM);
    });
}
