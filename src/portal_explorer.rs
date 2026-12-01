//! Platform-neutral portal explorer shared by the native `hyperbolic_portal_benchmark` example
//! and the `web/portal` WebAssembly + WebGPU build.
//!
//! Owns the CPU [`Manifold`] (4 charts joined by 4 portals), the camera, zero-seam portal
//! crossing via [`Manifold::check_portal_crossing`], and the 16-byte-aligned uniform consumed by
//! `shaders/hyperbolic_portal_benchmark.wgsl`. No windowing, audio or clock dependencies, so it
//! compiles unchanged for `wasm32-unknown-unknown`.

use crate::manifold::{ChartId, GeometryType, Manifold, PortalId, PortalShape};
use cgmath::{InnerSpace, Matrix4, Point3, SquareMatrix, Vector3};

/// The ray-marching WGSL shader this explorer feeds (full-screen pass, one uniform at group 0).
pub const PORTAL_SHADER_WGSL: &str = include_str!("../shaders/hyperbolic_portal_benchmark.wgsl");

/// GPU uniform for `hyperbolic_portal_benchmark.wgsl` (18 x vec4, 288 bytes).
#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PortalBenchmarkUniform {
    pub camera_pos: [f32; 4],   // xyz = pos, w = fov
    pub camera_dir: [f32; 4],   // xyz = forward, w = active_chart_id
    pub camera_up: [f32; 4],    // xyz = up, w = curvature_k
    pub resolution: [f32; 4],   // x = width, y = height, z = time, w = scene_mode
    pub params: [f32; 4],       // x = max_portal_bounces, y = geodesic_on, z = heatmap_mode, w = max_steps
    pub portal0_src: [f32; 4],  // xyz = src_center, w = src_chart
    pub portal0_dst: [f32; 4],  // xyz = dst_center, w = dst_chart
    pub portal0_norm: [f32; 4], // xyz = normal, w = yaw_rotation_rad
    pub portal1_src: [f32; 4],
    pub portal1_dst: [f32; 4],
    pub portal1_norm: [f32; 4],
    pub portal2_src: [f32; 4],
    pub portal2_dst: [f32; 4],
    pub portal2_norm: [f32; 4],
    pub portal3_src: [f32; 4],
    pub portal3_dst: [f32; 4],
    pub portal3_norm: [f32; 4],
    pub telemetry: [f32; 4], // x = fps_norm, y = bounce_ratio, z = cpu_throughput, w = bench_active
}

/// Benchmark scene presets (`scene_mode` in the shader).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BenchmarkScene {
    ImpossibleCorridorLoop = 0,
    HyperbolicHoneycomb = 1,
    MultiChartCurvatureBridge = 2,
    RecursiveMirrorTunnel = 3,
    KleinBottleTorusLabyrinth = 4,
    KerrErgosphereHorizon = 5,
}

impl BenchmarkScene {
    pub const ALL: [BenchmarkScene; 6] = [
        Self::ImpossibleCorridorLoop,
        Self::HyperbolicHoneycomb,
        Self::MultiChartCurvatureBridge,
        Self::RecursiveMirrorTunnel,
        Self::KleinBottleTorusLabyrinth,
        Self::KerrErgosphereHorizon,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::ImpossibleCorridorLoop => "Impossible Non-Euclidean Corridor & 4-Chart Loop",
            Self::HyperbolicHoneycomb => "Hyperbolic H3 {4,3,5} Conformal Honeycomb Lattice",
            Self::MultiChartCurvatureBridge => "Multi-Chart Curvature Bridge (E3 -> H3 -> S3)",
            Self::RecursiveMirrorTunnel => "Recursive Portal Mirror Tunnel Stress Test",
            Self::KleinBottleTorusLabyrinth => "Non-Orientable Klein Bottle K3 & T3 Torus Labyrinth",
            Self::KerrErgosphereHorizon => "Relativistic Kerr Ergosphere, Photon Ring & Frame-Dragging",
        }
    }

    pub fn from_index(idx: u32) -> Self {
        Self::ALL[(idx % 6) as usize]
    }
}

/// Build the multi-chart CPU `Manifold` matching the GPU WGSL portal configuration.
///
/// Returns the manifold and the 12 portal vec4s (src, dst, normal for portals 0..=3).
pub fn build_benchmark_manifold(scene: BenchmarkScene) -> (Manifold, [[f32; 4]; 12]) {
    let mut manifold = Manifold::new(); // ChartId(0) = Euclidean Sanctuary
    let charts = if scene == BenchmarkScene::KleinBottleTorusLabyrinth {
        [
            ChartId(0),
            manifold.add_chart(GeometryType::KleinBottle), // 1 = Non-Orientable Klein Bottle K3
            manifold.add_chart(GeometryType::Torus),       // 2 = Flat 3-Torus T3
            manifold.add_chart(GeometryType::Hyperbolic),  // 3 = Hyperbolic H3
        ]
    } else {
        [
            ChartId(0),
            manifold.add_chart(GeometryType::Hyperbolic), // 1 = Hyperbolic H3
            manifold.add_chart(GeometryType::Spherical),  // 2 = Spherical S3
            manifold.add_chart(GeometryType::Custom),     // 3 = Escher Twisted
        ]
    };

    // Recursive mirror tunnel: coaxial 5.8 m spacing (10-16 visible nested bounces);
    // all other scenes: 9.3 m corridor loop. Chart i -> chart (i + 1) % 4 either way.
    let (src_z, dst_z) = if scene == BenchmarkScene::RecursiveMirrorTunnel {
        (-3.0, 2.8)
    } else {
        (-4.8, 4.5)
    };

    let mut portal_uniforms = [[0.0_f32; 4]; 12];
    for i in 0..4 {
        let (from, to) = (charts[i], charts[(i + 1) % 4]);
        let _ = manifold.create_portal_with_bounds(
            from,
            to,
            Point3::new(0.0, 1.5, src_z),
            Point3::new(0.0, 1.5, dst_z),
            Matrix4::identity(),
            Vector3::new(0.0, 0.0, 1.0),
            3.3,
            4.7,
            PortalShape::Rectangular,
        );
        portal_uniforms[i * 3] = [0.0, 1.5, src_z, from.0 as f32];
        portal_uniforms[i * 3 + 1] = [0.0, 1.5, dst_z, to.0 as f32];
        portal_uniforms[i * 3 + 2] = [0.0, 0.0, 1.0, 0.0];
    }

    (manifold, portal_uniforms)
}

/// Per-frame movement input (platform layers map keys/mouse onto this).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ExplorerInput {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    /// Mouse-look delta in radians `(d_yaw, d_pitch)`.
    pub look: (f32, f32),
}

/// A portal traversal reported by [`PortalExplorer::step`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PortalCrossing {
    pub portal: PortalId,
    pub to_chart: ChartId,
    pub position: Point3<f32>,
}

/// Camera + manifold state that drives the portal ray-marcher.
#[derive(Clone)]
pub struct PortalExplorer {
    pub scene: BenchmarkScene,
    pub manifold: Manifold,
    pub portal_data: [[f32; 4]; 12],
    pub camera_pos: Point3<f32>,
    pub yaw: f32,
    pub pitch: f32,
    pub active_chart: ChartId,
    pub curvature_k: f32,
    pub max_portal_bounces: u32,
    pub geodesic_enabled: bool,
    pub max_steps: f32,
    pub move_speed: f32,
    pub crossings: usize,
    pub uniform: PortalBenchmarkUniform,
}

impl PortalExplorer {
    pub fn new(scene: BenchmarkScene) -> Self {
        let (manifold, portal_data) = build_benchmark_manifold(scene);
        let mut explorer = Self {
            scene,
            manifold,
            portal_data,
            camera_pos: Point3::new(0.0, 1.6, 3.8),
            yaw: -std::f32::consts::FRAC_PI_2,
            pitch: 0.0,
            active_chart: ChartId(0),
            curvature_k: -0.85,
            max_portal_bounces: 6,
            geodesic_enabled: true,
            max_steps: 96.0,
            move_speed: 4.2,
            crossings: 0,
            uniform: bytemuck::Zeroable::zeroed(),
        };
        explorer.sync_portal_uniforms();
        explorer
    }

    /// Switch scene preset and reset the camera to the Euclidean chart.
    pub fn set_scene(&mut self, scene: BenchmarkScene) {
        let fresh = Self::new(scene);
        *self = Self {
            curvature_k: self.curvature_k,
            max_portal_bounces: self.max_portal_bounces,
            geodesic_enabled: self.geodesic_enabled,
            camera_pos: Point3::new(0.0, 1.6, 2.4),
            ..fresh
        };
    }

    fn sync_portal_uniforms(&mut self) {
        let u = &mut self.uniform;
        let p = &self.portal_data;
        u.portal0_src = p[0];
        u.portal0_dst = p[1];
        u.portal0_norm = p[2];
        u.portal1_src = p[3];
        u.portal1_dst = p[4];
        u.portal1_norm = p[5];
        u.portal2_src = p[6];
        u.portal2_dst = p[7];
        u.portal2_norm = p[8];
        u.portal3_src = p[9];
        u.portal3_dst = p[10];
        u.portal3_norm = p[11];
    }

    pub fn forward_dir(&self) -> Vector3<f32> {
        Vector3::new(
            self.yaw.cos() * self.pitch.cos(),
            self.pitch.sin(),
            self.yaw.sin() * self.pitch.cos(),
        )
        .normalize()
    }

    /// Advance the camera by `dt`, traverse any portal crossed this frame, and refresh the uniform.
    pub fn step(
        &mut self,
        input: &ExplorerInput,
        dt: f32,
        elapsed: f32,
        width: u32,
        height: u32,
    ) -> Option<PortalCrossing> {
        self.yaw += input.look.0;
        self.pitch = (self.pitch + input.look.1).clamp(-1.4, 1.4);

        let prev_pos = self.camera_pos;
        let fwd = self.forward_dir();
        let right = fwd.cross(Vector3::new(0.0, 1.0, 0.0)).normalize();
        let speed = self.move_speed * dt;
        let axis = |pos: bool, neg: bool| (pos as i32 - neg as i32) as f32;
        self.camera_pos += fwd * (axis(input.forward, input.back) * speed);
        self.camera_pos += right * (axis(input.right, input.left) * speed);
        self.camera_pos.y += axis(input.up, input.down) * speed;

        let crossing = self
            .manifold
            .check_portal_crossing(self.active_chart, prev_pos, self.camera_pos, fwd)
            .map(|(new_pos, new_dir, target_chart, portal)| {
                self.camera_pos = new_pos;
                self.yaw = new_dir.z.atan2(new_dir.x);
                // Clamp the angle, not the sine: a vertical exit direction must not yield pitch = +-pi/2
                // (forward x up would vanish and normalize() would return NaN)
                self.pitch = new_dir.y.clamp(-1.0, 1.0).asin().clamp(-1.4, 1.4);
                self.active_chart = target_chart;
                self.crossings += 1;
                PortalCrossing {
                    portal,
                    to_chart: target_chart,
                    position: new_pos,
                }
            });

        let dir = self.forward_dir();
        self.uniform.camera_pos = [self.camera_pos.x, self.camera_pos.y, self.camera_pos.z, 1.25];
        self.uniform.camera_dir = [dir.x, dir.y, dir.z, self.active_chart.0 as f32];
        self.uniform.camera_up = [0.0, 1.0, 0.0, self.curvature_k];
        self.uniform.resolution = [width as f32, height as f32, elapsed, self.scene as u32 as f32];
        self.uniform.params = [
            self.max_portal_bounces as f32,
            if self.geodesic_enabled { 1.0 } else { 0.0 },
            0.0,
            self.max_steps,
        ];
        crossing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_layout_matches_wgsl_struct() {
        // Reflect the shader with naga and compare the byte size of the `u` uniform's type
        let module = naga::front::wgsl::parse_str(PORTAL_SHADER_WGSL).expect("shader parses");
        let mut layouter = naga::proc::Layouter::default();
        layouter.update(module.to_ctx()).expect("layout");
        let (_, var) = module
            .global_variables
            .iter()
            .find(|(_, v)| v.name.as_deref() == Some("u"))
            .expect("uniform `u`");
        assert_eq!(
            layouter[var.ty].size as usize,
            std::mem::size_of::<PortalBenchmarkUniform>()
        );
        assert_eq!(std::mem::size_of::<PortalBenchmarkUniform>(), 18 * 16);
    }

    #[test]
    fn manifold_is_a_four_chart_portal_loop() {
        for scene in BenchmarkScene::ALL {
            let (m, data) = build_benchmark_manifold(scene);
            for i in 0..4 {
                let from = ChartId(i);
                let portals = m.portals_from_chart(from);
                assert_eq!(
                    portals.len(),
                    1,
                    "{scene:?}: chart {i} must have one outgoing portal"
                );
                assert_eq!(portals[0].target_chart(), ChartId((i + 1) % 4));
                assert_eq!(data[i as usize * 3][3], i as f32);
                assert_eq!(data[i as usize * 3 + 1][3], ((i + 1) % 4) as f32);
            }
        }
    }

    #[test]
    fn walking_forward_loops_through_all_four_charts() {
        let mut ex = PortalExplorer::new(BenchmarkScene::ImpossibleCorridorLoop);
        let input = ExplorerInput {
            forward: true,
            ..Default::default()
        };
        let mut charts = vec![ex.active_chart];
        for frame in 0..2000 {
            if let Some(c) = ex.step(&input, 1.0 / 60.0, frame as f32 / 60.0, 640, 360) {
                charts.push(c.to_chart);
                // Arrives at the destination portal plane (z = 4.5), still facing -z
                assert!((c.position.z - 4.5).abs() < 0.2);
                assert!(ex.forward_dir().z < -0.99);
            }
            if charts.len() == 5 {
                break;
            }
        }
        assert_eq!(
            charts,
            vec![ChartId(0), ChartId(1), ChartId(2), ChartId(3), ChartId(0)]
        );
        assert_eq!(ex.crossings, 4);
        assert_eq!(ex.uniform.camera_dir[3], 0.0);
        assert_eq!(ex.uniform.resolution[0], 640.0);
    }

    #[test]
    fn vertical_portal_exit_keeps_camera_finite() {
        use cgmath::{Deg, Matrix4};
        let mut ex = PortalExplorer::new(BenchmarkScene::ImpossibleCorridorLoop);
        let mut m = Manifold::new();
        let up = m.add_chart(GeometryType::Euclidean);
        // Portal whose transform turns -z (walking direction) straight up (+y)
        m.create_portal_with_bounds(
            ChartId(0),
            up,
            Point3::new(0.0, 1.5, -4.8),
            Point3::new(0.0, 1.5, 4.5),
            Matrix4::from_angle_x(Deg(90.0)),
            Vector3::new(0.0, 0.0, 1.0),
            3.3,
            4.7,
            PortalShape::Rectangular,
        )
        .unwrap();
        ex.manifold = m;
        let walk = ExplorerInput {
            forward: true,
            ..Default::default()
        };
        let mut crossed = false;
        for f in 0..600 {
            crossed |= ex.step(&walk, 1.0 / 60.0, f as f32 / 60.0, 64, 64).is_some();
            assert!(
                ex.camera_pos.x.is_finite() && ex.camera_pos.y.is_finite() && ex.camera_pos.z.is_finite()
            );
            if crossed {
                break;
            }
        }
        assert!(crossed);
        assert!(ex.pitch.abs() <= 1.4 + 1e-6);
        // Walk one more frame after the crossing: still finite
        ex.step(&walk, 1.0 / 60.0, 11.0, 64, 64);
        assert!(ex.camera_pos.y.is_finite());
    }

    #[test]
    fn set_scene_keeps_tuning_and_resets_chart() {
        let mut ex = PortalExplorer::new(BenchmarkScene::ImpossibleCorridorLoop);
        ex.curvature_k = -1.3;
        ex.active_chart = ChartId(2);
        ex.set_scene(BenchmarkScene::RecursiveMirrorTunnel);
        assert_eq!(ex.active_chart, ChartId(0));
        assert_eq!(ex.curvature_k, -1.3);
        assert_eq!(ex.uniform.portal0_src[2], -3.0);
    }
}
