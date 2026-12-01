//! Metatopia portal explorer for the browser: `wasm32-unknown-unknown` + WebGPU.
//!
//! Runs the engine's own code, not a port: [`PortalExplorer`] (CPU manifold, zero-seam portal
//! crossing) compiled to wasm, feeding `shaders/hyperbolic_portal_benchmark.wgsl` unchanged.
//! The platform-neutral pieces (key mapping, HUD labels) live outside the wasm-only module so
//! they are unit-tested natively.

use metatopia_engine::manifold::ChartId;
use metatopia_engine::portal_explorer::{BenchmarkScene, ExplorerInput};

/// Held-key state, keyed by `KeyboardEvent.code`.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Keys {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
}

/// What a key press asks for beyond movement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    Move,
    Scene(BenchmarkScene),
    CurvatureUp,
    CurvatureDown,
    Ignored,
}

impl Keys {
    /// Update held state for `code` and return the key's action.
    pub fn apply(&mut self, code: &str, down: bool) -> KeyAction {
        let slot = match code {
            "KeyW" | "ArrowUp" => &mut self.forward,
            "KeyS" | "ArrowDown" => &mut self.back,
            "KeyA" | "ArrowLeft" => &mut self.left,
            "KeyD" | "ArrowRight" => &mut self.right,
            "Space" => &mut self.up,
            "ShiftLeft" | "ShiftRight" => &mut self.down,
            _ if !down => return KeyAction::Ignored,
            "Digit1" | "Digit2" | "Digit3" | "Digit4" | "Digit5" | "Digit6" => {
                let n = code.as_bytes()[5] - b'1';
                return KeyAction::Scene(BenchmarkScene::from_index(n as u32));
            }
            "BracketRight" | "Equal" => return KeyAction::CurvatureUp,
            "BracketLeft" | "Minus" => return KeyAction::CurvatureDown,
            _ => return KeyAction::Ignored,
        };
        *slot = down;
        KeyAction::Move
    }

    pub fn to_input(self, look: (f32, f32)) -> ExplorerInput {
        ExplorerInput {
            forward: self.forward,
            back: self.back,
            left: self.left,
            right: self.right,
            up: self.up,
            down: self.down,
            look,
        }
    }
}

/// Human label for a chart in a scene (matches `build_benchmark_manifold`).
pub fn chart_label(scene: BenchmarkScene, chart: ChartId) -> &'static str {
    if scene == BenchmarkScene::KerrErgosphereHorizon {
        return match chart.0 {
            0 => "Kerr Ergosphere",
            1 => "r₊ Horizon",
            2 => "Photon Sphere",
            3 => "Lense–Thirring",
            _ => "?",
        };
    }
    let klein = scene == BenchmarkScene::KleinBottleTorusLabyrinth;
    match (chart.0, klein) {
        (0, _) => "E³ Euclidean",
        (1, false) => "H³ Hyperbolic",
        (2, false) => "S³ Spherical",
        (3, false) => "Escher Twisted",
        (1, true) => "K³ Klein Bottle",
        (2, true) => "T³ 3-Torus",
        (3, true) => "H³ Hyperbolic",
        _ => "?",
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::{KeyAction, Keys, chart_label};
    use metatopia_engine::portal_explorer::{BenchmarkScene, PORTAL_SHADER_WGSL, PortalExplorer};
    use std::cell::RefCell;
    use std::rc::Rc;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::*;
    use web_sys::{HtmlCanvasElement, KeyboardEvent, MouseEvent};

    /// Self-rescheduling requestAnimationFrame callback slot.
    type FrameCallback = Rc<RefCell<Option<Closure<dyn FnMut()>>>>;

    const LOOK_SENSITIVITY: f32 = 0.0025;
    const MAX_PIXEL_RATIO: f64 = 1.5;

    struct Gpu {
        surface: wgpu::Surface<'static>,
        device: wgpu::Device,
        queue: wgpu::Queue,
        config: wgpu::SurfaceConfiguration,
        view_format: wgpu::TextureFormat,
        pipeline: wgpu::RenderPipeline,
        uniform_buffer: wgpu::Buffer,
        bind_group: wgpu::BindGroup,
    }

    struct App {
        gpu: Gpu,
        explorer: PortalExplorer,
        keys: Keys,
        look: (f32, f32),
        canvas: HtmlCanvasElement,
        hud: Option<web_sys::Element>,
        start_ms: f64,
        last_ms: f64,
        fps: f32,
        hud_timer: f32,
    }

    fn window() -> web_sys::Window {
        web_sys::window().expect("no window")
    }

    fn now_ms() -> f64 {
        window().performance().map(|p| p.now()).unwrap_or(0.0)
    }

    fn set_status(text: &str) {
        if let Some(el) = window().document().and_then(|d| d.get_element_by_id("status")) {
            el.set_text_content(Some(text));
        }
    }

    #[wasm_bindgen(start)]
    pub fn start() {
        console_error_panic_hook::set_once();
        wasm_bindgen_futures::spawn_local(async {
            if let Err(e) = run().await {
                set_status(&format!("Failed to start: {e}"));
                web_sys::console::error_1(&JsValue::from_str(&e));
            }
        });
    }

    fn canvas_pixel_size(canvas: &HtmlCanvasElement) -> (u32, u32) {
        let ratio = window().device_pixel_ratio().min(MAX_PIXEL_RATIO);
        let w = (canvas.client_width() as f64 * ratio).round().max(1.0) as u32;
        let h = (canvas.client_height() as f64 * ratio).round().max(1.0) as u32;
        (w, h)
    }

    async fn init_gpu(canvas: &HtmlCanvasElement) -> Result<Gpu, String> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::BROWSER_WEBGPU,
            ..Default::default()
        });
        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
            .map_err(|e| format!("create_surface: {e}"))?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .ok_or("WebGPU is not available in this browser (try Chrome/Edge 113+ or Safari 26+)")?;
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("portal-device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
                    memory_hints: wgpu::MemoryHints::default(),
                },
                None,
            )
            .await
            .map_err(|e| format!("request_device: {e}"))?;

        let (w, h) = canvas_pixel_size(canvas);
        canvas.set_width(w);
        canvas.set_height(h);
        let mut config = surface
            .get_default_config(&adapter, w, h)
            .ok_or("surface not supported by adapter")?;
        // The shader writes linear colour and relies on an sRGB target (as on native Metal/Vulkan).
        // WebGPU canvases are non-sRGB, so render through an sRGB view of the same texture.
        let view_format = config.format.add_srgb_suffix();
        config.view_formats = vec![view_format];
        surface.configure(&device, &config);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hyperbolic_portal_benchmark.wgsl"),
            source: wgpu::ShaderSource::Wgsl(PORTAL_SHADER_WGSL.into()),
        });
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("portal-uniform"),
            size: std::mem::size_of::<metatopia_engine::portal_explorer::PortalBenchmarkUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("portal-raymarch"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(view_format.into())],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        Ok(Gpu {
            surface,
            device,
            queue,
            config,
            view_format,
            pipeline,
            uniform_buffer,
            bind_group,
        })
    }

    impl App {
        fn frame(&mut self) {
            let now = now_ms();
            let dt = (((now - self.last_ms) / 1000.0) as f32).clamp(0.0, 0.1);
            self.last_ms = now;
            let elapsed = ((now - self.start_ms) / 1000.0) as f32;
            if dt > 0.0 {
                self.fps = self.fps * 0.92 + (1.0 / dt) * 0.08;
            }

            let (w, h) = canvas_pixel_size(&self.canvas);
            if (w, h) != (self.gpu.config.width, self.gpu.config.height) {
                self.canvas.set_width(w);
                self.canvas.set_height(h);
                self.gpu.config.width = w;
                self.gpu.config.height = h;
                self.gpu.surface.configure(&self.gpu.device, &self.gpu.config);
            }

            let look = std::mem::take(&mut self.look);
            let input = self.keys.to_input(look);
            self.explorer.step(&input, dt, elapsed, w, h);

            self.hud_timer -= dt;
            if self.hud_timer <= 0.0 {
                self.hud_timer = 0.25;
                if let Some(hud) = &self.hud {
                    let ex = &self.explorer;
                    hud.set_text_content(Some(&format!(
                        "{} · chart {} · κ {:+.2} · crossings {} · {:.0} fps",
                        ex.scene.name(),
                        chart_label(ex.scene, ex.active_chart),
                        ex.curvature_k,
                        ex.crossings,
                        self.fps
                    )));
                }
            }

            let gpu = &self.gpu;
            gpu.queue
                .write_buffer(&gpu.uniform_buffer, 0, bytemuck::bytes_of(&self.explorer.uniform));
            let frame = match gpu.surface.get_current_texture() {
                Ok(f) => f,
                Err(_) => {
                    gpu.surface.configure(&gpu.device, &gpu.config);
                    return;
                }
            };
            let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
                format: Some(gpu.view_format),
                ..Default::default()
            });
            let mut encoder = gpu
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&gpu.pipeline);
                pass.set_bind_group(0, &gpu.bind_group, &[]);
                pass.draw(0..6, 0..1);
            }
            gpu.queue.submit(Some(encoder.finish()));
            frame.present();
        }
    }

    fn listen<E: JsCast + wasm_bindgen::convert::FromWasmAbi + 'static>(
        target: &web_sys::EventTarget,
        event: &str,
        f: impl FnMut(E) + 'static,
    ) -> Result<(), String> {
        let closure = Closure::<dyn FnMut(E)>::new(f);
        target
            .add_event_listener_with_callback(event, closure.as_ref().unchecked_ref())
            .map_err(|_| format!("addEventListener({event})"))?;
        closure.forget();
        Ok(())
    }

    async fn run() -> Result<(), String> {
        let document = window().document().ok_or("no document")?;
        let canvas: HtmlCanvasElement = document
            .get_element_by_id("portal-canvas")
            .ok_or("missing <canvas id=\"portal-canvas\">")?
            .dyn_into()
            .map_err(|_| "#portal-canvas is not a canvas")?;

        set_status("Starting WebGPU…");
        let gpu = init_gpu(&canvas).await?;
        set_status("");

        let start = now_ms();
        let app = Rc::new(RefCell::new(App {
            gpu,
            explorer: PortalExplorer::new(BenchmarkScene::ImpossibleCorridorLoop),
            keys: Keys::default(),
            look: (0.0, 0.0),
            canvas: canvas.clone(),
            hud: document.get_element_by_id("hud"),
            start_ms: start,
            last_ms: start,
            fps: 60.0,
            hud_timer: 0.0,
        }));

        let win: web_sys::EventTarget = window().into();
        for (event, down) in [("keydown", true), ("keyup", false)] {
            let app = app.clone();
            listen::<KeyboardEvent>(&win, event, move |e| {
                let mut a = app.borrow_mut();
                let action = a.keys.apply(&e.code(), down);
                // Auto-repeat would re-trigger scene resets and curvature steps every ~30 ms
                if e.repeat() && action != KeyAction::Move {
                    e.prevent_default();
                    return;
                }
                match action {
                    KeyAction::Ignored => return,
                    KeyAction::Scene(s) => a.explorer.set_scene(s),
                    KeyAction::CurvatureUp => {
                        a.explorer.curvature_k = (a.explorer.curvature_k + 0.15).min(2.0)
                    }
                    KeyAction::CurvatureDown => {
                        a.explorer.curvature_k = (a.explorer.curvature_k - 0.15).max(-2.0)
                    }
                    KeyAction::Move => {}
                }
                e.prevent_default();
            })?;
        }
        {
            // Focus loss swallows keyup events: release all held keys so the camera doesn't drift
            let app = app.clone();
            listen::<web_sys::Event>(&win, "blur", move |_| {
                app.borrow_mut().keys = Keys::default();
            })?;
        }
        {
            let c = canvas.clone();
            listen::<MouseEvent>(&canvas.clone().into(), "click", move |_| {
                c.request_pointer_lock();
            })?;
        }
        {
            let app = app.clone();
            let doc = document.clone();
            listen::<MouseEvent>(&win, "mousemove", move |e| {
                if doc.pointer_lock_element().is_some() {
                    let mut a = app.borrow_mut();
                    a.look.0 += e.movement_x() as f32 * LOOK_SENSITIVITY;
                    a.look.1 -= e.movement_y() as f32 * LOOK_SENSITIVITY;
                }
            })?;
        }

        // requestAnimationFrame loop
        let tick: FrameCallback = Rc::new(RefCell::new(None));
        let tick_ref = tick.clone();
        *tick_ref.borrow_mut() = Some(Closure::new(move || {
            app.borrow_mut().frame();
            if let Some(cb) = tick.borrow().as_ref() {
                let _ = window().request_animation_frame(cb.as_ref().unchecked_ref());
            }
        }));
        if let Some(cb) = tick_ref.borrow().as_ref() {
            window()
                .request_animation_frame(cb.as_ref().unchecked_ref())
                .map_err(|_| "requestAnimationFrame failed")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movement_keys_toggle_held_state() {
        let mut k = Keys::default();
        assert_eq!(k.apply("KeyW", true), KeyAction::Move);
        assert_eq!(k.apply("ShiftLeft", true), KeyAction::Move);
        assert!(k.forward && k.down);
        k.apply("KeyW", false);
        assert!(!k.forward);
        let input = k.to_input((0.1, -0.2));
        assert!(input.down && !input.forward);
        assert_eq!(input.look, (0.1, -0.2));
    }

    #[test]
    fn digit_keys_select_scenes_on_press_only() {
        let mut k = Keys::default();
        assert_eq!(
            k.apply("Digit4", true),
            KeyAction::Scene(BenchmarkScene::RecursiveMirrorTunnel)
        );
        assert_eq!(
            k.apply("Digit1", true),
            KeyAction::Scene(BenchmarkScene::ImpossibleCorridorLoop)
        );
        assert_eq!(k.apply("Digit4", false), KeyAction::Ignored);
        assert_eq!(k.apply("KeyQ", true), KeyAction::Ignored);
        assert_eq!(k.apply("BracketRight", true), KeyAction::CurvatureUp);
    }

    #[test]
    fn chart_labels_follow_scene_topology() {
        let corridor = BenchmarkScene::ImpossibleCorridorLoop;
        let klein = BenchmarkScene::KleinBottleTorusLabyrinth;
        assert_eq!(chart_label(corridor, ChartId(1)), "H³ Hyperbolic");
        assert_eq!(chart_label(klein, ChartId(1)), "K³ Klein Bottle");
        assert_eq!(chart_label(klein, ChartId(0)), "E³ Euclidean");
        let kerr = BenchmarkScene::KerrErgosphereHorizon;
        let mut k = Keys::default();
        assert_eq!(k.apply("Digit6", true), KeyAction::Scene(kerr));
        assert_eq!(chart_label(kerr, ChartId(0)), "Kerr Ergosphere");
        assert_eq!(chart_label(kerr, ChartId(3)), "Lense–Thirring");
    }
}
