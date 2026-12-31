//! What needs Android's own code (`DevicePlugin.kt`): where the app's files are, the folder picker of the
//! system, what one of the app's shortcuts asked for, and the icons of the system's bars.

use serde::{Deserialize, Serialize};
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

/// Light icons on the system's bars over a dark screen; without `dark`, what goes with the system's theme.
pub fn set_bars(app: &AppHandle, dark: Option<bool>) -> Result<(), String> {
    app.state::<Device<Wry>>()
        .0
        .run_mobile_plugin::<()>("setBars", Bars { dark })
        .map_err(|e| e.to_string())
}

/// What a shortcut asked for since the last call.
pub fn take_launch(app: &AppHandle) -> Option<String> {
    app.state::<Device<Wry>>()
        .0
        .run_mobile_plugin::<Asked>("takeLaunch", ())
        .ok()?
        .action
}
