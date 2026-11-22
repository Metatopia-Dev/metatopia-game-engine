use cgmath::Vector3;

pub(crate) const MAX_VERTS: usize = 262_144;
pub(crate) const SHADOW_MAP_SIZE: u32 = 2048;

// Material IDs matching shaders/engine_pbr_3d.wgsl
pub(crate) const MAT_UNLIT: f32 = -1.0;
pub(crate) const MAT_STANDARD: f32 = 0.0;
pub(crate) const MAT_HEX_FLOOR: f32 = 1.0;
pub(crate) const MAT_BRUSHED: f32 = 2.0;
pub(crate) const MAT_CIRCUIT: f32 = 3.0;
pub(crate) const MAT_WATER: f32 = 4.0;

// ============================================================================
// 1. GPU VERTEX & UNIFORM TYPES
// ============================================================================

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Vertex3D {
    pub(crate) pos: [f32; 3],
    pub(crate) normal: [f32; 3],
    pub(crate) color: [f32; 3],
    pub(crate) mat: [f32; 4], // [metallic, roughness, emissive, material_id]
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct SceneUniform {
    pub(crate) view_proj: [[f32; 4]; 4],
    pub(crate) inv_view_proj: [[f32; 4]; 4],
    pub(crate) light_view_proj: [[f32; 4]; 4],
    pub(crate) camera_pos: [f32; 4],        // xyz = eye, w = time
    pub(crate) sun_dir: [f32; 4],           // xyz = dir toward sun, w = intensity
    pub(crate) viewport: [f32; 4],          // x = width, y = height, z = play_mode, w = grid_alpha
    pub(crate) shadow_params: [f32; 4], // x = 1/2048, y = normal_bias, z = shadow_strength, w = debug_view
    pub(crate) hud_params: [f32; 4],    // x = hp_ratio, y = heat_ratio, z = hit_marker, w = wave_progress
    pub(crate) point_lights: [[f32; 4]; 8], // 4 point lights: even = pos+radius, odd = col+intensity
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MeshKind {
    ArenaFloor,
    WaterPool,
    SuspensionBridge,
    SciFiArchway,
    TurretTower,
    CyberPillar,
    EnergyCore,
    PhysicsCrate,
    HoverDrone,
    PlasmaOrb,
    PlayerMech,
    StepPlatform,
    JumpPad,
}

impl MeshKind {
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::ArenaFloor => "Hex Cyber-Grid Floor",
            Self::WaterPool => "Reflective Water Basin",
            Self::SuspensionBridge => "Cyber Suspension Bridge",
            Self::SciFiArchway => "Monumental Portal Arch",
            Self::TurretTower => "Autonomous Defense Turret",
            Self::CyberPillar => "Brushed Titanium Pillar",
            Self::EnergyCore => "Neon Circuit Reactor",
            Self::PhysicsCrate => "Rigid-Body Cargo Crate",
            Self::HoverDrone => "Autonomous Hover-Drone",
            Self::PlasmaOrb => "Plasma Energy Pickup",
            Self::PlayerMech => "Vanguard Striker Mech",
            Self::StepPlatform => "Elevated Tactical Deck",
            Self::JumpPad => "Graviton Jump Pad",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GizmoMode {
    Translate,
    Rotate,
    Scale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GizmoAxis {
    None,
    X,
    Y,
    Z,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BottomTab {
    AssetBrowser,
    ConsoleLogs,
    RhaiScriptEditor,
}

#[derive(Clone, Debug)]
pub(crate) struct SceneObject3D {
    pub(crate) id: u32,
    pub(crate) name: String,
    pub(crate) kind: MeshKind,
    pub(crate) position: Vector3<f32>,
    pub(crate) rotation_deg: Vector3<f32>,
    pub(crate) scale: Vector3<f32>,
    pub(crate) velocity: Vector3<f32>,
    pub(crate) color: [f32; 3],
    pub(crate) metallic: f32,
    pub(crate) roughness: f32,
    pub(crate) emissive: f32,
    pub(crate) has_gravity: bool,
    pub(crate) is_static: bool,
    pub(crate) alive: bool,
    pub(crate) hp: f32,
    pub(crate) max_hp: f32,
    pub(crate) ai_phase: f32,
    pub(crate) fire_cooldown: f32,
}

impl SceneObject3D {
    pub(crate) fn world_aabb(&self) -> (Vector3<f32>, Vector3<f32>) {
        let half = match self.kind {
            MeshKind::ArenaFloor => {
                Vector3::new(32.0 * self.scale.x, 0.25 * self.scale.y, 32.0 * self.scale.z)
            }
            MeshKind::WaterPool => Vector3::new(5.5 * self.scale.x, 0.08 * self.scale.y, 5.5 * self.scale.z),
            MeshKind::SuspensionBridge => {
                Vector3::new(5.8 * self.scale.x, 0.55 * self.scale.y, 1.65 * self.scale.z)
            }
            MeshKind::SciFiArchway => {
                Vector3::new(3.2 * self.scale.x, 3.4 * self.scale.y, 0.9 * self.scale.z)
            }
            MeshKind::TurretTower => {
                Vector3::new(0.95 * self.scale.x, 1.55 * self.scale.y, 0.95 * self.scale.z)
            }
            MeshKind::CyberPillar => {
                Vector3::new(0.65 * self.scale.x, 1.9 * self.scale.y, 0.65 * self.scale.z)
            }
            MeshKind::StepPlatform => {
                Vector3::new(1.8 * self.scale.x, 0.35 * self.scale.y, 1.8 * self.scale.z)
            }
            MeshKind::PlayerMech => {
                Vector3::new(0.65 * self.scale.x, 1.05 * self.scale.y, 0.65 * self.scale.z)
            }
            MeshKind::JumpPad => Vector3::new(0.95 * self.scale.x, 0.22 * self.scale.y, 0.95 * self.scale.z),
            MeshKind::HoverDrone => {
                Vector3::new(0.92 * self.scale.x, 0.72 * self.scale.y, 0.92 * self.scale.z)
            }
            _ => Vector3::new(0.75 * self.scale.x, 0.75 * self.scale.y, 0.75 * self.scale.z),
        };
        (self.position - half, self.position + half)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Projectile3D {
    pub(crate) pos: Vector3<f32>,
    pub(crate) vel: Vector3<f32>,
    pub(crate) color: [f32; 3],
    pub(crate) ttl: f32,
    pub(crate) from_enemy: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Particle3D {
    pub(crate) pos: Vector3<f32>,
    pub(crate) vel: Vector3<f32>,
    pub(crate) color: [f32; 3],
    pub(crate) size: f32,
    pub(crate) life: f32,
    pub(crate) max_life: f32,
}
