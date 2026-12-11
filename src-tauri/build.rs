use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=gs-bundle.zip");

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR not set"));
    let dest = out_dir.join("gs-bundle.zip");
    let src = PathBuf::from("gs-bundle.zip");

    if src.is_file() {
        std::fs::copy(&src, &dest).expect("Failed to copy gs-bundle.zip to OUT_DIR");
    } else {
        // Local source build without bundled Ghostscript: write empty placeholder
        // Runtime falls back to system Ghostscript if installed.
        std::fs::write(&dest, []).expect("Failed to write empty gs-bundle.zip placeholder");
    }

    tauri_build::build()
}
