use super::types::{BottomTab, GizmoAxis, GizmoMode, MeshKind, Particle3D, Projectile3D, SceneObject3D};
use cgmath::Vector3;
use metatopia_engine::scripting::{ScriptEngine, ScriptEntityState};

pub(crate) struct Metatopia3DEngineState {
    pub(crate) objects: Vec<SceneObject3D>,
    pub(crate) initial_snapshot: Vec<SceneObject3D>,
    pub(crate) selected_id: Option<u32>,
    pub(crate) next_id: u32,
    pub(crate) play_mode: bool,
    pub(crate) gizmo_mode: GizmoMode,
    pub(crate) active_gizmo_axis: GizmoAxis,
    pub(crate) bottom_tab: BottomTab,
    pub(crate) show_grid: bool,
    pub(crate) show_youtube_overlay: bool,
    pub(crate) shader_debug_view: u32,

    pub(crate) cam_target: Vector3<f32>,
    pub(crate) cam_yaw: f32,
    pub(crate) cam_pitch: f32,
    pub(crate) cam_distance: f32,
    pub(crate) cam_fov_deg: f32,
    pub(crate) viewport_aspect: f32,

    pub(crate) sun_azimuth_deg: f32,
    pub(crate) sun_elevation_deg: f32,
    pub(crate) sun_intensity: f32,

    pub(crate) projectiles: Vec<Projectile3D>,
    pub(crate) particles: Vec<Particle3D>,
    pub(crate) score: u32,
    pub(crate) enemies_defeated: u32,
    pub(crate) wave_number: u32,
    pub(crate) player_hp: f32,
    pub(crate) weapon_heat: f32,
    pub(crate) fire_cooldown: f32,
    pub(crate) hit_marker_timer: f32,

    pub(crate) script_engine: ScriptEngine,
    pub(crate) script_ast: Option<rhai::AST>,
    pub(crate) script_entity: ScriptEntityState,
    pub(crate) script_source: String,
    pub(crate) console_logs: Vec<String>,
    pub(crate) showcase_chapter_title: String,
    pub(crate) showcase_chapter_subtitle: String,
    pub(crate) showcase_progress: f32,
}

impl Metatopia3DEngineState {
    pub(crate) fn new() -> Self {
        let mut objects = Vec::new();
        let mut id = 1;
        let mut push = |mut obj: SceneObject3D| {
            obj.id = id;
            id += 1;
            objects.push(obj);
        };

        // 1. Arena Ground Floor (64m x 64m Chamfered Hex Cyber-Grid with Wet Puddles)
        push(SceneObject3D {
            id: 0,
            name: "Arena_HexFloor_64m".into(),
            kind: MeshKind::ArenaFloor,
            position: Vector3::new(0.0, -0.25, 0.0),
            rotation_deg: Vector3::new(0.0, 0.0, 0.0),
            scale: Vector3::new(1.0, 1.0, 1.0),
            velocity: Vector3::new(0.0, 0.0, 0.0),
            color: [0.11, 0.14, 0.20],
            metallic: 0.25,
            roughness: 0.55,
            emissive: 0.0,
            has_gravity: false,
            is_static: true,
            alive: true,
            hp: 9999.0,
            max_hp: 9999.0,
            ai_phase: 0.0,
            fire_cooldown: 0.0,
        });

        // 2. Central Reflective Water Basin under the Suspension Bridge
        push(SceneObject3D {
            id: 0,
            name: "Central_Reflection_Basin".into(),
            kind: MeshKind::WaterPool,
            position: Vector3::new(0.0, 0.04, -1.8),
            rotation_deg: Vector3::new(0.0, 0.0, 0.0),
            scale: Vector3::new(1.15, 1.0, 0.95),
            velocity: Vector3::new(0.0, 0.0, 0.0),
            color: [0.05, 0.28, 0.46],
            metallic: 0.15,
            roughness: 0.05,
            emissive: 0.08,
            has_gravity: false,
            is_static: true,
            alive: true,
            hp: 9999.0,
            max_hp: 9999.0,
            ai_phase: 0.0,
            fire_cooldown: 0.0,
        });

        // 3. Elevated Cyber Suspension Bridge spanning over the Water Basin
        push(SceneObject3D {
            id: 0,
            name: "Cyber_Suspension_Bridge".into(),
            kind: MeshKind::SuspensionBridge,
            position: Vector3::new(0.0, 0.82, -1.8),
            rotation_deg: Vector3::new(0.0, 0.0, 0.0),
            scale: Vector3::new(1.0, 1.0, 1.0),
            velocity: Vector3::new(0.0, 0.0, 0.0),
            color: [0.22, 0.27, 0.36],
            metallic: 0.84,
            roughness: 0.22,
            emissive: 0.06,
            has_gravity: false,
            is_static: true,
            alive: true,
            hp: 9999.0,
            max_hp: 9999.0,
            ai_phase: 0.0,
            fire_cooldown: 0.0,
        });

        // 4. Player Character: Vanguard Striker Mech
        push(SceneObject3D {
            id: 0,
            name: "Player_Vanguard_Mech".into(),
            kind: MeshKind::PlayerMech,
            position: Vector3::new(0.0, 1.05, 6.4),
            rotation_deg: Vector3::new(0.0, 180.0, 0.0),
            scale: Vector3::new(1.0, 1.0, 1.0),
            velocity: Vector3::new(0.0, 0.0, 0.0),
            color: [0.16, 0.56, 0.96],
            metallic: 0.78,
            roughness: 0.22,
            emissive: 0.16,
            has_gravity: true,
            is_static: false,
            alive: true,
            hp: 100.0,
            max_hp: 100.0,
            ai_phase: 0.0,
            fire_cooldown: 0.0,
        });

        // 5. Monumental Sci-Fi Portal Archway (North Sector Gate)
        push(SceneObject3D {
            id: 0,
            name: "North_Portal_Archway".into(),
            kind: MeshKind::SciFiArchway,
            position: Vector3::new(0.0, 0.0, -9.8),
            rotation_deg: Vector3::new(0.0, 0.0, 0.0),
            scale: Vector3::new(1.15, 1.10, 1.0),
            velocity: Vector3::new(0.0, 0.0, 0.0),
            color: [0.24, 0.30, 0.40],
            metallic: 0.86,
            roughness: 0.20,
            emissive: 0.12,
            has_gravity: false,
            is_static: true,
            alive: true,
            hp: 9999.0,
            max_hp: 9999.0,
            ai_phase: 0.0,
            fire_cooldown: 0.0,
        });

        // 6. Central Neon Circuit Reactor Core (framed under the Portal Archway)
        push(SceneObject3D {
            id: 0,
            name: "Reactor_Core_Prime".into(),
            kind: MeshKind::EnergyCore,
            position: Vector3::new(0.0, 2.75, -9.8),
            rotation_deg: Vector3::new(0.0, 0.0, 0.0),
            scale: Vector3::new(1.25, 1.25, 1.25),
            velocity: Vector3::new(0.0, 0.0, 0.0),
            color: [0.08, 0.90, 1.0],
            metallic: 0.20,
            roughness: 0.10,
            emissive: 1.55,
            has_gravity: false,
            is_static: false,
            alive: true,
            hp: 300.0,
            max_hp: 300.0,
            ai_phase: 0.0,
            fire_cooldown: 0.0,
        });

        // 7. Autonomous Defense Turret Tower (East Bastion — tracks & fires at Player!)
        push(SceneObject3D {
            id: 0,
            name: "Defense_Turret_East".into(),
            kind: MeshKind::TurretTower,
            position: Vector3::new(5.8, 1.45, -5.8),
            rotation_deg: Vector3::new(0.0, -35.0, 0.0),
            scale: Vector3::new(1.0, 1.0, 1.0),
            velocity: Vector3::new(0.0, 0.0, 0.0),
            color: [0.30, 0.34, 0.42],
            metallic: 0.82,
            roughness: 0.24,
            emissive: 0.35,
            has_gravity: false,
            is_static: false,
            alive: true,
            hp: 175.0,
            max_hp: 175.0,
            ai_phase: 0.8,
            fire_cooldown: 1.1,
        });

        // 8. Graviton Jump Pad (launches Player Mech high over the Water Basin!)
        push(SceneObject3D {
            id: 0,
            name: "JumpPad_South_Launcher".into(),
            kind: MeshKind::JumpPad,
            position: Vector3::new(-3.2, 0.18, 2.8),
            rotation_deg: Vector3::new(0.0, 0.0, 0.0),
            scale: Vector3::new(1.15, 1.0, 1.15),
            velocity: Vector3::new(0.0, 0.0, 0.0),
            color: [0.12, 0.98, 0.56],
            metallic: 0.55,
            roughness: 0.18,
            emissive: 1.45,
            has_gravity: false,
            is_static: true,
            alive: true,
            hp: 9999.0,
            max_hp: 9999.0,
            ai_phase: 0.0,
            fire_cooldown: 0.0,
        });

        // 9. Physics Cargo Crates (Selected ID = 9 for Editor Gizmo Drag + Play Mode Gravity Drop!)
        let crate_specs = [
            (
                "Plasma_Crate_Alpha",
                Vector3::new(-2.8, 0.85, 0.8),
                [0.98, 0.50, 0.14],
            ),
            (
                "Titanium_Crate_Beta",
                Vector3::new(3.2, 0.85, 1.4),
                [0.22, 0.78, 0.98],
            ),
            (
                "Stacked_Crate_Top",
                Vector3::new(3.2, 2.35, 1.4),
                [0.96, 0.28, 0.46],
            ),
        ];
        for (name, pos, col) in crate_specs {
            push(SceneObject3D {
                id: 0,
                name: name.into(),
                kind: MeshKind::PhysicsCrate,
                position: pos,
                rotation_deg: Vector3::new(0.0, 18.0, 0.0),
                scale: Vector3::new(1.0, 1.0, 1.0),
                velocity: Vector3::new(0.0, 0.0, 0.0),
                color: col,
                metallic: 0.45,
                roughness: 0.30,
                emissive: 0.14,
                has_gravity: true,
                is_static: false,
                alive: true,
                hp: 65.0,
                max_hp: 65.0,
                ai_phase: 0.0,
                fire_cooldown: 0.0,
            });
        }

        // 10. Autonomous Hover-Drone Enemies (Patrol + Attack AI in Play Mode)
        let drone_specs = [
            ("HoverDrone_Viper_01", Vector3::new(-4.8, 2.25, -4.4), 0.0),
            ("HoverDrone_Viper_02", Vector3::new(0.2, 2.55, -5.2), 2.1),
            ("HoverDrone_Viper_03", Vector3::new(4.6, 2.35, -2.4), 4.2),
        ];
        for (name, pos, phase) in drone_specs {
            push(SceneObject3D {
                id: 0,
                name: name.into(),
                kind: MeshKind::HoverDrone,
                position: pos,
                rotation_deg: Vector3::new(0.0, 0.0, 0.0),
                scale: Vector3::new(1.05, 1.05, 1.05),
                velocity: Vector3::new(0.0, 0.0, 0.0),
                color: [0.92, 0.18, 0.28],
                metallic: 0.80,
                roughness: 0.22,
                emissive: 0.42,
                has_gravity: false,
                is_static: false,
                alive: true,
                hp: 135.0,
                max_hp: 135.0,
                ai_phase: phase,
                fire_cooldown: 1.5,
            });
        }

        // 11. Brushed Titanium Cyber Pillars framing the Arena
        for (name, x, z) in [
            ("Pillar_West_Front", -8.8, 2.8),
            ("Pillar_East_Front", 8.8, 2.8),
            ("Pillar_West_Back", -8.8, -7.8),
            ("Pillar_East_Back", 8.8, -7.8),
        ] {
            push(SceneObject3D {
                id: 0,
                name: name.into(),
                kind: MeshKind::CyberPillar,
                position: Vector3::new(x, 1.8, z),
                rotation_deg: Vector3::new(0.0, 0.0, 0.0),
                scale: Vector3::new(1.0, 1.15, 1.0),
                velocity: Vector3::new(0.0, 0.0, 0.0),
                color: [0.24, 0.28, 0.36],
                metallic: 0.86,
                roughness: 0.20,
                emissive: 0.06,
                has_gravity: false,
                is_static: true,
                alive: true,
                hp: 9999.0,
                max_hp: 9999.0,
                ai_phase: 0.0,
                fire_cooldown: 0.0,
            });
        }

        // 12. Collectible Golden Plasma Orbs
        for (idx, (x, y, z)) in [(-5.4, 1.25, 0.0), (0.0, 1.65, -1.8), (5.4, 1.25, 0.0)]
            .iter()
            .enumerate()
        {
            push(SceneObject3D {
                id: 0,
                name: format!("Plasma_Orb_{:02}", idx + 1),
                kind: MeshKind::PlasmaOrb,
                position: Vector3::new(*x, *y, *z),
                rotation_deg: Vector3::new(0.0, 0.0, 0.0),
                scale: Vector3::new(0.95, 0.95, 0.95),
                velocity: Vector3::new(0.0, 0.0, 0.0),
                color: [1.0, 0.84, 0.18],
                metallic: 0.90,
                roughness: 0.10,
                emissive: 1.85,
                has_gravity: false,
                is_static: false,
                alive: true,
                hp: 10.0,
                max_hp: 10.0,
                ai_phase: idx as f32 * 1.4,
                fire_cooldown: 0.0,
            });
        }

        let initial_snapshot = objects.clone();
        let mut script_engine = ScriptEngine::new();
        let script_source = r#"// Metatopia 3D Engine — Live Rhai Gameplay & Shader Controller
pub(crate) fn update(e, dt) {
    e.rotate(1.4 * dt, 0.0, 0.0);
    let pulse = 1.25 + 0.35 * sin(e.get_x() + dt * 3.0);
    e.set_emissive(pulse);
    return e;
}
"#
        .to_string();
        let script_ast = script_engine.compile(&script_source).ok();
        let mut script_entity =
            ScriptEntityState::new(6, "Reactor_Core_Prime", [0.0, 2.75, -9.8], [0.08, 0.90, 1.0]);
        script_entity.emissive = 1.45;

        Self {
            objects,
            initial_snapshot,
            selected_id: Some(9), // Plasma_Crate_Alpha
            next_id: id,
            play_mode: false,
            gizmo_mode: GizmoMode::Translate,
            active_gizmo_axis: GizmoAxis::None,
            bottom_tab: BottomTab::AssetBrowser,
            show_grid: true,
            show_youtube_overlay: false,
            shader_debug_view: 0,

            cam_target: Vector3::new(0.0, 1.35, -1.2),
            cam_yaw: 0.36,
            cam_pitch: 0.42,
            cam_distance: 15.8,
            cam_fov_deg: 55.0,
            viewport_aspect: 16.0 / 9.0,

            sun_azimuth_deg: 42.0,
            sun_elevation_deg: 46.0,
            sun_intensity: 3.6,

            projectiles: Vec::new(),
            particles: Vec::new(),
            score: 0,
            enemies_defeated: 0,
            wave_number: 1,
            player_hp: 100.0,
            weapon_heat: 0.0,
            fire_cooldown: 0.0,
            hit_marker_timer: 0.0,

            script_engine,
            script_ast,
            script_entity,
            script_source,
            console_logs: vec![
                "[BOOT] Metatopia 3D Engine v1.0.0 (Apple Metal + wgpu + egui)".into(),
                "[SHADOW] Initialized 2048x2048 Depth32Float Directional Shadow Map + 9-Tap Bilinear PCF".into(),
                "[SHADER] Compiled Procedural PBR Materials: HexFloor, BrushedAniso, NeonCircuit, WaterBasin".into(),
                "[SCENE] Loaded Cyber_Arena_Prime.scn (18 3D entities, Suspension Bridge, Turret & 3 HoverDrones)".into(),
            ],
            showcase_chapter_title: "01 // 3D LEVEL EDITOR & 2048x2048 PCF SHADOW MAPPING".into(),
            showcase_chapter_subtitle: "Real-Time Directional Depth Shadows  •  RGB Transform Gizmos  •  Procedural PBR Materials".into(),
            showcase_progress: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_studio_state_contains_arena_player_and_drones() {
        let state = Metatopia3DEngineState::new();
        assert!(!state.objects.is_empty());
        assert!(!state.play_mode);
        assert!(state.objects.iter().any(|o| o.kind == MeshKind::ArenaFloor));
        assert!(state.objects.iter().any(|o| o.kind == MeshKind::PlayerMech));
        assert!(state.objects.iter().any(|o| o.kind == MeshKind::HoverDrone));
        assert_eq!(state.player_hp, 100.0);
    }
}
