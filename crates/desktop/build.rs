//! Generates the Tauri context (configuration, icons, permissions) at build time.

fn main() {
    tauri_build::build();
}
