mod perf;
mod store;
mod vault;

#[cfg(target_os = "linux")]
mod native_pen;

use tauri_kit::BuilderExt;

/// A plain GTK window to compare the writing feel with (Linux only).
#[tauri::command]
fn open_native_pen(app: tauri::AppHandle, pressure: bool) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let handle = app.clone();
        app.run_on_main_thread(move || native_pen::open(handle, pressure))
            .map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, pressure);
        Err("Linux のみ".into())
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .with_single_instance()
        .invoke_handler(tauri::generate_handler![
            tauri_kit::commands::open_devtools,
            open_native_pen,
            store::memos_list,
            store::memo_load,
            store::memo_save,
            perf::perf_launch,
            perf::perf_memory,
            perf::measure_log,
            perf::measure_read,
            vault::vault_find,
            vault::vault_scan,
        ]);

    #[cfg(target_os = "android")]
    let builder = builder
        .plugin(tauri_plugin_ink::init())
        .plugin(tauri_plugin_shizuku::init());

    builder
        .run(tauri::generate_context!())
        .expect("failed to start Hastrok");
}
