#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{sync::Arc, time::Duration};
use studio_desktop::{Profile, Studio, Target};
use tauri::State;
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
#[tauri::command]
async fn connect(host: Host<'_>, profile: Profile) -> Result<Target, String> {
    work(host, move |s| s.connect(profile)).await
}
#[tauri::command]
async fn test_connection(host: Host<'_>, profile: Profile) -> Result<u8, String> {
    work(host, move |s| s.test_connection(profile)).await
}
#[tauri::command]
fn disconnect(host: Host, id: String) {
    host.disconnect(&id)
}
fn main() {
    tauri::Builder::default()
        .manage(Arc::new(Studio::new(Duration::from_secs(8))))
        .invoke_handler(tauri::generate_handler![
            connect,
            test_connection,
            disconnect
        ])
        .run(tauri::generate_context!())
        .expect("Unable to launch KrustDB Studio");
}
