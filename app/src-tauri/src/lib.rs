mod perf;
mod store;
mod vault;

#[cfg(target_os = "linux")]
mod native_pen;
#[cfg(windows)]
mod native_pen_windows;

use tauri_kit::BuilderExt;

/// A plain native window to compare the writing feel with (the desktop systems; Android has its own line).
#[tauri::command]
fn open_native_pen(app: tauri::AppHandle, pressure: bool) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let handle = app.clone();
        app.run_on_main_thread(move || native_pen::open(handle, pressure))
            .map_err(|e| e.to_string())
    }
    #[cfg(windows)]
    {
        native_pen_windows::open(app, pressure);
        Ok(())
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = (app, pressure);
        Err("PC のみ".into())
    }
}

/// GTK 3 merges the pen's motion events into one per frame before the web view sees them, which turns a
/// fast line into long straight pieces. Without that the page gets every point (`getCoalescedEvents`).
#[cfg(target_os = "linux")]
fn keep_every_motion_event(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    window.with_webview(|webview| {
        use gtk::prelude::*;
        let view = webview.inner();
        if let Some(window) = view.window() {
            window.set_event_compression(false);
        }
        view.connect_realize(|view| {
            if let Some(window) = view.window() {
                window.set_event_compression(false);
            }
        });
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .with_single_instance()
        .setup(|_app| {
            #[cfg(target_os = "linux")]
            {
                use tauri::Manager;
                if let Some(window) = _app.get_webview_window("main") {
                    keep_every_motion_event(&window)?;
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            tauri_kit::commands::open_devtools,
            open_native_pen,
            store::memos_list,
            store::memo_load,
            store::memo_save,
            store::memo_append,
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
