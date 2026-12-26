//! The window and its pace: nothing is computed between two frames.
use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use glutin::config::{Api, ConfigTemplateBuilder, GlConfig};
use glutin::context::{ContextApi, ContextAttributesBuilder, PossiblyCurrentContext, Robustness, Version};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::prelude::*;
use glutin::surface::{Surface, SwapInterval, WindowSurface};
use glutin_winit::{DisplayBuilder, GlWindow};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::platform::wayland::WindowAttributesExtWayland;
use winit::raw_window_handle::HasWindowHandle;
use winit::window::{Fullscreen, Window, WindowId};

use crate::control::{self, Msg};
use crate::{gfx, wall::Wall};

const DESKTOP_ID: &str = "awall-desktop";

#[derive(Default)]
pub struct Options {
    pub fullscreen: bool,
    /// Desktop wallpaper: no frame, no keyboard, driven by the extension and the socket.
    pub desktop: bool,
    pub fps: Option<f32>,
    pub duration: Option<f32>,
    pub capture: Option<String>,
}

fn period(o: &Options, w: &Wall) -> Duration { Duration::from_secs_f32(1.0 / o.fps.unwrap_or(w.fps).clamp(1.0, 240.0)) }

pub fn run(opts: Options, wall: Wall) -> Result<(), String> {
    let el = EventLoop::<Msg>::with_user_event().build().map_err(|x| x.to_string())?;
    if opts.desktop { control::listen(el.create_proxy())? }
    let now = Instant::now();
    let mut app = App { period: period(&opts, &wall), speed: wall.spd, opts, wall: Some(wall), live: None,
        clock: 0.0, last: now, next: now, end: None, occluded: false, covered: false, paused: false, changed: true, changes: 0, error: None };
    el.run_app(&mut app).map_err(|x| x.to_string())?;
    app.error.map_or(Ok(()), Err)
}

struct Live {
    // Order matters: the surface must be destroyed before the window.
    gfx: gfx::Gfx,
    surface: Surface<WindowSurface>,
    context: PossiblyCurrentContext,
    window: Window,
}

struct App {
    opts: Options,
    wall: Option<Wall>,
    live: Option<Live>,
    period: Duration,
    speed: f32,
    clock: f32,
    last: Instant,
    next: Instant,
    end: Option<Instant>,
    /// Three independent reasons to stop drawing.
    occluded: bool,
    covered: bool,
    paused: bool,
    /// Set when the next frame shows another wallpaper or another size.
    changed: bool,
    changes: u32,
    error: Option<String>,
}

impl App {
    fn stopped(&self) -> bool { self.occluded || self.covered || self.paused }

    fn open(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let e = |s: &'static str| move |x: Box<dyn std::error::Error>| format!("{s}: {x}");
        let mut attrs = Window::default_attributes()
            .with_title("awall")
            .with_inner_size(LogicalSize::new(1280.0, 360.0));
        if self.opts.fullscreen { attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None))) }
        if self.opts.desktop { attrs = attrs.with_decorations(false).with_name(DESKTOP_ID, "") }
        // No depth, stencil or alpha: that much GPU memory saved.
        let tpl = ConfigTemplateBuilder::new().with_api(Api::GLES2).with_alpha_size(0).with_depth_size(0).with_stencil_size(0);
        let (window, config) = DisplayBuilder::new()
            .with_window_attributes(Some(attrs))
            .build(el, tpl, |it| it.min_by_key(|c| (c.num_samples(), c.depth_size(), c.alpha_size())).expect("no GL config"))
            .map_err(e("opening the window"))?;
        let window = window.ok_or("missing window")?;
        // Clicks go through the wallpaper and reach the desktop.
        if self.opts.desktop { window.set_cursor_hittest(false).map_err(|x| x.to_string())? }
        let raw = window.window_handle().map_err(|x| x.to_string())?.as_raw();
        let display = config.display();
        let base = ContextAttributesBuilder::new().with_context_api(ContextApi::Gles(Some(Version::new(2, 0))));
        // A robust context reports its loss instead of showing garbage.
        let robust = base.clone().with_robustness(Robustness::RobustLoseContextOnReset).build(Some(raw));
        let ctx = unsafe { display.create_context(&config, &robust).or_else(|_| display.create_context(&config, &base.build(Some(raw)))) }.map_err(|x| format!("OpenGL ES context: {x}"))?;
        let sattrs = window.build_surface_attributes(Default::default()).map_err(|x| x.to_string())?;
        let surface = unsafe { display.create_window_surface(&config, &sattrs) }.map_err(|x| format!("surface: {x}"))?;
        let context = ctx.make_current(&surface).map_err(|x| x.to_string())?;
        // We set the pace ourselves: a blocking swap would freeze the loop when the window is hidden.
        let _ = surface.set_swap_interval(&context, SwapInterval::DontWait);
        let gl = unsafe { glow::Context::from_loader_function_cstr(|s| display.get_proc_address(s)) };
        let gfx = gfx::Gfx::new(std::sync::Arc::new(gl), self.wall.take().ok_or("wallpaper already loaded")?)?;
        eprintln!("GPU: {}", gfx.renderer());
        self.live = Some(Live { gfx, surface, context, window });
        self.last = Instant::now();
        self.next = self.last;
        self.end = self.opts.duration.map(|s| self.last + Duration::from_secs_f32(s));
        Ok(())
    }

    fn draw(&mut self) -> Result<(), String> {
        let stopped = self.stopped();
        let Some(l) = &mut self.live else { return Ok(()) };
        let now = Instant::now();
        // After a pause, the animation resumes where it was.
        if !stopped { self.clock = (self.clock + (now - self.last).as_secs_f32().min(0.25) * self.speed) % 7200.0 }
        self.last = now;
        let s = l.window.inner_size();
        if s.width == 0 || s.height == 0 { return Ok(()) }
        l.gfx.draw(s.width, s.height, self.clock);
        l.window.pre_present_notify();
        l.surface.swap_buffers(&l.context).map_err(|x| format!("display: {x}"))?;
        if l.gfx.lost() { return Err("graphics context lost".into()) }
        // The new title tells the extension to renew its still copy of the wallpaper.
        if self.opts.desktop && std::mem::take(&mut self.changed) {
            self.changes += 1;
            l.window.set_title(&format!("awall {}", self.changes));
        }
        Ok(())
    }
}

impl ApplicationHandler<Msg> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.live.is_none() {
            if let Err(x) = self.open(el) { self.error = Some(x); el.exit() }
        }
    }

    fn user_event(&mut self, el: &ActiveEventLoop, msg: Msg) {
        match msg {
            Msg::Pause(p) => self.paused = p,
            Msg::Cover(c) => self.covered = c,
            Msg::Quit => return el.exit(),
            Msg::Set(w) => {
                self.speed = w.spd;
                self.period = period(&self.opts, &w);
                self.changed = true;
                match &mut self.live {
                    Some(l) => {
                        if let Err(x) = l.gfx.load(*w) { eprintln!("awall: {x}") }
                        l.window.request_redraw();
                    }
                    None => self.wall = Some(*w),
                }
            }
        }
        self.next = Instant::now();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => if let Err(x) = self.draw() { self.error = Some(x); el.exit() },
            WindowEvent::Occluded(o) => { self.occluded = o; self.next = Instant::now() }
            WindowEvent::Resized(s) => {
                if let (Some(l), Some(w), Some(h)) = (&self.live, NonZeroU32::new(s.width), NonZeroU32::new(s.height)) {
                    l.surface.resize(&l.context, w, h);
                    self.changed = true;
                    l.window.request_redraw();
                }
            }
            WindowEvent::KeyboardInput { event, .. } if !self.opts.desktop && event.state == ElementState::Pressed && !event.repeat => match event.logical_key.as_ref() {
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
            if let (Some(p), Some(l)) = (&self.opts.capture, &mut self.live) {
                let s = l.window.inner_size();
                l.gfx.draw(s.width, s.height, self.opts.duration.unwrap_or(0.0) * self.speed);
                if let Err(x) = l.gfx.capture(p, s.width, s.height) { self.error = Some(format!("capture: {x}")) }
            }
            el.exit();
            return;
        }
        if self.stopped() {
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
