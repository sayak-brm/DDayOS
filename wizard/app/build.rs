//! The look is shared with DDayOS itself: one source, in host/ui.
fn main() {
    let from = std::path::Path::new("../../host/ui");
    std::fs::create_dir_all("ui/shared").unwrap();
    for f in ["base.css", "sans.woff2", "mono.woff2", "icon.svg"] { println!("cargo:rerun-if-changed=../../host/ui/{f}"); std::fs::copy(from.join(f), format!("ui/shared/{f}")).unwrap(); }
    println!("cargo:rerun-if-changed=ui");
    tauri_build::build()
}
