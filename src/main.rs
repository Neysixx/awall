//! awall : affiche un fond ASCII animé exporté par la page web.
//! La grille est envoyée une fois au GPU ; chaque image ne coûte ensuite
//! qu'un uniform de temps et un triangle.
mod gfx;
mod wall;

use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use glutin::config::{Api, ConfigTemplateBuilder, GlConfig};
use glutin::context::{ContextApi, ContextAttributesBuilder, PossiblyCurrentContext, Version};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::prelude::*;
use glutin::surface::{Surface, SwapInterval, WindowSurface};
use glutin_winit::{DisplayBuilder, GlWindow};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::raw_window_handle::HasWindowHandle;
use winit::window::{Fullscreen, Window, WindowId};

const AIDE: &str = "\
Usage : awall <fond.html> [options]

  --fullscreen     plein écran
  --fps <n>        remplace les images par seconde du fichier
  --duration <s>   quitte après s secondes
  --capture <f>    enregistre la dernière image en PPM en quittant

Touches : F plein écran, Échap ou Q pour quitter";

struct Args {
    file: String,
    fullscreen: bool,
    fps: Option<f32>,
    duration: Option<f32>,
    capture: Option<String>,
}

fn args() -> Result<Args, String> {
    let mut a = Args { file: String::new(), fullscreen: false, fps: None, duration: None, capture: None };
    let mut it = std::env::args().skip(1);
    while let Some(x) = it.next() {
        let mut val = |n: &str| it.next().ok_or(format!("{n} attend une valeur"));
        let num = |s: String| s.parse::<f32>().ok().filter(|v| v.is_finite() && *v > 0.0).ok_or(format!("nombre invalide : {s}"));
        match x.as_str() {
            "-h" | "--help" => { println!("{AIDE}"); std::process::exit(0) }
            "--fullscreen" => a.fullscreen = true,
            "--fps" => a.fps = Some(num(val("--fps")?)?),
            "--duration" => a.duration = Some(num(val("--duration")?)?),
            "--capture" => a.capture = Some(val("--capture")?),
            _ if x.starts_with('-') => return Err(format!("option inconnue : {x}")),
            _ => a.file = x,
        }
    }
    if a.file.is_empty() { Err("il manque le fichier à afficher".into()) } else { Ok(a) }
}

struct Live {
    // L'ordre compte : la surface doit être détruite avant la fenêtre.
    gfx: gfx::Gfx,
    surface: Surface<WindowSurface>,
    context: PossiblyCurrentContext,
    window: Window,
}

struct App {
    args: Args,
    wall: Option<wall::Wall>,
    live: Option<Live>,
    period: Duration,
    speed: f32,
    clock: f32,
    last: Instant,
    next: Instant,
    end: Option<Instant>,
    hidden: bool,
    error: Option<String>,
}

impl App {
    fn open(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let e = |s: &'static str| move |x: Box<dyn std::error::Error>| format!("{s} : {x}");
        let mut attrs = Window::default_attributes()
            .with_title("awall")
            .with_inner_size(LogicalSize::new(1280.0, 360.0));
        if self.args.fullscreen {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        // Pas de profondeur, de stencil ni d'alpha : autant de mémoire GPU en moins.
        let tpl = ConfigTemplateBuilder::new().with_api(Api::GLES2).with_alpha_size(0).with_depth_size(0).with_stencil_size(0);
        let (window, config) = DisplayBuilder::new()
            .with_window_attributes(Some(attrs))
            .build(el, tpl, |it| it.min_by_key(|c| (c.num_samples(), c.depth_size(), c.alpha_size())).expect("aucune config GL"))
            .map_err(e("ouverture de la fenêtre"))?;
        let window = window.ok_or("fenêtre absente")?;
        let raw = window.window_handle().map_err(|x| x.to_string())?.as_raw();
        let display = config.display();
        let ctx_attrs = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::Gles(Some(Version::new(2, 0))))
            .build(Some(raw));
        let ctx = unsafe { display.create_context(&config, &ctx_attrs) }.map_err(|x| format!("contexte OpenGL ES : {x}"))?;
        let sattrs = window.build_surface_attributes(Default::default()).map_err(|x| x.to_string())?;
        let surface = unsafe { display.create_window_surface(&config, &sattrs) }.map_err(|x| format!("surface : {x}"))?;
        let context = ctx.make_current(&surface).map_err(|x| x.to_string())?;
        // On cadence nous-mêmes : un swap bloquant gèlerait la boucle quand la fenêtre est cachée.
        let _ = surface.set_swap_interval(&context, SwapInterval::DontWait);
        let gl = unsafe { glow::Context::from_loader_function_cstr(|s| display.get_proc_address(s)) };
        let gfx = gfx::Gfx::new(gl, self.wall.take().ok_or("fond déjà chargé")?)?;
        eprintln!("GPU : {}", gfx.renderer());
        self.live = Some(Live { gfx, surface, context, window });
        self.last = Instant::now();
        self.next = self.last;
        self.end = self.args.duration.map(|s| self.last + Duration::from_secs_f32(s));
        Ok(())
    }

    fn draw(&mut self) {
        let Some(l) = &mut self.live else { return };
        let now = Instant::now();
        // Après une pause, l'animation reprend là où elle était.
        self.clock = (self.clock + (now - self.last).as_secs_f32().min(0.25) * self.speed) % 7200.0;
        self.last = now;
        let s = l.window.inner_size();
        if s.width == 0 || s.height == 0 { return }
        l.gfx.draw(s.width, s.height, self.clock);
        l.window.pre_present_notify();
        if let Err(x) = l.surface.swap_buffers(&l.context) { eprintln!("affichage : {x}") }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.live.is_none() {
            if let Err(x) = self.open(el) { self.error = Some(x); el.exit() }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::Occluded(h) => { self.hidden = h; self.next = Instant::now() }
            WindowEvent::Resized(s) => {
                if let (Some(l), Some(w), Some(h)) = (&self.live, NonZeroU32::new(s.width), NonZeroU32::new(s.height)) {
                    l.surface.resize(&l.context, w, h);
                    l.window.request_redraw();
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed && !event.repeat => match event.logical_key.as_ref() {
                Key::Named(NamedKey::Escape) | Key::Character("q" | "Q") => el.exit(),
                Key::Character("f" | "F") => if let Some(l) = &self.live {
                    let f = if l.window.fullscreen().is_some() { None } else { Some(Fullscreen::Borderless(None)) };
                    l.window.set_fullscreen(f);
                },
                _ => {}
            },
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        if self.end.is_some_and(|e| now >= e) {
            if let (Some(p), Some(l)) = (&self.args.capture, &mut self.live) {
                let s = l.window.inner_size();
                l.gfx.draw(s.width, s.height, self.clock);
                if let Err(x) = l.gfx.capture(p, s.width, s.height) { self.error = Some(format!("capture : {x}")) }
            }
            el.exit();
            return;
        }
        if self.hidden {
            el.set_control_flow(self.end.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
            return;
        }
        if now >= self.next {
            if let Some(l) = &self.live { l.window.request_redraw() }
            self.next = (self.next + self.period).max(now);
        }
        el.set_control_flow(ControlFlow::WaitUntil(self.end.map_or(self.next, |e| e.min(self.next))));
    }
}

fn run() -> Result<(), String> {
    let args = args().map_err(|x| format!("{x}\n\n{AIDE}"))?;
    let wall = wall::load(&args.file)?;
    let fps = args.fps.unwrap_or(wall.fps).clamp(1.0, 240.0);
    eprintln!("{} : {} x {} caractères, {} images/s", args.file, wall.cols, wall.rows, fps);
    let el = EventLoop::new().map_err(|x| x.to_string())?;
    let now = Instant::now();
    let mut app = App { args, speed: wall.spd, wall: Some(wall), live: None, period: Duration::from_secs_f32(1.0 / fps),
        clock: 0.0, last: now, next: now, end: None, hidden: false, error: None };
    el.run_app(&mut app).map_err(|x| x.to_string())?;
    app.error.map_or(Ok(()), Err)
}

fn main() {
    if let Err(x) = run() { eprintln!("awall : {x}"); std::process::exit(1) }
}
