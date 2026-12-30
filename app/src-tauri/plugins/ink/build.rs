const COMMANDS: &[&str] = &["all_files_page", "configure", "remove", "started"];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .build();
}
