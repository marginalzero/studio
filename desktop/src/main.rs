#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{sync::Arc, time::Duration};
use studio_desktop::{Profile, Studio, Target};
use studio_desktop::{Saved, Store, SystemVault};
use tauri::{Manager, State};
type Host<'a> = State<'a, Arc<Studio>>;
async fn work<T: Send + 'static>(
    host: Host<'_>,
    f: impl FnOnce(&Studio) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let studio = host.inner().clone();
    tauri::async_runtime::spawn_blocking(move || f(&studio))
        .await
        .map_err(|_| "Operation interrupted".to_string())?
}
type Settings<'a> = State<'a, Arc<Store>>;
#[tauri::command]
fn profiles(db: Settings) -> Result<Vec<Saved>, String> {
    db.list()
}
#[tauri::command]
async fn save_profile(
    db: Settings<'_>,
    id: Option<String>,
    profile: Profile,
    secret: Option<String>,
) -> Result<Saved, String> {
    let store = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.save(id.as_deref(), profile, secret.as_deref())
    })
    .await
    .map_err(|_| "Save interrupted".to_string())?
}
#[tauri::command]
async fn delete_profile(db: Settings<'_>, id: String) -> Result<(), String> {
    let store = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.delete(&id))
        .await
        .map_err(|_| "Delete interrupted".to_string())?
}
fn identity(
    db: &Store,
    profile: &Profile,
    saved: Option<String>,
    secret: Option<String>,
) -> Result<String, String> {
    if let Some(id) = saved {
        db.credential(&id, profile)
    } else {
        Ok(secret.unwrap_or_default())
    }
}
#[tauri::command]
async fn connect(
    host: Host<'_>,
    db: Settings<'_>,
    profile: Profile,
    saved: Option<String>,
    secret: Option<String>,
) -> Result<Target, String> {
    let store = db.inner().clone();
    work(host, move |s| {
        let auth = identity(&store, &profile, saved, secret)?;
        s.connect_with(profile, &auth)
    })
    .await
}
#[tauri::command]
async fn test_connection(
    host: Host<'_>,
    db: Settings<'_>,
    profile: Profile,
    saved: Option<String>,
    secret: Option<String>,
) -> Result<u8, String> {
    let store = db.inner().clone();
    work(host, move |s| {
        let auth = identity(&store, &profile, saved, secret)?;
        s.test_with(profile, &auth)
    })
    .await
}
#[tauri::command]
fn disconnect(host: Host, id: String) {
    host.disconnect(&id)
}
#[tauri::command]
async fn catalog(host: Host<'_>, id: String) -> Result<Vec<studio_desktop::Object>, String> {
    work(host, move |s| s.catalog(&id)).await
}
#[tauri::command]
async fn describe(
    host: Host<'_>,
    id: String,
    name: String,
) -> Result<Vec<studio_desktop::Column>, String> {
    work(host, move |s| s.describe(&id, &name)).await
}
#[tauri::command]
async fn inspect(
    host: Host<'_>,
    id: String,
    name: String,
    offset: Option<u64>,
) -> Result<studio_desktop::Descriptor, String> {
    work(host, move |s| s.inspect(&id, &name, offset)).await
}
#[tauri::command]
async fn preview(
    host: Host<'_>,
    id: String,
    spec: studio_desktop::Preview,
) -> Result<studio_desktop::Page, String> {
    work(host, move |s| s.preview(&id, &spec)).await
}
#[tauri::command]
async fn open_editor(
    host: Host<'_>,
    id: String,
    confirmation: String,
    secret: Option<String>,
) -> Result<Target, String> {
    work(host, move |s| {
        s.open_editor(&id, &confirmation, secret.as_deref().unwrap_or(""))
    })
    .await
}
#[tauri::command]
async fn evaluate(
    host: Host<'_>,
    id: String,
    query: String,
) -> Result<studio_desktop::ResultView, String> {
    work(host, move |s| s.evaluate(&id, &query)).await
}
#[tauri::command]
fn save_script(db: Settings, name: String, query: String) -> Result<(), String> {
    db.save_script(&name, &query)
}
#[tauri::command]
fn scripts(db: Settings) -> Result<Vec<(String, String)>, String> {
    db.scripts()
}
#[tauri::command]
fn history(db: Settings) -> Result<Vec<String>, String> {
    db.history()
}
#[tauri::command]
fn clear_history(db: Settings) -> Result<(), String> {
    db.clear_history()
}
#[tauri::command]
fn record(db: Settings, query: String) -> Result<(), String> {
    db.record(&query, true)
}
#[tauri::command]
async fn export(host: Host<'_>, job: studio_desktop::Export) -> Result<(), String> {
    work(host, move |_| {
        let name = if job.format == studio_desktop::Format::Csv {
            "result.csv"
        } else {
            "result.json"
        };
        let path = rfd::FileDialog::new()
            .set_file_name(name)
            .save_file()
            .ok_or("Export cancelled")?;
        studio_desktop::export_page(&path, &job)
    })
    .await
}
fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let db = Store::open(&dir.join("studio.sqlite"), Arc::new(SystemVault))
                .map_err(std::io::Error::other)?;
            app.manage(Arc::new(db));
            Ok(())
        })
        .manage(Arc::new(Studio::new(Duration::from_secs(8))))
        .invoke_handler(tauri::generate_handler![
            export,
            save_script,
            scripts,
            history,
            clear_history,
            record,
            open_editor,
            evaluate,
            preview,
            inspect,
            catalog,
            describe,
            connect,
            test_connection,
            profiles,
            save_profile,
            delete_profile,
            disconnect
        ])
        .run(tauri::generate_context!())
        .expect("Unable to launch KrustDB Studio");
}
