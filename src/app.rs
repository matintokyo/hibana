//! Window, input, and the frame clock. Drawing is paced by the display.

use std::sync::Arc;
use web_time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, MouseButton, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::audio::Audio;
use crate::draw::Frame;
use crate::gpu::Gpu;
use crate::session::{Edges, Session};

pub fn run() {
    let event_loop = EventLoop::new().expect("event loop");
    event_loop.set_control_flow(ControlFlow::Wait);
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        event_loop.spawn_app(App::new());
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut app = App::new();
        event_loop.run_app(&mut app).expect("run");
    }
}

struct App {
    window: Option<Arc<Window>>,
    gpu: Option<Gpu>,
    session: Option<Session>,
    audio: Audio,
    frame: Frame,
    gpu_rx: Option<std::sync::mpsc::Receiver<Result<Gpu, String>>>,
    last: Option<Instant>,
    edges: Edges,
    /// When the frame's first press came in.
    down_at: Option<Instant>,
    pointer: [f32; 2],
    frames: u32,
    window_max: f32,
    warmup: u32,
    bot: bool,
    saw_touch: bool,
}

impl App {
    fn new() -> Self {
        Self {
            window: None,
            gpu: None,
            session: None,
            audio: Audio::new(),
            frame: Frame::new(),
            gpu_rx: None,
            last: None,
            edges: Edges { down: false, up: false, pos: [0.0, 0.0], escape: false, bot: wants_bot(), hidden: false, down_ago: 0.0, debug: wants("debug=1"), latency_ms: 0.0 },
            down_at: None,
            pointer: [0.0, 0.0],
            frames: 0,
            window_max: 0.0,
            warmup: 0,
            bot: wants_bot(),
            saw_touch: false,
        }
    }

    fn logical(&self) -> (f32, f32) {
        let Some(window) = &self.window else { return (402.0, 874.0) };
        #[cfg(target_arch = "wasm32")]
        {
            use winit::platform::web::WindowExtWebSys;
            if let Some(canvas) = window.canvas() {
                let w = canvas.client_width().max(1) as f32;
                let h = canvas.client_height().max(1) as f32;
                return (w, h);
            }
        }
        let scale = window.scale_factor().clamp(1.0, 3.0);
        let size = window.inner_size();
        let w = (size.width as f64 / scale).max(1.0) as f32;
        let h = (size.height as f64 / scale).max(1.0) as f32;
        (w, h)
    }

    fn frame(&mut self) {
        let Some(window) = self.window.clone() else { return };
        if self.gpu.is_none() {
            if let Some(rx) = &self.gpu_rx {
                if let Ok(result) = rx.try_recv() {
                    match result {
                        Ok(gpu) => {
                            log(&format!("HIBANA ready backend={}", gpu.backend));
                            hide_boot();
                            self.gpu = Some(gpu);
                        }
                        Err(err) => log(&format!("HIBANA gpu error: {err}")),
                    }
                    self.gpu_rx = None;
                }
            }
            if self.gpu.is_none() {
                return;
            }
        }
        let now = Instant::now();
        let mut dt = self.last.map(|t| now.duration_since(t).as_secs_f32()).unwrap_or(1.0 / 60.0);
        self.last = Some(now);
        dt = dt.clamp(0.0, 0.034);
        self.edges.bot = self.bot;
        self.edges.hidden = page_hidden();
        self.edges.pos = self.pointer;
        self.edges.down_ago = self.down_at.map(|t| now.duration_since(t).as_secs_f32()).unwrap_or(0.0);
        self.edges.latency_ms = self.audio.latency_ms();
        let (w, h) = self.logical();
        let (top, bottom) = safe_insets();
        if let Some(session) = &mut self.session {
            session.set_safe(top, bottom);
            let cues = session.update(dt, &self.edges);
            self.audio.set_beat_offset(session.beat_offset_ms());
            self.audio.cues(&cues);
            session.paint(&mut self.frame, w, h);
            let alive = session.alive();
            let score = session.score();
            let perfects = session.perfects();
            self.frames += 1;
            self.warmup += 1;
            let ms = dt * 1000.0;
            if self.warmup > 90 {
                self.window_max = self.window_max.max(ms);
            }
            if self.frames % 120 == 0 {
                let backend = self.gpu.as_ref().map(|g| g.backend.as_str()).unwrap_or("?");
                log(&format!(
                    "HIBANA stat frames={} max_ms={:.2} perfects={perfects} score={score} alive={} backend={backend}",
                    self.frames,
                    self.window_max,
                    if alive { 1 } else { 0 }
                ));
                self.window_max = 0.0;
            }
        }
        if let Some(gpu) = &mut self.gpu {
            if let Some((pw, ph)) = canvas_pixels(&window) {
                gpu.resize(pw, ph);
            }
            gpu.render(&self.frame);
        }
        self.edges.down = false;
        self.down_at = None;
        self.edges.up = false;
        self.edges.escape = false;
    }

    fn pointer(&mut self, physical_x: f64, physical_y: f64) {
        let scale = self.window.as_ref().map(|w| w.scale_factor()).unwrap_or(1.0).max(0.01);
        self.pointer = [(physical_x / scale) as f32, (physical_y / scale) as f32];
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        #[allow(unused_mut)]
        let mut attrs = Window::default_attributes()
            .with_title("HIBANA")
            .with_inner_size(LogicalSize::new(402.0, 874.0));
        #[cfg(target_arch = "wasm32")]
        {
            use winit::platform::web::WindowAttributesExtWebSys;
            attrs = attrs.with_canvas(canvas_element()).with_append(true).with_prevent_default(true);
        }
        let window = Arc::new(event_loop.create_window(attrs).expect("window"));
        #[cfg(target_arch = "wasm32")]
        style_canvas(&window);
        window.request_redraw();
        self.window = Some(window.clone());

        #[cfg(not(target_arch = "wasm32"))]
        {
            let art = crate::atlas::load();
            match pollster::block_on(Gpu::new(window, &art)) {
                Ok(gpu) => {
                    log(&format!("HIBANA ready backend={}", gpu.backend));
                    hide_boot();
                    self.session = Some(Session::new(&art));
                    self.gpu = Some(gpu);
                }
                Err(err) => log(&format!("HIBANA gpu error: {err}")),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let (tx, rx) = std::sync::mpsc::channel();
            self.gpu_rx = Some(rx);
            let art = crate::atlas::load();
            self.session = Some(Session::new(&art));
            wasm_bindgen_futures::spawn_local(async move {
                let gpu = Gpu::new(window, &art).await;
                let _ = tx.send(gpu);
            });
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => self.frame(),
            WindowEvent::Resized(size) => {
                if let Some(gpu) = &mut self.gpu {
                    gpu.resize(size.width, size.height);
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if !self.saw_touch {
                    self.pointer(position.x, position.y);
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                if self.saw_touch {
                    return;
                }
                self.audio.unlock();
                if state == ElementState::Pressed {
                    self.edges.down = true;
                    self.down_at.get_or_insert(Instant::now());
                } else {
                    self.edges.up = true;
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::Touch(touch) => {
                self.saw_touch = true;
                self.pointer(touch.location.x, touch.location.y);
                self.audio.unlock();
                match touch.phase {
                    TouchPhase::Started => {
                        self.edges.down = true;
                        self.down_at.get_or_insert(Instant::now());
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled => self.edges.up = true,
                    TouchPhase::Moved => {}
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::KeyboardInput { event: KeyEvent { physical_key, state, repeat, .. }, .. } => {
                if repeat {
                    return;
                }
                let code = match physical_key {
                    PhysicalKey::Code(code) => code,
                    _ => return,
                };
                if code == KeyCode::Escape && state == ElementState::Pressed {
                    self.edges.escape = true;
                }
                if matches!(code, KeyCode::Space | KeyCode::Enter | KeyCode::ArrowUp | KeyCode::KeyW) {
                    self.audio.unlock();
                    if state == ElementState::Pressed {
                        self.edges.down = true;
                        self.down_at.get_or_insert(Instant::now());
                    } else {
                        self.edges.up = true;
                    }
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

/// Whether the page's address asks for something, like `debug=1`.
fn wants(flag: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|w| w.location().search().ok())
            .map(|s| s.contains(flag))
            .unwrap_or(false)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::env::args().any(|a| a == format!("--{}", flag.trim_end_matches("=1")))
    }
}

fn wants_bot() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|w| w.location().search().ok())
            .map(|s| s.contains("bot=1"))
            .unwrap_or(false)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::env::args().any(|a| a == "--bot")
    }
}

fn page_hidden() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window().and_then(|w| w.document()).map(|d| d.hidden()).unwrap_or(false)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}

fn safe_insets() -> (f32, f32) {
    #[cfg(target_arch = "wasm32")]
    {
        let Some(window) = web_sys::window() else { return (0.0, 0.0) };
        let Some(doc) = window.document() else { return (0.0, 0.0) };
        let Some(el) = doc.get_element_by_id("safe") else { return (0.0, 0.0) };
        let Ok(Some(style)) = window.get_computed_style(&el) else { return (0.0, 0.0) };
        let top = parse_px(&style.get_property_value("padding-top").unwrap_or_default());
        let bottom = parse_px(&style.get_property_value("padding-bottom").unwrap_or_default());
        (top, bottom)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        (0.0, 0.0)
    }
}

#[cfg(target_arch = "wasm32")]
fn parse_px(value: &str) -> f32 {
    value.trim().trim_end_matches("px").parse().unwrap_or(0.0)
}

#[cfg(target_arch = "wasm32")]
fn canvas_element() -> Option<web_sys::HtmlCanvasElement> {
    use wasm_bindgen::JsCast;
    let doc = web_sys::window()?.document()?;
    let canvas = doc.get_element_by_id("glcanvas")?.dyn_into::<web_sys::HtmlCanvasElement>().ok()?;
    Some(canvas)
}

#[cfg(target_arch = "wasm32")]
fn style_canvas(window: &Window) {
    use winit::platform::web::WindowExtWebSys;
    if let Some(canvas) = window.canvas() {
        let style = canvas.style();
        let _ = style.set_property("touch-action", "none");
        let _ = style.set_property("width", "100%");
        let _ = style.set_property("height", "100%");
    }
}

fn canvas_pixels(window: &Window) -> Option<(u32, u32)> {
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::WindowExtWebSys;
        let canvas = window.canvas()?;
        let scale = window.scale_factor().max(1.0);
        let w = (canvas.client_width() as f64 * scale).round().max(1.0) as u32;
        let h = (canvas.client_height() as f64 * scale).round().max(1.0) as u32;
        if canvas.width() != w {
            canvas.set_width(w);
        }
        if canvas.height() != h {
            canvas.set_height(h);
        }
        Some((w, h))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let size = window.inner_size();
        Some((size.width.max(1), size.height.max(1)))
    }
}

fn hide_boot() {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(el) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("msg")) {
            let _ = el.set_attribute("hidden", "");
        }
    }
}

fn log(msg: &str) {
    #[cfg(target_arch = "wasm32")]
    web_sys::console::log_1(&msg.into());
    #[cfg(not(target_arch = "wasm32"))]
    eprintln!("{msg}");
}
