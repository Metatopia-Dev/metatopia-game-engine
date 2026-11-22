use super::gpu_pipeline::Engine3DGpuPipeline;
use super::math_utils::{pick_gizmo_axis, ray_aabb_intersect, screen_to_world_ray};
use super::state::Metatopia3DEngineState;
use super::types::{GizmoAxis, GizmoMode, MeshKind};
use super::ui_editor::draw_engine_editor_ui;
use cgmath::{InnerSpace, Vector3};
use egui::Context;
use std::sync::Arc;
use std::time::Instant;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, Event, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::EventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::WindowBuilder;

pub(crate) fn run_interactive_engine() {
    let event_loop = EventLoop::new().expect("create event loop");
    let window = Arc::new(
        WindowBuilder::new()
            .with_title("Metatopia 3D Game Engine & Editor — Apple Metal / wgpu (2048 PCF Shadows)")
            .with_inner_size(LogicalSize::new(1440.0, 860.0))
            .build(&event_loop)
            .expect("create window"),
    );

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::default());
    let surface = instance.create_surface(window.clone()).expect("create surface");
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: Some(&surface),
        force_fallback_adapter: false,
    }))
    .expect("request adapter");

    let (device, queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("Metatopia 3D Engine Device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
        },
        None,
    ))
    .expect("request device");

    let size = window.inner_size();
    let caps = surface.get_capabilities(&adapter);
    let format = caps
        .formats
        .iter()
        .copied()
        .find(|f| !f.is_srgb())
        .unwrap_or(caps.formats[0]);

    let mut config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width: size.width.max(1),
        height: size.height.max(1),
        present_mode: wgpu::PresentMode::AutoVsync,
        alpha_mode: caps.alpha_modes[0],
        view_formats: vec![],
        desired_maximum_frame_latency: 2,
    };
    surface.configure(&device, &config);

    let mut pipeline = Engine3DGpuPipeline::new(&device, format, config.width, config.height);
    let egui_ctx = Context::default();
    let mut egui_state = egui_winit::State::new(
        egui_ctx.clone(),
        egui::ViewportId::ROOT,
        &window,
        Some(window.scale_factor() as f32),
        None,
    );
    let mut egui_renderer = egui_wgpu::Renderer::new(&device, format, None, 1);
    let mut state = Metatopia3DEngineState::new();

    let start_time = Instant::now();
    let mut last_frame = start_time;
    let mut fps_smooth = 60.0_f32;
    let mut cursor_pos = (640.0_f32, 360.0_f32);
    let mut rmb_down = false;
    let mut lmb_down = false;
    let mut last_mouse: Option<(f32, f32)> = None;
    let mut held_keys = [false; 10];

    let _ = event_loop.run(move |event, target| match event {
        Event::WindowEvent { event: ref we, .. } => {
            let resp = egui_state.on_window_event(&window, we);
            if resp.repaint {
                window.request_redraw();
            }
            if resp.consumed && !matches!(we, WindowEvent::RedrawRequested | WindowEvent::Resized(_)) {
                return;
            }

            match we {
                WindowEvent::CloseRequested => target.exit(),
                WindowEvent::Resized(new_size) => {
                    config.width = new_size.width.max(1);
                    config.height = new_size.height.max(1);
                    surface.configure(&device, &config);
                }
                WindowEvent::KeyboardInput { event: ke, .. } => {
                    let pressed = ke.state == ElementState::Pressed;
                    if let PhysicalKey::Code(code) = ke.physical_key {
                        match code {
                            KeyCode::KeyW | KeyCode::ArrowUp => {
                                held_keys[0] = pressed;
                                if pressed && !state.play_mode && !rmb_down {
                                    state.gizmo_mode = GizmoMode::Translate;
                                }
                            }
                            KeyCode::KeyS | KeyCode::ArrowDown => held_keys[1] = pressed,
                            KeyCode::KeyA | KeyCode::ArrowLeft => held_keys[2] = pressed,
                            KeyCode::KeyD | KeyCode::ArrowRight => held_keys[3] = pressed,
                            KeyCode::Space => held_keys[4] = pressed,
                            KeyCode::KeyF => held_keys[5] = pressed,
                            KeyCode::KeyE if pressed && !state.play_mode => {
                                state.gizmo_mode = GizmoMode::Rotate;
                            }
                            KeyCode::KeyR if pressed && !state.play_mode => {
                                state.gizmo_mode = GizmoMode::Scale;
                            }
                            KeyCode::KeyP if pressed => {
                                if state.play_mode {
                                    state.stop_play_mode();
                                } else {
                                    state.start_play_mode();
                                }
                            }
                            KeyCode::Escape if pressed => {
                                if state.play_mode {
                                    state.stop_play_mode();
                                } else {
                                    target.exit();
                                }
                            }
                            _ => {}
                        }
                    }
                }
                WindowEvent::MouseWheel { delta, .. } => {
                    let scroll = match delta {
                        MouseScrollDelta::LineDelta(_, y) => *y,
                        MouseScrollDelta::PixelDelta(p) => p.y as f32 * 0.02,
                    };
                    state.cam_distance = (state.cam_distance - scroll * 0.9).clamp(3.0, 48.0);
                }
                WindowEvent::MouseInput {
                    state: btn_state,
                    button,
                    ..
                } => {
                    let pressed = *btn_state == ElementState::Pressed;
                    match button {
                        MouseButton::Right => {
                            rmb_down = pressed;
                            last_mouse = None;
                        }
                        MouseButton::Left => {
                            lmb_down = pressed;
                            held_keys[5] = pressed && state.play_mode;
                            if !pressed {
                                state.active_gizmo_axis = GizmoAxis::None;
                                last_mouse = None;
                            } else if !state.play_mode {
                                let screen = (config.width as f32, config.height as f32);
                                let (_, inv_vp) = state.view_proj_matrices(screen.0 / screen.1.max(1.0));
                                let (ro, rd) = screen_to_world_ray(cursor_pos, screen, inv_vp);

                                let mut gizmo_hit = GizmoAxis::None;
                                if let Some(sel_id) = state.selected_id
                                    && let Some(sel) =
                                        state.objects.iter().find(|o| o.id == sel_id && o.alive)
                                {
                                    let cam_dist = (state.camera_eye() - sel.position).magnitude();
                                    gizmo_hit = pick_gizmo_axis(ro, rd, sel.position, cam_dist);
                                }

                                if gizmo_hit != GizmoAxis::None {
                                    state.active_gizmo_axis = gizmo_hit;
                                } else {
                                    let mut best: Option<(u32, f32)> = None;
                                    for obj in &state.objects {
                                        if !obj.alive || obj.kind == MeshKind::ArenaFloor {
                                            continue;
                                        }
                                        let (bmin, bmax) = obj.world_aabb();
                                        if let Some(t) = ray_aabb_intersect(ro, rd, bmin, bmax)
                                            && best.is_none_or(|(_, bt)| t < bt)
                                        {
                                            best = Some((obj.id, t));
                                        }
                                    }
                                    if let Some((id, _)) = best {
                                        state.selected_id = Some(id);
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
                WindowEvent::CursorMoved { position, .. } => {
                    let cur = (position.x as f32, position.y as f32);
                    if let Some(prev) = last_mouse {
                        let dx = cur.0 - prev.0;
                        let dy = cur.1 - prev.1;
                        if rmb_down {
                            state.cam_yaw -= dx * 0.0065;
                            state.cam_pitch = (state.cam_pitch + dy * 0.0065).clamp(0.08, 1.35);
                        } else if lmb_down
                            && !state.play_mode
                            && state.active_gizmo_axis != GizmoAxis::None
                            && let Some(sel_id) = state.selected_id
                            && let Some(obj) = state.objects.iter_mut().find(|o| o.id == sel_id && o.alive)
                        {
                            let delta = (dx - dy) * 0.032;
                            match (state.gizmo_mode, state.active_gizmo_axis) {
                                (GizmoMode::Translate, GizmoAxis::X) => obj.position.x += dx * 0.035,
                                (GizmoMode::Translate, GizmoAxis::Y) => {
                                    obj.position.y = (obj.position.y - dy * 0.035).max(0.2)
                                }
                                (GizmoMode::Translate, GizmoAxis::Z) => obj.position.z += dx * 0.035,
                                (GizmoMode::Rotate, _) => obj.rotation_deg.y += dx * 0.8,
                                (GizmoMode::Scale, GizmoAxis::X) => {
                                    obj.scale.x = (obj.scale.x + delta).clamp(0.3, 4.0)
                                }
                                (GizmoMode::Scale, GizmoAxis::Y) => {
                                    obj.scale.y = (obj.scale.y + delta).clamp(0.3, 4.0)
                                }
                                (GizmoMode::Scale, GizmoAxis::Z) => {
                                    obj.scale.z = (obj.scale.z + delta).clamp(0.3, 4.0)
                                }
                                _ => {}
                            }
                        }
                    }
                    cursor_pos = cur;
                    last_mouse = Some(cur);
                }
                WindowEvent::RedrawRequested => {
                    let now = Instant::now();
                    let dt = (now - last_frame).as_secs_f32().clamp(0.001, 0.05);
                    last_frame = now;
                    fps_smooth = fps_smooth * 0.9 + (1.0 / dt) * 0.1;
                    let elapsed = (now - start_time).as_secs_f32();

                    if rmb_down && !state.play_mode {
                        let fwd = Vector3::new(-state.cam_yaw.sin(), 0.0, -state.cam_yaw.cos()).normalize();
                        let right = Vector3::new(state.cam_yaw.cos(), 0.0, -state.cam_yaw.sin()).normalize();
                        if held_keys[0] {
                            state.cam_target += fwd * 9.0 * dt;
                        }
                        if held_keys[1] {
                            state.cam_target -= fwd * 9.0 * dt;
                        }
                        if held_keys[2] {
                            state.cam_target -= right * 9.0 * dt;
                        }
                        if held_keys[3] {
                            state.cam_target += right * 9.0 * dt;
                        }
                    }

                    state.step_physics_and_gameplay(dt, elapsed, &held_keys);

                    let frame = match surface.get_current_texture() {
                        Ok(f) => f,
                        Err(_) => return,
                    };
                    let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());

                    let raw_input = egui_state.take_egui_input(&window);
                    let full_output = egui_ctx.run(raw_input, |ctx| {
                        draw_engine_editor_ui(ctx, &mut state, fps_smooth, elapsed);
                    });
                    egui_state.handle_platform_output(&window, full_output.platform_output);

                    let paint_jobs = egui_ctx.tessellate(full_output.shapes, full_output.pixels_per_point);
                    let screen_descriptor = egui_wgpu::ScreenDescriptor {
                        size_in_pixels: [config.width, config.height],
                        pixels_per_point: full_output.pixels_per_point,
                    };

                    for (id, delta) in &full_output.textures_delta.set {
                        egui_renderer.update_texture(&device, &queue, *id, delta);
                    }

                    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("3D Frame Command Encoder"),
                    });
                    egui_renderer.update_buffers(
                        &device,
                        &queue,
                        &mut encoder,
                        &paint_jobs,
                        &screen_descriptor,
                    );

                    let uniform = state.build_uniform(config.width as f32, config.height as f32, elapsed);
                    let verts = state.build_vertex_stream(elapsed);
                    pipeline.render_frame(
                        &device,
                        &queue,
                        &mut encoder,
                        &view,
                        &uniform,
                        &verts,
                        &mut egui_renderer,
                        &paint_jobs,
                        &screen_descriptor,
                    );

                    for id in &full_output.textures_delta.free {
                        egui_renderer.free_texture(id);
                    }

                    queue.submit(std::iter::once(encoder.finish()));
                    frame.present();
                    window.request_redraw();
                }
                _ => {}
            }
        }
        Event::AboutToWait => {
            window.request_redraw();
        }
        _ => {}
    });
}
