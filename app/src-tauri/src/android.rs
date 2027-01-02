//! The other side is `DevicePlugin.kt`.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{
    plugin::{Builder, PluginHandle, TauriPlugin},
    AppHandle, Manager, Runtime, Wry,
};
use tauri_kit::app_paths;

struct Device<R: Runtime>(PluginHandle<R>);

struct FilesDir(String);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Files {
    files_dir: String,
}

#[derive(Deserialize)]
struct Picked {
    path: Option<String>,
}

#[derive(Deserialize)]
struct Asked {
    action: Option<String>,
}

#[derive(Serialize)]
struct Bars {
    dark: Option<bool>,
}

#[derive(Deserialize)]
struct Ready {
    ready: bool,
}

#[derive(Serialize)]
struct Writing {
    lines: String,
    before: String,
}

#[derive(Deserialize)]
struct Read {
    lines: Vec<String>,
}

pub fn init() -> TauriPlugin<Wry> {
    Builder::new("device")
        .setup(|app, api| {
            let handle = api.register_android_plugin("dev.hastrok.app", "DevicePlugin")?;
            let files: Files = handle.run_mobile_plugin("filesDir", ())?;
            // Before the plugins after this one keep a path inside the app's folder
            app_paths::fs::ensure_dir(&crate::home(&files.files_dir)?.app_dir())?;
            app.manage(FilesDir(files.files_dir));
            app.manage(Device(handle));
            Ok(())
        })
        .build()
}

/// The app's own files folder (`Context.getFilesDir`).
pub fn files_dir(app: &AppHandle) -> String {
    app.state::<FilesDir>().0.clone()
}

/// The folder chosen in the system's picker; `None` when the picker was left. Fails with `unsupported` for one
/// that has no path (a cloud storage). Waits for the user.
pub fn pick_folder(app: &AppHandle) -> Result<Option<String>, String> {
    app.state::<Device<Wry>>()
        .0
        .run_mobile_plugin::<Picked>("pickFolder", ())
        .map(|picked| picked.path)
        .map_err(|e| e.to_string())
}

pub fn set_bars(app: &AppHandle, dark: Option<bool>) -> Result<(), String> {
    app.state::<Device<Wry>>()
        .0
        .run_mobile_plugin::<()>("setBars", Bars { dark })
        .map_err(|e| e.to_string())
}

/// Whether the model that reads handwriting is on the device.
pub fn ink_ready(app: &AppHandle) -> Result<bool, String> {
    app.state::<Device<Wry>>()
        .0
        .run_mobile_plugin::<Ready>("inkReady", ())
        .map(|answer| answer.ready)
        .map_err(|e| e.to_string())
}

/// Download that model when it is not there. Waits for the download.
pub async fn ink_prepare(app: &AppHandle) -> Result<(), String> {
    app.state::<Device<Wry>>()
        .0
        .run_mobile_plugin::<()>("inkPrepare", ())
        .map_err(|e| e.to_string())
}

/// The letters of each line of writing; `lines` is the JSON `DevicePlugin.kt` describes.
pub fn ink_read(app: &AppHandle, lines: Value, before: String) -> Result<Vec<String>, String> {
    let lines = lines.to_string();
    app.state::<Device<Wry>>()
        .0
        .run_mobile_plugin::<Read>("inkRead", Writing { lines, before })
        .map(|read| read.lines)
        .map_err(|e| e.to_string())
}

pub fn take_launch(app: &AppHandle) -> Option<String> {
    app.state::<Device<Wry>>()
        .0
        .run_mobile_plugin::<Asked>("takeLaunch", ())
        .ok()?
        .action
}
