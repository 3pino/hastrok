mod document;
mod memos;
mod vault;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use serde_json::value::RawValue;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_kit::BuilderExt;

use memos::{Event, Store};

/// Where new memos go, inside the saving folder.
const NEW_MEMOS: &str = "hastrok";

type Memos<'a> = State<'a, Arc<Store>>;
type Objects = Vec<Box<RawValue>>;

fn data(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}

fn saving_folder(app: &AppHandle) -> Result<PathBuf, String> {
    vault::folder(&data(app)?)
        .map(PathBuf::from)
        .ok_or_else(|| "no folder is chosen".into())
}

fn shown(path: PathBuf) -> String {
    path.to_string_lossy().into_owned()
}

#[tauri::command(async)]
fn memos_list(app: AppHandle, store: Memos) -> Result<Vec<vault::MemoInfo>, String> {
    // Before looking: what an earlier run left unwritten
    store.recover();
    vault::list(&data(&app)?, &saving_folder(&app)?).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn memo_new(app: AppHandle, store: Memos, name: String) -> Result<String, String> {
    store
        .new_path(&saving_folder(&app)?.join(NEW_MEMOS), &name)
        .map(shown)
}

#[tauri::command(async)]
fn memo_open(store: Memos, id: String) -> Result<Objects, String> {
    store.open(&id)
}

#[tauri::command(async)]
fn memo_change(store: Memos, id: String, change: String) -> Result<(), String> {
    store.change(&id, &change)
}

#[tauri::command(async)]
fn memo_check(store: Memos, id: String) -> Result<Option<Objects>, String> {
    Ok(store.check(&id))
}

#[tauri::command(async)]
fn memo_flush(store: Memos, id: String) -> Result<String, String> {
    store.flush(&id).map(shown)
}

#[tauri::command(async)]
fn memo_close(store: Memos, id: String) -> Result<String, String> {
    store.close(&id).map(shown)
}

#[tauri::command(async)]
fn memo_read(id: String) -> Result<Objects, String> {
    memos::read_objects(Path::new(&id))
}

#[tauri::command(async)]
fn thumb_save(app: AppHandle, id: String, data: String) -> Result<(), String> {
    vault::save_thumb(&self::data(&app)?, &id, &data)
}

#[tauri::command(async)]
fn folder_get(app: AppHandle) -> Result<Option<String>, String> {
    Ok(vault::folder(&data(&app)?))
}

#[tauri::command(async)]
fn folder_set(app: AppHandle, path: String) -> Result<(), String> {
    vault::set_folder(&data(&app)?, &path)
}

#[tauri::command(async)]
fn folder_vaults(app: AppHandle) -> Vec<String> {
    vault::vaults(&app)
}

#[tauri::command(async)]
fn folder_browse(path: Option<String>) -> Result<vault::Browse, String> {
    vault::browse(path.as_deref())
}

#[derive(serde::Serialize, Clone)]
struct Told {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    objects: Option<Objects>,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<PathBuf>,
}

/// Pass what happened to a memo on to the screen.
fn tell(app: &AppHandle, event: Event) {
    let (name, id, objects, path) = match event {
        Event::Reloaded { id, objects } => ("memo-reloaded", id, Some(objects), None),
        Event::Moved { id, path } => ("memo-moved", id, None, Some(path)),
        Event::Failed { id } => ("memo-failed", id, None, None),
        Event::Saved { id } => ("memo-saved", id, None, None),
    };
    if let Err(error) = app.emit(name, Told { id, objects, path }) {
        eprintln!("failed to send {name}: {error}");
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
        .setup(|app| {
            let handle = app.handle().clone();
            let journals = app.path().app_data_dir()?.join("journal");
            app.manage(Store::new(journals, move |event| tell(&handle, event)));
            #[cfg(target_os = "linux")]
            if let Some(window) = app.get_webview_window("main") {
                keep_every_motion_event(&window)?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            tauri_kit::commands::open_devtools,
            memos_list,
            memo_new,
            memo_open,
            memo_change,
            memo_check,
            memo_flush,
            memo_close,
            memo_read,
            thumb_save,
            folder_get,
            folder_set,
            folder_vaults,
            folder_browse,
        ]);

    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_dialog::init());

    #[cfg(target_os = "android")]
    let builder = builder.plugin(tauri_plugin_shizuku::init());

    builder
        .run(tauri::generate_context!())
        .expect("failed to start Hastrok");
}
