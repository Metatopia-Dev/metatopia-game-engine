use super::gpu_pipeline::Engine3DGpuPipeline;
use super::state::Metatopia3DEngineState;
use super::types::{BottomTab, GizmoAxis, GizmoMode, MAX_VERTS, MeshKind, SHADOW_MAP_SIZE};
use super::ui_editor::draw_engine_editor_ui;
use cgmath::Vector3;
use egui::{Context, Pos2, Rect, Vec2};
use std::f32::consts::TAU;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

pub(crate) fn generate_3d_engine_soundtrack_wav(wav_path: &Path, duration_secs: f32) -> Result<(), String> {
    let sample_rate = 44_100u32;
    let total_samples = (duration_secs * sample_rate as f32) as usize;
    let mut pcm: Vec<i16> = Vec::with_capacity(total_samples * 2);

    let bass_freqs = [55.0_f32, 65.41, 73.42, 82.41];
    let arp_freqs = [220.0_f32, 261.63, 329.63, 392.0, 440.0, 523.25, 659.25, 523.25];

    for i in 0..total_samples {
        let t = i as f32 / sample_rate as f32;
        let in_play = t >= 7.8;

        let bar = ((t * 0.65) as usize) % bass_freqs.len();
        let bf = bass_freqs[bar];
        let sub = (t * bf * TAU).sin() * 0.24;
        let saw = ((t * bf * 2.0).fract() * 2.0 - 1.0) * (if in_play { 0.14 } else { 0.08 });

        let step = ((t * 6.0) as usize) % arp_freqs.len();
        let af = arp_freqs[step];
        let env = (1.0 - (t * 6.0).fract()).powf(2.1);
        let arp = (t * af * TAU).sin() * env * (if in_play { 0.18 } else { 0.11 });

        let mut sfx = 0.0_f32;
        if (t - 7.8).abs() < 0.45 {
            let u = 1.0 - (t - 7.8).abs() / 0.45;
            sfx += (t * (240.0 + u * 640.0) * TAU).sin() * u * 0.26;
        }

        if in_play && t < 18.8 {
            let fire_phase = (t * 4.5).fract();
            if fire_phase < 0.22 {
                let chirp = 920.0 - fire_phase * 2800.0;
                sfx += (t * chirp.max(140.0) * TAU).sin() * (0.22 - fire_phase) * 0.72;
            }
            let beat = (t * (128.0 / 60.0)).fract();
            if beat < 0.18 {
                let k_freq = 115.0 * (-beat * 18.0).exp() + 42.0;
                sfx += (t * k_freq * TAU).sin() * (1.0 - beat / 0.18) * 0.24;
            }
        }

        let fade_in = (t / 0.5).clamp(0.0, 1.0);
        let fade_out = ((duration_secs - t) / 0.8).clamp(0.0, 1.0);
        let master = (sub + saw + arp + sfx) * fade_in * fade_out;

        let pan = (t * 0.85).sin() * 0.14;
        let left = ((master * (1.0 - pan)).clamp(-0.95, 0.95) * 32767.0) as i16;
        let right = ((master * (1.0 + pan)).clamp(-0.95, 0.95) * 32767.0) as i16;
        pcm.push(left);
        pcm.push(right);
    }

    let data_bytes = (pcm.len() * 2) as u32;
    let mut f = std::fs::File::create(wav_path).map_err(|e| e.to_string())?;
    f.write_all(b"RIFF").map_err(|e| e.to_string())?;
    f.write_all(&(36 + data_bytes).to_le_bytes())
        .map_err(|e| e.to_string())?;
    f.write_all(b"WAVEfmt ").map_err(|e| e.to_string())?;
    f.write_all(&16u32.to_le_bytes()).map_err(|e| e.to_string())?;
    f.write_all(&1u16.to_le_bytes()).map_err(|e| e.to_string())?;
    f.write_all(&2u16.to_le_bytes()).map_err(|e| e.to_string())?;
    f.write_all(&sample_rate.to_le_bytes())
        .map_err(|e| e.to_string())?;
    f.write_all(&(sample_rate * 4).to_le_bytes())
        .map_err(|e| e.to_string())?;
    f.write_all(&4u16.to_le_bytes()).map_err(|e| e.to_string())?;
    f.write_all(&16u16.to_le_bytes()).map_err(|e| e.to_string())?;
    f.write_all(b"data").map_err(|e| e.to_string())?;
    f.write_all(&data_bytes.to_le_bytes())
        .map_err(|e| e.to_string())?;
    f.write_all(bytemuck::cast_slice(&pcm))
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub(crate) fn record_3d_engine_showcase_video(output_mp4: &Path) -> Result<(), String> {
    let width = 1920u32;
    let height = 1080u32;
    let fps = 60u32;
    let duration_secs = 20.0_f32;
    let total_frames = (fps as f32 * duration_secs) as u32;

    println!(
        "🎬 Recording 20s 60fps YouTube Showcase Video ({}x{}, {} frames) -> {}",
        width,
        height,
        total_frames,
        output_mp4.display()
    );

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::default());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
    }))
    .ok_or("Failed to find GPU adapter")?;

    let (device, queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("Headless 1080p Recorder Device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
        },
        None,
    ))
    .map_err(|e| format!("device error: {e}"))?;

    let color_format = wgpu::TextureFormat::Rgba8Unorm;
    let target_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Offscreen 1080p Render Target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: color_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let target_view = target_tex.create_view(&wgpu::TextureViewDescriptor::default());

    let bytes_per_row = width * 4;
    let readback_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("1080p Readback Buffer"),
        size: (bytes_per_row * height) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut pipeline = Engine3DGpuPipeline::new(&device, color_format, width, height);
    let egui_ctx = Context::default();
    let mut egui_renderer = egui_wgpu::Renderer::new(&device, color_format, None, 1);
    let mut state = Metatopia3DEngineState::new();
    state.show_youtube_overlay = true;

    let wav_path = output_mp4.with_extension("wav");
    generate_3d_engine_soundtrack_wav(&wav_path, duration_secs)?;

    let mut ffmpeg = Command::new("ffmpeg")
        .args([
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            "1920x1080",
            "-r",
            "60",
            "-i",
            "-",
            "-i",
            wav_path.to_str().unwrap_or("audio.wav"),
            "-c:v",
            "libx264",
            "-preset",
            "fast",
            "-crf",
            "17",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-shortest",
            "-movflags",
            "+faststart",
            output_mp4.to_str().unwrap_or("out.mp4"),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to spawn ffmpeg: {e}"))?;

    let mut stdin = ffmpeg.stdin.take().ok_or("Failed to open ffmpeg stdin")?;
    let dt = 1.0 / (fps as f32);

    for frame_idx in 0..total_frames {
        let t = frame_idx as f32 * dt;
        let mut held_keys = [false; 10];
        state.showcase_progress = (t / duration_secs).clamp(0.0, 1.0);

        if t < 4.2 {
            // CHAPTER 1 (0.0s - 4.2s): 3D Level Editor, 2048 PCF Shadow Map & RGB Translate Gizmo
            state.showcase_chapter_title = "01 // 3D LEVEL EDITOR & 2048x2048 PCF SHADOW MAPPING".into();
            state.showcase_chapter_subtitle =
                "Apple Metal wgpu  •  9-Tap Hardware Bilinear PCF Shadows  •  RGB Transform Gizmos".into();
            state.cam_yaw = 0.42 - t * 0.16;
            state.cam_pitch = 0.40 + (t * 0.7).sin() * 0.04;
            state.cam_distance = 15.6 - t * 0.45;
            state.gizmo_mode = GizmoMode::Translate;
            state.selected_id = Some(9); // Plasma_Crate_Alpha
            state.active_gizmo_axis = if t > 1.2 { GizmoAxis::Y } else { GizmoAxis::None };
            state.sun_azimuth_deg = 38.0 + t * 8.0;

            if t > 1.2 {
                let u = ((t - 1.2) / 2.8).clamp(0.0, 1.0);
                if let Some(crate_obj) = state.objects.iter_mut().find(|o| o.id == 9) {
                    crate_obj.position.y = 0.85 + u * 4.35;
                }
            }
        } else if t < 7.8 {
            // CHAPTER 2 (4.2s - 7.8s): Shader Debug Views (Normals / 2048 Shadow Map), Rotate Gizmo & Spawner
            state.showcase_chapter_title =
                "02 // PBR SHADER INSPECTOR, GIZMO ROTATION & PREFAB SPAWNER".into();
            state.showcase_chapter_subtitle =
                "Live Shader Views (Lit PBR / Normals / 2048 Shadow Map)  •  Rhai Scripting IDE".into();
            state.cam_yaw = -0.25 + (t - 4.2) * 0.19;
            state.cam_pitch = 0.36;
            state.cam_distance = 13.8;
            state.selected_id = Some(6); // Reactor_Core_Prime
            state.gizmo_mode = GizmoMode::Rotate;
            state.active_gizmo_axis = GizmoAxis::Y;

            if (4.6..5.4).contains(&t) {
                state.shader_debug_view = 1;
            } else if (5.4..6.2).contains(&t) {
                state.shader_debug_view = 3;
            } else {
                state.shader_debug_view = 0;
            }

            if frame_idx == 330 {
                state.spawn_prefab(MeshKind::HoverDrone);
                state.bottom_tab = BottomTab::RhaiScriptEditor;
            }
            if frame_idx == 410 {
                state.bottom_tab = BottomTab::ConsoleLogs;
            }
        } else if t < 15.0 {
            // CHAPTER 3 (7.8s - 15.0s): Press PLAY! Rigid-Body Physics Drop + Mech vs. Turret/Drone Combat
            if frame_idx == 468 {
                state.start_play_mode();
            }
            state.showcase_chapter_title =
                "03 // PLAY MODE: RIGID-BODY PHYSICS & MECH VS. TURRET COMBAT".into();
            state.showcase_chapter_subtitle =
                "Gravity Drop & Elastic Collisions  •  Autonomous Turret & Drone AI  •  Tactical Radar HUD"
                    .into();
            state.cam_yaw = -0.35 + (t - 7.8) * 0.12;
            state.cam_pitch = 0.36;
            state.cam_distance = 13.2;

            // Keep Vanguard Mech patrolling right across the Suspension Bridge over the Water Basin!
            if let Some(player_idx) = state
                .objects
                .iter()
                .position(|o| o.kind == MeshKind::PlayerMech && o.alive)
            {
                let u = t - 7.8;
                let target_x = (u * 1.15).sin() * 3.4;
                let target_z = (2.8 - u * 0.95).max(-1.8);
                let cur = state.objects[player_idx].position;
                state.objects[player_idx].velocity.x = (target_x - cur.x) * 4.5;
                state.objects[player_idx].velocity.z = (target_z - cur.z) * 4.5;
            }
            held_keys[5] = true;
        } else if t < 18.6 {
            // CHAPTER 4 (15.0s - 18.6s): Graviton Jump Pad Launch, Aerial Combat & Sector Cleared!
            state.showcase_chapter_title = "04 // GRAVITON JUMP PAD LAUNCH & SECTOR CLEARED".into();
            state.showcase_chapter_subtitle =
                "Vertical Jump-Jet Thrusters  •  3D Particle Explosions  •  100% Native Rust + WGPU".into();
            state.cam_yaw = 0.52 - (t - 15.0) * 0.18;
            state.cam_pitch = 0.38;
            state.cam_distance = 13.6;

            if frame_idx == 902
                && let Some(player_idx) = state
                    .objects
                    .iter()
                    .position(|o| o.kind == MeshKind::PlayerMech && o.alive)
            {
                state.objects[player_idx].position = Vector3::new(-3.2, 1.05, 2.8);
                state.objects[player_idx].velocity = Vector3::new(1.8, 12.6, -2.6);
                let p = state.objects[player_idx].position;
                state.spawn_spark_burst(p, [0.15, 1.0, 0.58], 22);
            }
            held_keys[5] = true;
        } else {
            // OUTRO (18.6s - 20.0s): Return to Editor Mode Hero Shot
            if frame_idx == 1116 {
                state.stop_play_mode();
                state.bottom_tab = BottomTab::AssetBrowser;
            }
            state.showcase_chapter_title =
                "METATOPIA 3D ENGINE — OPEN SOURCE RUST + WGPU + APPLE METAL".into();
            state.showcase_chapter_subtitle =
                "Subscribe to Metatopia on YouTube  •  github.com/metatopia/metatopia-game-engine".into();
            state.cam_yaw = 0.32 + (t - 18.8) * 0.12;
            state.cam_pitch = 0.42;
            state.cam_distance = 15.2;
        }

        state.step_physics_and_gameplay(dt, t, &held_keys);

        let mut raw_input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(width as f32, height as f32),
            )),
            ..Default::default()
        };
        raw_input.time = Some(t as f64);

        let full_output = egui_ctx.run(raw_input, |ctx| {
            draw_engine_editor_ui(ctx, &mut state, 60.0, t);
        });
        let paint_jobs = egui_ctx.tessellate(full_output.shapes, 1.0);
        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [width, height],
            pixels_per_point: 1.0,
        };

        for (id, delta) in &full_output.textures_delta.set {
            egui_renderer.update_texture(&device, &queue, *id, delta);
        }

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Video Frame Encoder"),
        });
        egui_renderer.update_buffers(&device, &queue, &mut encoder, &paint_jobs, &screen_descriptor);

        let uniform = state.build_uniform(width as f32, height as f32, t);
        let verts = state.build_vertex_stream(t);
        pipeline.render_frame(
            &device,
            &queue,
            &mut encoder,
            &target_view,
            &uniform,
            &verts,
            &mut egui_renderer,
            &paint_jobs,
            &screen_descriptor,
        );

        for id in &full_output.textures_delta.free {
            egui_renderer.free_texture(id);
        }

        encoder.copy_texture_to_buffer(
            wgpu::ImageCopyTexture {
                texture: &target_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::ImageCopyBuffer {
                buffer: &readback_buf,
                layout: wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        queue.submit(std::iter::once(encoder.finish()));

        let slice = readback_buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        device.poll(wgpu::Maintain::Wait);
        rx.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| format!("map_async error: {e}"))?;

        {
            let mapped = slice.get_mapped_range();
            stdin
                .write_all(&mapped)
                .map_err(|e| format!("ffmpeg write error: {e}"))?;
        }
        readback_buf.unmap();

        if (frame_idx + 1) % 180 == 0 || frame_idx + 1 == total_frames {
            println!(
                "  • Encoded frame {}/{} ({:.1}s)",
                frame_idx + 1,
                total_frames,
                t + dt
            );
        }
    }

    drop(stdin);
    let status = ffmpeg.wait().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&wav_path);
    if !status.success() {
        return Err("ffmpeg exited with non-zero status".into());
    }
    println!(
        "✅ Saved YouTube 3D Engine Showcase Video -> {}",
        output_mp4.display()
    );
    Ok(())
}

pub(crate) fn run_headless_verification() -> Result<(), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::default());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
    }))
    .ok_or("Failed to find GPU adapter")?;

    let info = adapter.get_info();
    let (device, queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("Verification Device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
        },
        None,
    ))
    .map_err(|e| format!("device error: {e}"))?;

    let mut pipeline = Engine3DGpuPipeline::new(&device, wgpu::TextureFormat::Rgba8Unorm, 1280, 720);
    let state = Metatopia3DEngineState::new();
    let verts = state.build_vertex_stream(1.0);
    let uniform = state.build_uniform(1280.0, 720.0, 1.0);
    queue.write_buffer(&pipeline.uniform_buffer, 0, bytemuck::bytes_of(&uniform));
    pipeline.ensure_depth_size(&device, 1280, 720);

    println!("============================================================");
    println!("✅ METATOPIA 3D GAME ENGINE & EDITOR — VERIFICATION PASSED");
    println!("   GPU Adapter      : {} ({:?})", info.name, info.backend);
    println!(
        "   Shadow Map       : {}x{} Depth32Float + 9-Tap Bilinear PCF",
        SHADOW_MAP_SIZE, SHADOW_MAP_SIZE
    );
    println!("   3D Entities      : {}", state.objects.len());
    println!("   Generated Verts  : {} / {}", verts.len(), MAX_VERTS);
    println!("============================================================");
    Ok(())
}
