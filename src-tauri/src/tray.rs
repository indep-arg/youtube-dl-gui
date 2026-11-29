use crate::SharedConfig;
use crate::i18n::I18nManager;
use crate::models::payloads::ShortcutPayload;
use std::sync::Mutex;
use tauri::menu::{MenuBuilder, MenuItem};
use tauri::tray::{TrayIconBuilder, TrayIconId};
use tauri::{AppHandle, Emitter, Manager};

pub struct TrayState {
  pub tray: Mutex<Option<TrayIconId>>,
}

pub fn create_tray(app: &AppHandle) {
  let tray_state = app.state::<TrayState>();
  let mut guard = tray_state.tray.lock().unwrap();

  if guard.is_some() {
    return;
  }

  let cfg_handle = app.state::<SharedConfig>();
  let cfg = cfg_handle.load();
  if !cfg.system.tray_enabled {
    return;
  }

  let i18n_handle = app.state::<I18nManager>();
  let menu_item = |id: &str, label_key: &str, accelerator_key: Option<&str>| {
    MenuItem::with_id(
      app,
      id,
      i18n_handle.t(label_key),
      true,
      accelerator_key.map(|key| i18n_handle.t(key)),
    )
    .inspect_err(|e| tracing::warn!("Failed to create {id} menu item: {e}"))
    .ok()
  };

  let Some(quit_i) = menu_item("quit", "tray.quit", None) else {
    return;
  };
  let Some(hide_toggle_i) = menu_item("hide_toggle", "tray.showOrHide", None) else {
    return;
  };
  let Some(add_to_queue_i) = menu_item(
    "add_to_queue",
    "tray.addToQueue",
    Some("tray.shortcuts.altShiftV"),
  ) else {
    return;
  };
  let Some(download_i) = menu_item(
    "download",
    "tray.downloadQueue",
    Some("tray.shortcuts.altShiftEnter"),
  ) else {
    return;
  };
  let Some(add_and_download_i) = menu_item(
    "add_and_download",
    "tray.addAndDownload",
    Some("tray.shortcuts.altShiftD"),
  ) else {
    return;
  };

  let menu = match MenuBuilder::new(app)
    .item(&add_to_queue_i)
    .item(&add_and_download_i)
    .item(&download_i)
    .separator()
    .item(&hide_toggle_i)
    .item(&quit_i)
    .build()
  {
    Ok(m) => m,
    Err(e) => {
      tracing::warn!("Failed to build tray menu: {e}");
      return;
    }
  };

  let tray = match TrayIconBuilder::new()
    .menu(&menu)
    .icon(app.default_window_icon().unwrap().clone())
    .show_menu_on_left_click(false)
    .on_menu_event(|app, event| match event.id.as_ref() {
      "quit" => app.exit(0),

      "hide_toggle" => {
        if let Some(window) = app.get_webview_window("main") {
          let _ = if window.is_visible().unwrap_or(false) {
            window.hide()
          } else {
            window.show()
          };
        }
      }

      id => {
        let action = match id {
          "add_to_queue" => "media_add",
          "download" => "download_all",
          "add_and_download" => "media_add_and_download",
          _ => return,
        };
        let _ = app.emit("shortcut_action", ShortcutPayload { action });
      }
    })
    .build(app)
  {
    Ok(t) => t,
    Err(e) => {
      tracing::warn!("Failed to create tray icon: {e}");
      return;
    }
  };

  #[cfg(target_os = "windows")]
  {
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};

    tray.on_tray_icon_event(|tray, event| {
      if let TrayIconEvent::Click {
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        ..
      } = event
      {
        let app = tray.app_handle();
        if let Some(window) = app.get_webview_window("main") {
          let _ = window.unminimize();
          let _ = window.show();
          let _ = window.set_focus();
        }
      }
    });
  }

  *guard = Some(tray.id().clone());
}

pub fn destroy_tray(app: &AppHandle) {
  let tray_state = app.state::<TrayState>();
  let mut guard = tray_state.tray.lock().unwrap();

  if let Some(tray_id) = guard.take() {
    let _ = app.remove_tray_by_id::<TrayIconId>(&tray_id);
  }
}
