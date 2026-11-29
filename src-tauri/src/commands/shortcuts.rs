use crate::SharedConfig;
use crate::models::payloads::ShortcutPayload;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

/// Global shortcuts: the key pressed with Alt+Shift, the action sent to the frontend and a name for logs.
const SHORTCUTS: [(Code, &str, &str); 3] = [
  (Code::KeyV, "media_add", "add-to-queue"),
  (Code::KeyD, "media_add_and_download", "add-and-download"),
  (Code::Enter, "download_all", "download-all"),
];

pub fn register_shortcuts(app_handle: &AppHandle) {
  let cfg_handle = app_handle.state::<SharedConfig>();
  let cfg = cfg_handle.load();
  if !cfg.input.global_shortcuts {
    return;
  }

  let gs = app_handle.global_shortcut();

  for (code, action, name) in SHORTCUTS {
    let shortcut = Shortcut::new(Some(Modifiers::ALT | Modifiers::SHIFT), code);
    if !gs.is_registered(shortcut)
      && let Err(e) = gs.on_shortcut(shortcut, move |app, _s, e| {
        if e.state() == ShortcutState::Pressed {
          let _ = app.emit("shortcut_action", ShortcutPayload { action });
        }
      })
    {
      tracing::warn!(error = %e, "Failed to register global shortcut: {name}");
    }
  }
}

pub fn unregister_shortcuts(app_handle: &AppHandle) {
  if let Err(e) = app_handle.global_shortcut().unregister_all() {
    tracing::warn!(error = %e, "Failed to unregister global shortcuts");
  }
}
