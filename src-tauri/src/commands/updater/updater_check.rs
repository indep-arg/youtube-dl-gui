use crate::commands::UpdateStore;
use crate::paths::PathsManager;
use tauri::{AppHandle, State};
use tauri_plugin_updater::{Result as UpdaterResult, UpdaterExt};
use tokio::sync::Mutex;

#[derive(serde::Serialize)]
pub struct UpdateCheck {
  pub available: bool,
  pub current_version: String,
  pub available_version: Option<String>,
}

#[tauri::command]
pub async fn updater_check(
  app: AppHandle,
  store: State<'_, Mutex<UpdateStore>>,
  paths: State<'_, PathsManager>,
) -> UpdaterResult<UpdateCheck> {
  let current_version = app.package_info().version.to_string();
  let no_update = |current_version| UpdateCheck {
    available: false,
    current_version,
    available_version: None,
  };
  // Portable app does not auto-update, nor does the microsoft/snap store version.
  if paths.is_microsoft_store_app() || paths.is_portable_app() || paths.is_snap_app() {
    return Ok(no_update(current_version));
  }
  let Some(update) = app.updater()?.check().await? else {
    return Ok(no_update(current_version));
  };
  tracing::info!("[updater] Update available: {}", update.version);
  let available_version = update.version.clone();
  let mut s = store.lock().await;
  s.bytes = None;
  s.update = Some(update);
  Ok(UpdateCheck {
    available: true,
    current_version,
    available_version: Some(available_version),
  })
}
