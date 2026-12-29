const COMMANDS: &[&str] = &["configure", "remove", "started"];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .build();
}
