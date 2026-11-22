use super::state::Metatopia3DEngineState;
use super::types::{BottomTab, GizmoMode, MeshKind};
use super::ui_overlays::draw_3d_viewport_overlays;
use egui::{Color32, Context, RichText, Vec2};

pub(crate) fn draw_engine_editor_ui(ctx: &Context, state: &mut Metatopia3DEngineState, fps: f32, time: f32) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = Color32::from_rgba_unmultiplied(15, 19, 27, 245);
    visuals.panel_fill = Color32::from_rgba_unmultiplied(15, 19, 27, 242);
    ctx.set_visuals(visuals);

    // 1. TOP TOOLBAR
    egui::TopBottomPanel::top("top_editor_toolbar")
        .exact_height(44.0)
        .frame(
            egui::Frame::none()
                .fill(Color32::from_rgb(13, 17, 24))
                .inner_margin(egui::Margin::symmetric(12.0, 6.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(
                    RichText::new("◆ METATOPIA 3D ENGINE")
                        .strong()
                        .size(15.0)
                        .color(Color32::from_rgb(75, 210, 255)),
                );
                ui.separator();

                ui.label(RichText::new("Gizmo:").size(12.0).color(Color32::GRAY));
                if ui
                    .selectable_label(state.gizmo_mode == GizmoMode::Translate, "✢ Move (W)")
                    .clicked()
                {
                    state.gizmo_mode = GizmoMode::Translate;
                }
                if ui
                    .selectable_label(state.gizmo_mode == GizmoMode::Rotate, "↻ Rotate (E)")
                    .clicked()
                {
                    state.gizmo_mode = GizmoMode::Rotate;
                }
                if ui
                    .selectable_label(state.gizmo_mode == GizmoMode::Scale, "⤢ Scale (R)")
                    .clicked()
                {
                    state.gizmo_mode = GizmoMode::Scale;
                }

                ui.separator();
                ui.checkbox(&mut state.show_grid, "3D Grid");

                ui.separator();
                for (mode_id, label) in [(0, "Lit PBR"), (1, "Normals"), (3, "2048 PCF Map")] {
                    if ui
                        .selectable_label(state.shader_debug_view == mode_id, label)
                        .clicked()
                    {
                        state.shader_debug_view = mode_id;
                    }
                }

                ui.add_space(16.0);
                let play_btn = egui::Button::new(
                    RichText::new(if state.play_mode {
                        "⏹ STOP (Restore Editor)"
                    } else {
                        "▶ PLAY 3D GAME"
                    })
                    .strong()
                    .size(13.5)
                    .color(if state.play_mode {
                        Color32::from_rgb(255, 115, 115)
                    } else {
                        Color32::from_rgb(95, 250, 155)
                    }),
                )
                .min_size(Vec2::new(155.0, 28.0));

                if ui.add(play_btn).clicked() {
                    if state.play_mode {
                        state.stop_play_mode();
                    } else {
                        state.start_play_mode();
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("Apple Metal • {:5.1} FPS • 2048 PCF Shadows", fps))
                            .monospace()
                            .size(11.5)
                            .color(Color32::from_rgb(125, 225, 170)),
                    );
                });
            });
        });

    // 2. BOTTOM DOCK
    egui::TopBottomPanel::bottom("bottom_editor_dock")
        .exact_height(150.0)
        .frame(egui::Frame::none().fill(Color32::from_rgb(13, 17, 24)).inner_margin(egui::Margin::symmetric(12.0, 8.0)))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.selectable_label(state.bottom_tab == BottomTab::AssetBrowser, "📦 3D Prefab & Asset Browser").clicked() {
                    state.bottom_tab = BottomTab::AssetBrowser;
                }
                if ui.selectable_label(state.bottom_tab == BottomTab::ConsoleLogs, "🖥 Engine Telemetry Console").clicked() {
                    state.bottom_tab = BottomTab::ConsoleLogs;
                }
                if ui.selectable_label(state.bottom_tab == BottomTab::RhaiScriptEditor, "📜 Live Rhai Script IDE").clicked() {
                    state.bottom_tab = BottomTab::RhaiScriptEditor;
                }
                ui.separator();
                ui.label(
                    RichText::new("LMB: Pick & Drag 3D RGB Gizmo  |  RMB Drag: Orbit 3D Camera  |  Play Mode: WASD + Space + LMB/F Fire")
                        .size(11.0)
                        .color(Color32::from_rgb(140, 165, 200)),
                );
            });
            ui.separator();

            match state.bottom_tab {
                BottomTab::AssetBrowser => {
                    ui.horizontal_wrapped(|ui| {
                        let prefabs = [
                            ("📦 Rigid-Body Crate", MeshKind::PhysicsCrate, Color32::from_rgb(245, 145, 55)),
                            ("🛸 Hover-Drone AI", MeshKind::HoverDrone, Color32::from_rgb(245, 75, 90)),
                            ("🗼 Defense Turret", MeshKind::TurretTower, Color32::from_rgb(255, 130, 60)),
                            ("⛩ Portal Archway", MeshKind::SciFiArchway, Color32::from_rgb(135, 185, 245)),
                            ("⚛ Neon Reactor Core", MeshKind::EnergyCore, Color32::from_rgb(60, 225, 255)),
                            ("🏛 Titanium Pillar", MeshKind::CyberPillar, Color32::from_rgb(155, 175, 210)),
                            ("⚡ Graviton Jump Pad", MeshKind::JumpPad, Color32::from_rgb(65, 245, 145)),
                            ("🧱 Tactical Step Deck", MeshKind::StepPlatform, Color32::from_rgb(130, 165, 220)),
                            ("✨ Plasma Orb Pickup", MeshKind::PlasmaOrb, Color32::from_rgb(255, 215, 65)),
                        ];
                        for (title, kind, tint) in prefabs {
                            let btn = egui::Button::new(RichText::new(title).strong().size(12.2).color(tint))
                                .min_size(Vec2::new(150.0, 68.0));
                            if ui.add(btn).clicked() {
                                state.spawn_prefab(kind);
                            }
                        }
                    });
                }
                BottomTab::ConsoleLogs => {
                    egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                        for line in &state.console_logs {
                            ui.label(RichText::new(line).monospace().size(11.5).color(Color32::from_rgb(185, 215, 245)));
                        }
                    });
                }
                BottomTab::RhaiScriptEditor => {
                    ui.horizontal(|ui| {
                        if ui.button("⚡ Compile & Hot-Reload Rhai Script").clicked() {
                            match state.script_engine.compile(&state.script_source) {
                                Ok(ast) => {
                                    state.script_ast = Some(ast);
                                    state.log("[RHAI] Compiled & hot-reloaded live Rhai script AST successfully.");
                                }
                                Err(err) => {
                                    state.log(format!("[RHAI ERROR] {}", err));
                                }
                            }
                        }
                        ui.label(
                            RichText::new(format!(
                                "Live Emissive Boost: {:.2}x",
                                state.script_entity.emissive
                            ))
                            .monospace()
                            .size(11.5)
                            .color(Color32::from_rgb(95, 235, 185)),
                        );
                    });
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut state.script_source)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY)
                                .desired_rows(4),
                        );
                    });
                }
            }
        });

    // 3. LEFT PANEL: 3D SCENE OUTLINER
    egui::SidePanel::left("left_scene_outliner")
        .exact_width(245.0)
        .frame(
            egui::Frame::none()
                .fill(Color32::from_rgba_unmultiplied(15, 20, 29, 238))
                .inner_margin(egui::Margin::same(10.0)),
        )
        .show(ctx, |ui| {
            ui.label(
                RichText::new("SCENE OUTLINER (3D)")
                    .strong()
                    .size(13.0)
                    .color(Color32::from_rgb(120, 195, 255)),
            );
            ui.label(
                RichText::new("Cyber_Arena_Prime.scn")
                    .monospace()
                    .size(11.0)
                    .color(Color32::GRAY),
            );
            ui.separator();

            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut clicked_id = None;
                for obj in &state.objects {
                    if !obj.alive {
                        continue;
                    }
                    let icon = match obj.kind {
                        MeshKind::ArenaFloor => "🌐",
                        MeshKind::WaterPool => "🌊",
                        MeshKind::SuspensionBridge => "🌉",
                        MeshKind::SciFiArchway => "⛩",
                        MeshKind::TurretTower => "🗼",
                        MeshKind::PlayerMech => "🤖",
                        MeshKind::EnergyCore => "⚛",
                        MeshKind::PhysicsCrate => "📦",
                        MeshKind::HoverDrone => "🛸",
                        MeshKind::CyberPillar => "🏛",
                        MeshKind::PlasmaOrb => "✨",
                        MeshKind::StepPlatform => "🧱",
                        MeshKind::JumpPad => "⚡",
                    };
                    let selected = state.selected_id == Some(obj.id);
                    let label = format!("{}  {}", icon, obj.name);
                    if ui
                        .selectable_label(selected, RichText::new(label).size(12.0))
                        .clicked()
                    {
                        clicked_id = Some(obj.id);
                    }
                }
                if let Some(id) = clicked_id {
                    state.selected_id = Some(id);
                }
            });
        });

    // 4. RIGHT PANEL: 3D INSPECTOR
    egui::SidePanel::right("right_inspector_panel")
        .exact_width(290.0)
        .frame(
            egui::Frame::none()
                .fill(Color32::from_rgba_unmultiplied(15, 20, 29, 238))
                .inner_margin(egui::Margin::same(10.0)),
        )
        .show(ctx, |ui| {
            ui.label(
                RichText::new("INSPECTOR")
                    .strong()
                    .size(13.0)
                    .color(Color32::from_rgb(120, 195, 255)),
            );
            ui.separator();

            if let Some(sel_id) = state.selected_id
                && let Some(obj) = state.objects.iter_mut().find(|o| o.id == sel_id && o.alive)
            {
                ui.label(RichText::new(&obj.name).strong().size(14.0).color(Color32::WHITE));
                ui.label(
                    RichText::new(obj.kind.label())
                        .size(11.5)
                        .color(Color32::from_rgb(110, 200, 255)),
                );
                ui.add_space(6.0);

                ui.collapsing("Transform (3D World Space)", |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Pos X").color(Color32::from_rgb(255, 95, 95)));
                        ui.add(egui::DragValue::new(&mut obj.position.x).speed(0.1));
                        ui.label(RichText::new("Y").color(Color32::from_rgb(95, 255, 115)));
                        ui.add(egui::DragValue::new(&mut obj.position.y).speed(0.1));
                        ui.label(RichText::new("Z").color(Color32::from_rgb(95, 155, 255)));
                        ui.add(egui::DragValue::new(&mut obj.position.z).speed(0.1));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Rot Y°");
                        ui.add(egui::DragValue::new(&mut obj.rotation_deg.y).speed(1.5));
                        ui.label("Pitch X°");
                        ui.add(egui::DragValue::new(&mut obj.rotation_deg.x).speed(1.5));
                    });
                    ui.horizontal(|ui| {
                        ui.label("Scale");
                        ui.add(
                            egui::DragValue::new(&mut obj.scale.x)
                                .speed(0.05)
                                .clamp_range(0.2..=5.0),
                        );
                        ui.add(
                            egui::DragValue::new(&mut obj.scale.y)
                                .speed(0.05)
                                .clamp_range(0.2..=5.0),
                        );
                        ui.add(
                            egui::DragValue::new(&mut obj.scale.z)
                                .speed(0.05)
                                .clamp_range(0.2..=5.0),
                        );
                    });
                });

                ui.collapsing("PBR Surface Material", |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Albedo RGB");
                        ui.color_edit_button_rgb(&mut obj.color);
                    });
                    ui.add(egui::Slider::new(&mut obj.metallic, 0.0..=1.0).text("Metallic"));
                    ui.add(egui::Slider::new(&mut obj.roughness, 0.04..=1.0).text("Roughness"));
                    ui.add(egui::Slider::new(&mut obj.emissive, 0.0..=3.0).text("Emissive Glow"));
                });

                ui.collapsing("Rigid-Body Physics & AI", |ui| {
                    ui.checkbox(&mut obj.has_gravity, "Use Gravity (9.81 m/s²)");
                    ui.checkbox(&mut obj.is_static, "Static Collider");
                    ui.label(format!(
                        "Velocity: ({:.1}, {:.1}, {:.1})",
                        obj.velocity.x, obj.velocity.y, obj.velocity.z
                    ));
                    ui.add(
                        egui::ProgressBar::new((obj.hp / obj.max_hp.max(1.0)).clamp(0.0, 1.0))
                            .text(format!("HP {:.0}/{:.0}", obj.hp, obj.max_hp)),
                    );
                });
            }

            ui.separator();
            ui.collapsing("Directional Sun & 2048 Shadow Map", |ui| {
                ui.add(egui::Slider::new(&mut state.sun_azimuth_deg, -180.0..=180.0).text("Sun Azimuth°"));
                ui.add(egui::Slider::new(&mut state.sun_elevation_deg, 12.0..=85.0).text("Sun Elevation°"));
                ui.add(egui::Slider::new(&mut state.sun_intensity, 0.5..=6.0).text("Sun Intensity"));
                ui.add(egui::Slider::new(&mut state.cam_fov_deg, 35.0..=85.0).text("Camera FOV°"));
            });
        });

    // 5. COMPUTE EXACT UNOBSCURED 3D VIEWPORT RECT & DRAW PAINTER OVERLAYS
    let viewport_rect = ctx.available_rect();
    if viewport_rect.width() > 64.0 && viewport_rect.height() > 64.0 {
        state.viewport_aspect = viewport_rect.width() / viewport_rect.height();
        draw_3d_viewport_overlays(ctx, state, viewport_rect, time);
    }
}
