//! Executable verification for `docs/FEATURE_CATALOG.md`.
//!
//! Each `FEAT-XX` row in the catalog is exercised here through the crate's public API
//! (unit tests inside `src/` cover internals). `catalog_and_tests_stay_in_sync` fails if a
//! catalog row has no test below, or a test cites an ID the catalog does not list.

use cgmath::{InnerSpace, Matrix4, Point3, SquareMatrix, Vector3};
use metatopia_engine::manifold::{
    Chart, ChartId, GeometryType, LocalCoordinate, Manifold, ManifoldRaycaster, Metric, PortalShape,
};
use metatopia_engine::photonics::{PhotonicsConfig, PhotonicsSimulator};
use metatopia_engine::portal_explorer::{BenchmarkScene, ExplorerInput, PortalExplorer};
#[cfg(feature = "native")]
use metatopia_engine::quickstart::CaptureOptions;
use metatopia_engine::relativity::{
    KerrBlackHole, MorrisThorneWormhole, SchwarzschildBlackHole, WormholeState,
};
use std::collections::BTreeSet;

/// FEAT-01: Euclidean / hyperbolic charts and their metrics.
#[test]
fn feat_01_manifold_charts_and_metrics() {
    let mut m = Manifold::new();
    let h = m.add_chart(GeometryType::Hyperbolic);
    assert_eq!(m.charts().len(), 2);
    m.set_active_chart(h);
    assert_eq!(m.active_chart().id(), h);
    // Poincare-ball points stay inside the unit ball whatever the local coordinate
    let chart = Chart::new(ChartId(9), GeometryType::Hyperbolic);
    let w = chart.to_world(LocalCoordinate::new(5.0, 0.0, 0.0));
    assert!(Vector3::new(w.x, w.y, w.z).magnitude() < 1.0);
}

/// FEAT-02: Portals between charts, crossing detection with chart hand-off.
#[test]
fn feat_02_portal_crossing_changes_chart() {
    let mut m = Manifold::new();
    let b = m.add_chart(GeometryType::Hyperbolic);
    m.create_portal_with_bounds(
        ChartId(0),
        b,
        Point3::new(0.0, 1.5, -5.0),
        Point3::new(0.0, 1.5, 5.0),
        Matrix4::identity(),
        Vector3::new(0.0, 0.0, 1.0),
        3.0,
        3.0,
        PortalShape::Rectangular,
    )
    .unwrap();
    let hit = m.check_portal_crossing(
        ChartId(0),
        Point3::new(0.0, 1.5, -4.9),
        Point3::new(0.0, 1.5, -5.1),
        Vector3::new(0.0, 0.0, -1.0),
    );
    let (pos, _, chart, _) = hit.expect("segment through the aperture must cross");
    assert_eq!(chart, b);
    assert!((pos.z - 5.0).abs() < 0.2);
}

/// FEAT-03: Geodesic ray casting that continues through portals.
#[test]
fn feat_03_geodesic_raycast_through_portal() {
    let mut m = Manifold::new();
    let b = m.add_chart(GeometryType::Euclidean);
    m.create_portal_with_bounds(
        ChartId(0),
        b,
        Point3::new(0.0, 1.5, -5.0),
        Point3::new(0.0, 1.5, -5.0),
        Matrix4::identity(),
        Vector3::new(0.0, 0.0, 1.0),
        4.4,
        4.4,
        PortalShape::Circular,
    )
    .unwrap();
    let trace = ManifoldRaycaster::cast_geodesic_ray(
        &m,
        Point3::new(0.0, 1.5, 0.0),
        Vector3::new(0.0, 0.0, -1.0),
        ChartId(0),
        16.0,
        0.25,
        4,
    );
    assert!(trace.portal_jumps >= 1);
    assert!(trace.segments.iter().any(|s| s.chart == b));
}

/// FEAT-04: Non-orientable Klein bottle K3 topology (wrap flips handedness).
#[test]
fn feat_04_klein_bottle_parity() {
    let chart = Chart::new(ChartId(1), GeometryType::KleinBottle);
    let (_, vel, parity) =
        chart.wrap_coordinates_with_parity(LocalCoordinate::new(3.5, 2.0, 12.0), Vector3::new(1.0, 0.0, 2.0));
    assert_eq!(parity, -1);
    assert!((vel.x + 1.0).abs() < 1e-4);
    let d = Metric::klein_bottle_distance_3d(Point3::new(4.0, 0.0, -9.0), Point3::new(-4.0, 0.0, 9.0), 20.0);
    assert!((d - 2.0).abs() < 1e-3);
}

/// FEAT-05: Schwarzschild black hole null-geodesic lensing (RK4).
#[test]
fn feat_05_schwarzschild_lensing() {
    let bh = SchwarzschildBlackHole::new(Point3::new(0.0, 0.0, 0.0), 1.0);
    assert!((bh.isco_radius() - 3.0).abs() < 1e-6);
    let ray = bh.trace_null_ray_rk4(
        Point3::new(-3.0, 0.0, 10.0),
        Vector3::new(0.0, 0.0, -1.0),
        0.05,
        400,
    );
    assert!(!ray.captured_by_horizon);
    assert!(ray.final_direction.x > 0.0, "light must bend toward the mass");
}

/// FEAT-06: Rotating Kerr black hole (horizons, ISCO, ergoregion, frame dragging).
#[test]
fn feat_06_kerr_black_hole() {
    let mut bh = KerrBlackHole::new(Point3::new(0.0, 0.0, 0.0), 1.0, 0.0);
    assert!((bh.isco_radius(true) - 6.0).abs() < 1e-4);
    let probe = Point3::new(1.75, 0.0, 0.0);
    assert!(!bh.in_ergoregion(probe));
    bh.set_spin(0.95);
    assert!(bh.in_ergoregion(probe));
    // Single-split Penrose bound 1/2 (sqrt(2M/r+) - 1) = 11.7% at a* = 0.95;
    // total extractable rotational energy 1 - M_irr/M = 19.0%
    assert!((bh.penrose_max_efficiency() - 0.1173).abs() < 0.001);
    assert!((bh.extractable_energy_fraction() - 0.190).abs() < 0.001);
}

/// FEAT-07: Morris-Thorne traversable wormhole between two charts.
#[test]
fn feat_07_wormhole_traversal() {
    let wh = MorrisThorneWormhole::new(
        ChartId(0),
        ChartId(1),
        Point3::new(-4.0, 1.8, -6.0),
        Point3::new(4.0, 1.8, -6.0),
        1.2,
    );
    let mut s = WormholeState {
        l: 3.0,
        theta: std::f32::consts::FRAC_PI_2,
        phi: 0.0,
        dl: -2.5,
        dtheta: 0.0,
        dphi: 0.05,
    };
    assert_eq!(wh.active_chart(s.l), ChartId(0));
    for _ in 0..160 {
        s = wh.step_geodesic_rk4(&s, 0.02);
    }
    assert_eq!(wh.active_chart(s.l), ChartId(1));
}

/// FEAT-08: GPU-to-silicon-photonics optical interconnect link budget.
#[test]
fn feat_08_photonics_link_budget() {
    let sim = PhotonicsSimulator::new(PhotonicsConfig::default());
    let m = &sim.metrics;
    assert!(m.optical_insertion_loss_db > 0.0);
    assert!(m.optical_effective_bandwidth_tbps <= m.optical_raw_bandwidth_tbps);
    assert!(m.photocurrent_ma > 0.0);
}

/// FEAT-09: 4-chart portal explorer shared by the native benchmark and the wasm32 build.
#[test]
fn feat_09_portal_explorer_loop() {
    let mut ex = PortalExplorer::new(BenchmarkScene::ImpossibleCorridorLoop);
    let walk = ExplorerInput {
        forward: true,
        ..Default::default()
    };
    for f in 0..2000 {
        ex.step(&walk, 1.0 / 60.0, f as f32 / 60.0, 320, 180);
        if ex.crossings == 4 {
            break;
        }
    }
    assert_eq!(ex.crossings, 4);
    assert_eq!(ex.active_chart, ChartId(0));
}

/// FEAT-10: Every WGSL shader in `shaders/` parses and validates with naga (wgpu's front-end).
#[test]
fn feat_10_all_shaders_validate() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders");
    let mut validated = 0;
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("wgsl") {
            continue;
        }
        let module = naga::front::wgsl::parse_str(&std::fs::read_to_string(&path).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
        validated += 1;
    }
    assert!(validated >= 14, "only {validated} shaders found");
}

/// FEAT-11: Headless offscreen frame capture for any quickstart game (`--capture`).
#[cfg(feature = "native")]
#[test]
fn feat_11_capture_cli_options() {
    let args = [
        "game",
        "--capture",
        "out",
        "--frames",
        "120",
        "--fps",
        "30",
        "--size",
        "640x360",
    ];
    let o = CaptureOptions::from_args(args.iter().map(|s| s.to_string())).unwrap();
    assert_eq!((o.frames, o.fps, o.width, o.height), (120, 30.0, 640, 360));
    assert!(CaptureOptions::from_args(["game".to_string()]).is_none());
}

/// Every `FEAT-XX` row in docs/FEATURE_CATALOG.md has a `feat_xx_*` test here, and vice versa.
#[test]
fn catalog_and_tests_stay_in_sync() {
    let catalog = include_str!("../docs/FEATURE_CATALOG.md");
    let ids = |text: &str, prefix: &str| -> BTreeSet<String> {
        text.match_indices(prefix)
            .filter_map(|(i, _)| text.get(i + prefix.len()..i + prefix.len() + 2))
            .filter(|n| n.chars().all(|c| c.is_ascii_digit()))
            .map(str::to_string)
            .collect()
    };
    let in_catalog: BTreeSet<String> = catalog
        .lines()
        .filter(|l| l.starts_with("| FEAT-"))
        .flat_map(|l| ids(l, "FEAT-"))
        .collect();
    let in_tests = ids(include_str!("feature_catalog.rs"), "fn feat_");
    assert!(!in_catalog.is_empty());
    assert_eq!(in_catalog, in_tests, "catalog rows vs feat_xx tests");
}
