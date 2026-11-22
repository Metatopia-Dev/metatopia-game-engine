# AGENTS.md — `metatopia-game-engine` Engineering Rules

## Architecture Overview
- `src/`: Library crate `metatopia_engine` (geometry, manifold math, collision, physics, AI, photonics, scripting, net, terrain).
- `src/studio/`: Modularized 3D workbench & Apple Metal / wgpu runtime (`types`, `math_utils`, `mesh_primitives`, `mesh_builder`, `gpu_pipeline`, `state`, `simulation`, `ui_overlays`, `ui_editor`, `runtime`, `video_export`).
- `src/main.rs`: Thin binary entrypoint dispatching `--verify`, `--record-video`, or interactive desktop runtime.
- `shaders/`, `tests/`, `examples/`: WGSL PBR/shadow shaders, integration tests, and sample scenes.

## Canonical Skills
- Rust Systems & Performance: `/Users/iliaschrysovergis/.gemini/config/skills/rust-go-systems/SKILL.md`
- 3D Rendering & WebGPU: `/Users/iliaschrysovergis/.gemini/config/skills/threejs-webgpu/SKILL.md`
- Engineering & TDD Verification: `/Users/iliaschrysovergis/.gemini/config/skills/principal-engineering/SKILL.md`
- Sovereign Quality Gate (`GWI`): `/Users/iliaschrysovergis/.gemini/config/skills/goldwood-gwi/SKILL.md`

## Mandatory Verification Gate
Before committing any change, run `./scripts/quality_gate.sh` (`cargo fmt --check`, `cargo clippy --lib --bin metatopia --tests -- -D warnings`, `cargo test`, `cargo check --examples`).
