mod studio;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "--verify") {
        if let Err(e) = studio::video_export::run_headless_verification() {
            eprintln!("Verification failed: {e}");
            std::process::exit(1);
        }
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--record-video") {
        let out_path = args
            .get(pos + 1)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("dist/macos/metatopia_macos_engine_demo.mp4"));
        if let Err(e) = studio::video_export::record_3d_engine_showcase_video(&out_path) {
            eprintln!("Video recording failed: {e}");
            std::process::exit(1);
        }
        return;
    }

    studio::runtime::run_interactive_engine();
}
