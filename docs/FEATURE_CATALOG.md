# Feature Catalog

Each row is verified by the matching `feat_xx_*` test in
[`tests/feature_catalog.rs`](../tests/feature_catalog.rs); that file also fails if this table and
the tests drift apart. Run with `cargo test --test feature_catalog`.

| ID | Feature | Entry point | Verified by |
| --- | --- | --- | --- |
| FEAT-01 | Multi-chart manifold (Euclidean, hyperbolic Poincaré ball, spherical, torus, Klein bottle) | `manifold::Manifold`, `manifold::Chart` | `feat_01_manifold_charts_and_metrics` |
| FEAT-02 | Portals with chart hand-off on crossing | `Manifold::check_portal_crossing` | `feat_02_portal_crossing_changes_chart` |
| FEAT-03 | Geodesic ray casting that continues through portals | `ManifoldRaycaster::cast_geodesic_ray` | `feat_03_geodesic_raycast_through_portal` |
| FEAT-04 | Non-orientable Klein bottle K³ (wrap flips handedness) | `Chart::wrap_coordinates_with_parity`, `Metric::klein_bottle_distance_3d` | `feat_04_klein_bottle_parity` |
| FEAT-05 | Schwarzschild black hole null-geodesic lensing (RK4) | `relativity::SchwarzschildBlackHole` | `feat_05_schwarzschild_lensing` |
| FEAT-06 | Rotating Kerr black hole: horizons, BPT ISCO, ergoregion, frame dragging, Penrose bound | `relativity::KerrBlackHole` | `feat_06_kerr_black_hole` |
| FEAT-07 | Morris–Thorne traversable wormhole between charts | `relativity::MorrisThorneWormhole` | `feat_07_wormhole_traversal` |
| FEAT-08 | GPU-to-silicon-photonics interconnect link budget | `photonics::PhotonicsSimulator` | `feat_08_photonics_link_budget` |
| FEAT-09 | 4-chart portal explorer shared by native and wasm32/WebGPU builds | `portal_explorer::PortalExplorer`, `web/portal` | `feat_09_portal_explorer_loop` |
| FEAT-10 | WGSL validation of every shader in `shaders/` (naga) | `tests/shader_validation.rs` | `feat_10_all_shaders_validate` |
| FEAT-11 | Headless offscreen frame capture for quickstart games | `quickstart::run_game --capture` | `feat_11_capture_cli_options` |
