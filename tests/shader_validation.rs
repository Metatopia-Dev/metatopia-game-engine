//! Parses and validates every WGSL shader in `shaders/` with naga (the wgpu front-end),
//! so shader regressions fail `cargo test` instead of surfacing at pipeline creation.

use std::fs;
use std::path::Path;

#[test]
fn all_wgsl_shaders_parse_and_validate() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders");
    let mut checked = 0;
    let mut failures = Vec::new();

    let mut entries: Vec<_> = fs::read_dir(&dir)
        .expect("shaders/ directory")
        .flatten()
        .collect();
    entries.sort_by_key(|e| e.path());
    for entry in entries {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("wgsl") {
            continue;
        }
        let src = fs::read_to_string(&path).expect("read shader");
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        match naga::front::wgsl::parse_str(&src) {
            Err(e) => failures.push(format!("{name}: parse error:\n{}", e.emit_to_string(&src))),
            Ok(module) => {
                let mut validator = naga::valid::Validator::new(
                    naga::valid::ValidationFlags::all(),
                    naga::valid::Capabilities::all(),
                );
                if let Err(e) = validator.validate(&module) {
                    failures.push(format!("{name}: validation error: {e:?}"));
                }
            }
        }
        checked += 1;
    }

    assert!(checked >= 14, "expected at least 14 shaders, found {checked}");
    assert!(
        failures.is_empty(),
        "{} shader(s) failed:\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}
