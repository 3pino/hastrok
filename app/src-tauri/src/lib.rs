#[cfg(target_os = "android")]
mod android;
mod document;
mod files;
#[cfg(windows)]
mod jumplist;
mod memos;
mod prefs;
mod vault;
mod watch;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use serde_json::{value::RawValue, Map, Value};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_kit::{
    app_paths::{self, AppPaths, WorksHome},
    platform::{PlatformInfo, DEFAULT_GLOBAL_NAME},
    BuilderExt,
};
use tauri_plugin_diag::{DiagConfig, DiagExt};

use memos::{Event, Store};
use watch::Watch;

const APP_ID: &str = "hastrok";

/// The app's own folder, for what this device keeps: `~/.3pino-works/hastrok/`, and inside the app's files on
/// Android.
struct Home(AppPaths);

/// Android has its own in `MainActivity.kt`.
#[cfg(desktop)]
const SHORTCUTS: &[(&str, &str)] = &[("新しい白紙", "--new"), ("前回のメモ", "--previous")];

type Memos<'a> = State<'a, Arc<Store>>;
type Objects = Vec<Box<RawValue>>;

#[cfg(desktop)]
struct Launch(std::sync::Mutex<Option<String>>);

#[cfg(desktop)]
impl Launch {
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// The shortcut in a command line, without its `--`.
#[cfg(desktop)]
fn asked(args: impl IntoIterator<Item = String>) -> Option<String> {
    args.into_iter()
        .skip(1)
        .find(|a| SHORTCUTS.iter().any(|(_, argument)| a == argument))
        .map(|a| a.trim_start_matches('-').into())
}

#[cfg(desktop)]
fn second_launch(app: &AppHandle, args: Vec<String>) {
    tauri_kit::show_main_window(app);
    let (Some(action), Some(launch)) = (asked(args), app.try_state::<Launch>()) else {
        return;
    };
    *launch.lock() = Some(action);
    if let Err(error) = app.emit("launch", ()) {
        eprintln!("failed to tell of the launch: {error}");
    }
}

fn settings_file(app: &AppHandle) -> PathBuf {
    app.state::<Home>().0.settings_jsonc()
}

fn data(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.state::<Home>().0.local_dir())
}

fn cache(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.state::<Home>().0.cache_dir())
}

#[cfg(desktop)]
fn home() -> Result<AppPaths, app_paths::PathError> {
    WorksHome::resolve()?.app(APP_ID)
}

#[cfg(target_os = "android")]
fn home(files_dir: &str) -> Result<AppPaths, app_paths::PathError> {
    WorksHome::from_android_files_dir(files_dir)?.app(APP_ID)
}

/// The log is sent to the server only when the user asks, to the one Pinohub knows.
fn diag_config() -> DiagConfig {
    DiagConfig::new(APP_ID, "Hastrok", env!("CARGO_PKG_VERSION")).server_url(|ctx| {
        tauri_plugin_pinohub::get_server(ctx.app)
            .ok()
            .map(|s| s.url)
            .filter(|u| !u.is_empty())
    })
}

/// Fails when the folder is not there: nothing makes it anew.
fn saving_folder(app: &AppHandle) -> Result<PathBuf, String> {
    vault::existing_folder(&data(app)?)
}

fn shown(path: PathBuf) -> String {
    path.to_string_lossy().into_owned()
}

#[tauri::command(async)]
fn memos_list(app: AppHandle, store: Memos) -> Result<vault::Listing, String> {
    // Before looking: what an earlier run left unwritten
    store.recover();
    vault::list(&cache(&app)?, &saving_folder(&app)?).map_err(|e| e.to_string())
}

/// Without `folder`, in the folder for new memos.
#[tauri::command(async)]
fn memo_new(
    app: AppHandle,
    store: Memos,
    name: String,
    folder: Option<String>,
) -> Result<String, String> {
    let root = saving_folder(&app)?;
    let folder = folder.unwrap_or_else(|| vault::new_memo_folder(&settings_file(&app), &root));
    let mut dir = files::resolve(&root, &folder).map_err(|e| e.to_string())?;
    // A file in the way: the memo must still go somewhere
    if dir.is_file() {
        dir = root.join(vault::DEFAULT_NEW_MEMOS);
    }
    store.new_path(&dir, &name).map(shown)
}

#[tauri::command(async)]
fn memo_open(app: AppHandle, store: Memos, id: String) -> Result<Objects, String> {
    // Without the folder the memo would look empty
    saving_folder(&app)?;
    let objects = store.open(&id)?;
    vault::set_last(&data(&app)?, &store.path(&id));
    Ok(objects)
}

#[tauri::command(async)]
fn memo_previous(app: AppHandle) -> Result<Option<String>, String> {
    let data = data(&app)?;
    let root = saving_folder(&app)?;
    if let Some(last) = vault::last(&data) {
        if Path::new(&last).starts_with(&root) {
            return Ok(Some(last));
        }
    }
    let listing = vault::list(&cache(&app)?, &root).map_err(|e| e.to_string())?;
    Ok(listing.memos.into_iter().next().map(|m| m.id))
}

#[tauri::command(async)]
fn memo_change(app: AppHandle, store: Memos, id: String, change: String) -> Result<(), String> {
    store.change(&id, &change)?;
    // A new memo is the last one from its first line on, however the app ends
    vault::remember_last(&data(&app)?, &store.path(&id));
    Ok(())
}

#[tauri::command(async)]
fn memo_check(store: Memos, id: String) -> Result<Option<Objects>, String> {
    Ok(store.check(&id))
}

#[tauri::command(async)]
fn memo_reload(store: Memos, id: String) -> Result<Objects, String> {
    store.reload(&id)
}

#[tauri::command(async)]
fn memo_flush(app: AppHandle, store: Memos, id: String) -> Result<String, String> {
    let path = store.flush(&id)?;
    vault::set_last(&data(&app)?, &path);
    Ok(shown(path))
}

#[tauri::command(async)]
fn memo_close(app: AppHandle, store: Memos, id: String) -> Result<String, String> {
    let path = store.close(&id)?;
    vault::set_last(&data(&app)?, &path);
    Ok(shown(path))
}

#[tauri::command(async)]
fn memo_read(id: String) -> Result<Objects, String> {
    memos::read_objects(Path::new(&id))
}

#[tauri::command(async)]
fn thumb_save(app: AppHandle, id: String, data: String) -> Result<(), String> {
    vault::save_thumb(&cache(&app)?, &id, &data)
}

#[tauri::command(async)]
fn folder_get(app: AppHandle) -> Result<Option<String>, String> {
    Ok(vault::folder(&data(&app)?))
}

#[tauri::command(async)]
fn folder_set(app: AppHandle, path: String) -> Result<(), String> {
    vault::set_folder(&data(&app)?, &path)
}

/// Only Android needs this; elsewhere the screen opens the dialog itself.
#[tauri::command(async)]
fn folder_pick(app: AppHandle) -> Result<Option<String>, String> {
    #[cfg(target_os = "android")]
    return android::pick_folder(&app);
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("unsupported".into())
    }
}

#[tauri::command(async)]
fn new_folder_get(app: AppHandle) -> Result<String, String> {
    Ok(vault::new_memo_folder(
        &settings_file(&app),
        &saving_folder(&app)?,
    ))
}

#[tauri::command(async)]
fn new_folder_set(app: AppHandle, folder: String) -> Result<(), String> {
    let root = saving_folder(&app)?;
    files::resolve(&root, &folder).map_err(|e| e.to_string())?;
    vault::set_new_memo_folder(&settings_file(&app), &folder)
}

#[tauri::command(async)]
fn prefs_get(app: AppHandle) -> Result<Map<String, Value>, String> {
    Ok(prefs::get(&settings_file(&app), &data(&app)?))
}

#[tauri::command(async)]
fn prefs_set(app: AppHandle, changed: Map<String, Value>) -> Result<(), String> {
    prefs::set(&settings_file(&app), &data(&app)?, changed)
}

#[tauri::command(async)]
fn item_create(app: AppHandle, parent: String, name: String) -> Result<String, String> {
    files::new_folder(&saving_folder(&app)?, &parent, &name).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn item_rename(app: AppHandle, store: Memos, path: String, name: String) -> Result<String, String> {
    let root = saving_folder(&app)?;
    let new = files::rename(&root, &store, &path, &name).map_err(|e| e.to_string())?;
    moved(&app, &root, &path, &new)?;
    Ok(new)
}

/// What is remembered by its path goes along with what was renamed or moved.
fn moved(app: &AppHandle, root: &Path, from: &str, to: &str) -> Result<(), String> {
    vault::moved_new_memo_folder(&settings_file(app), root, from, to);
    let at = |path| files::resolve(root, path).map_err(|e| e.to_string());
    vault::moved_last(&data(app)?, &at(from)?, &at(to)?);
    Ok(())
}

#[tauri::command(async)]
fn item_move(app: AppHandle, store: Memos, path: String, folder: String) -> Result<String, String> {
    let root = saving_folder(&app)?;
    let new = files::move_into(&root, &store, &path, &folder).map_err(|e| e.to_string())?;
    moved(&app, &root, &path, &new)?;
    Ok(new)
}

#[tauri::command(async)]
fn item_delete(app: AppHandle, store: Memos, path: String) -> Result<(), String> {
    files::remove(&saving_folder(&app)?, &store, &path).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn launch_take(app: AppHandle) -> Option<String> {
    #[cfg(target_os = "android")]
    return android::take_launch(&app);
    #[cfg(desktop)]
    app.state::<Launch>().lock().take()
}

#[tauri::command(async)]
fn ink_ready(app: AppHandle) -> Result<bool, String> {
    #[cfg(target_os = "android")]
    return android::ink_ready(&app);
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("unsupported".into())
    }
}

#[tauri::command(async)]
fn ink_prepare(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "android")]
    return android::ink_prepare(&app);
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Err("unsupported".into())
    }
}

/// The letters of handwriting, a string for each line of `lines` (`lib/ink.ts`); `before` is the text they go after.
#[tauri::command(async)]
fn ink_read(app: AppHandle, lines: Value, before: String) -> Result<Vec<String>, String> {
    #[cfg(target_os = "android")]
    return android::ink_read(&app, lines.to_string(), before);
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, lines, before);
        Err("unsupported".into())
    }
}

#[tauri::command(async)]
fn bars_set(app: AppHandle, dark: Option<bool>) -> Result<(), String> {
    #[cfg(target_os = "android")]
    return android::set_bars(&app, dark);
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, dark);
        Ok(())
    }
}

/// Watch the open memo `memo`, or else the folder `folder` of the Vault, for changes made by others; with
/// neither, nothing. False when there is no folder to watch yet.
#[tauri::command(async)]
fn watch(
    app: AppHandle,
    store: Memos,
    watching: State<Watch>,
    folder: Option<String>,
    memo: Option<String>,
) -> Result<bool, String> {
    let (dir, file) = match (memo.as_deref(), folder.as_deref()) {
        (Some(id), _) => {
            let path = store.path(id);
            let file = path.file_name().map(|n| n.to_owned());
            (path.parent().map(Path::to_owned), file)
        }
        (None, Some(folder)) => {
            let root = saving_folder(&app)?;
            let dir = files::resolve(&root, folder).map_err(|e| e.to_string())?;
            (Some(dir), None)
        }
        (None, None) => (None, None),
    };
    let dir = dir.filter(|d| d.is_dir());
    let watched = dir.is_some();
    // Without the saving folder the folder itself stands in for it
    let root = saving_folder(&app).ok().or_else(|| dir.clone());
    let store = store.inner().clone();
    let folder = root.as_deref().zip(dir.as_deref());
    watching
        .set(folder, move |paths| match (&memo, &file) {
            (Some(id), Some(file)) => {
                if paths
                    .iter()
                    .any(|p| p.file_name() == Some(file.as_os_str()))
                {
                    if let Some(objects) = store.check(id) {
                        tell(
                            &app,
                            Event::Reloaded {
                                id: id.clone(),
                                objects,
                            },
                        );
                    }
                }
            }
            _ => {
                if paths.iter().any(|p| is_listed(p)) {
                    if let Err(error) = app.emit("vault-changed", ()) {
                        eprintln!("failed to tell of a change: {error}");
                    }
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(watched)
}

/// Whether a change at `path` can change what the list shows. A note written in Obsidian cannot; anything that
/// is gone or is a folder can.
fn is_listed(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    !name.starts_with('.') && (vault::is_memo(name) || !path.is_file())
}

#[derive(serde::Serialize, Clone)]
struct Told {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    objects: Option<Objects>,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<PathBuf>,
}

fn tell(app: &AppHandle, event: Event) {
    let (name, id, objects, path) = match event {
        Event::Reloaded { id, objects } => ("memo-reloaded", id, Some(objects), None),
        Event::Moved { id, path } => {
            // Neither the name nor the folder of a memo goes into the log
            app.diag().warn(
                "memo",
                "a memo could not be read and is saved as another one",
            );
            ("memo-moved", id, None, Some(path))
        }
        Event::Failed { id } => {
            app.diag().warn("memo", "a memo could not be written");
            ("memo-failed", id, None, None)
        }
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
    let context = tauri::generate_context!();
    #[cfg(windows)]
    jumplist::set_app_id(&context.config().identifier);

    // What the app manages goes into `app/`, which is made before anything keeps a path inside the app's folder
    // (on Android by `android::init`)
    #[cfg(desktop)]
    let paths = home().expect("failed to find the app's folder");
    #[cfg(desktop)]
    app_paths::fs::ensure_dir(&paths.app_dir()).expect("failed to make the app's folder");

    let builder = tauri::Builder::default()
        .with_single_instance_args(|_app, _args| {
            #[cfg(desktop)]
            second_launch(_app, _args);
        })
        .with_platform(DEFAULT_GLOBAL_NAME, &PlatformInfo::detect());

    // Before the diagnostic log, which goes into `app/` when that is there
    #[cfg(target_os = "android")]
    let builder = builder.plugin(android::init());

    let builder = builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_diag::init(diag_config()))
        .plugin(tauri_plugin_pinohub::init())
        .plugin(tauri_plugin_theme::init(APP_ID))
        .with_updater();

    #[cfg(desktop)]
    let builder = builder.with_window_state_at(paths.window_state_json());

    let builder = builder
        // Registered after the single-instance and window-state plugins
        .plugin(tauri_plugin_update_restart::init(APP_ID))
        .setup(move |app| {
            let handle = app.handle().clone();
            #[cfg(target_os = "android")]
            let paths = home(&android::files_dir(&handle))?;
            let data = paths.local_dir();
            app.manage(Home(paths));
            app.manage(Store::new(
                data.join("journal"),
                move || vault::folder(&data).map(PathBuf::from),
                move |event| tell(&handle, event),
            ));
            app.manage(Watch::default());
            #[cfg(desktop)]
            app.manage(Launch(std::sync::Mutex::new(asked(std::env::args()))));
            #[cfg(windows)]
            jumplist::set(app.config().identifier.clone(), SHORTCUTS);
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
            memo_previous,
            memo_change,
            memo_check,
            memo_reload,
            memo_flush,
            memo_close,
            memo_read,
            thumb_save,
            folder_get,
            folder_set,
            folder_pick,
            new_folder_get,
            new_folder_set,
            item_create,
            item_rename,
            item_move,
            item_delete,
            launch_take,
            watch,
            bars_set,
            ink_ready,
            ink_prepare,
            ink_read,
            prefs_get,
            prefs_set,
        ]);

    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_dev::init(APP_ID))
        .plugin(tauri_plugin_dialog::init());

    #[cfg(target_os = "android")]
    let builder = builder
        .plugin(tauri_plugin_apk_updater::init())
        .plugin(tauri_plugin_shizuku::init());

    builder.run(context).expect("failed to start Hastrok");
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf};

    pub fn temporary(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("hastrok-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn reads_what_a_shortcut_asks_for() {
        let line = |args: &[&str]| super::asked(args.iter().map(|a| a.to_string()));
        assert_eq!(line(&["hastrok", "--new"]).as_deref(), Some("new"));
        assert_eq!(
            line(&["hastrok", "--previous"]).as_deref(),
            Some("previous")
        );
        assert_eq!(line(&["hastrok"]), None);
        assert_eq!(line(&["--new"]), None);
    }
}
