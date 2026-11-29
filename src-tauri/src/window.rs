use crate::state::config_models::CloseBehavior;
use crate::state::json_merge;
use crate::{SharedConfig, SharedPreferences};
use serde::Serialize;
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use tauri::async_runtime::JoinHandle;
use tauri::{
  AppHandle, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewWindow, WindowEvent, Wry,
};
use tokio::sync::Mutex;

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowPreferencesPatch {
  #[serde(skip_serializing_if = "Option::is_none")]
  pub width: Option<u32>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub height: Option<u32>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub x: Option<i32>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub y: Option<i32>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub prev_x: Option<i32>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub prev_y: Option<i32>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub maximized: Option<bool>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreferencesPatch {
  pub window: WindowPreferencesPatch,
}

struct DebouncedPatch {
  pending: Value,
  task: Option<JoinHandle<()>>,
}

#[derive(Clone)]
struct PatchDebouncer {
  inner: Arc<Mutex<DebouncedPatch>>,
  delay: Duration,
  app: AppHandle<Wry>,
}

impl PatchDebouncer {
  fn new(app: AppHandle<Wry>, delay: Duration) -> Self {
    Self {
      inner: Arc::new(Mutex::new(DebouncedPatch {
        pending: Value::Object(Default::default()),
        task: None,
      })),
      delay,
      app,
    }
  }

  async fn push(&self, patch: Value) {
    let mut g = self.inner.lock().await;

    json_merge(&mut g.pending, &patch);

    if let Some(t) = g.task.take() {
      t.abort();
    }

    let inner = self.inner.clone();
    let app = self.app.clone();
    let delay = self.delay;

    g.task = Some(tauri::async_runtime::spawn(async move {
      tokio::time::sleep(delay).await;

      let to_flush = {
        let mut g = inner.lock().await;
        g.task = None;
        std::mem::replace(&mut g.pending, Value::Object(Default::default()))
      };
      save_patch(&app, &to_flush, "debounced");
    }));
  }

  async fn flush_now(&self) {
    let to_flush = {
      let mut g = self.inner.lock().await;
      if let Some(t) = g.task.take() {
        t.abort();
      }
      std::mem::replace(&mut g.pending, Value::Object(Default::default()))
    };
    save_patch(&self.app, &to_flush, "immediate");
  }
}

fn save_patch(app: &AppHandle<Wry>, patch: &Value, flush: &str) {
  if patch.as_object().is_some_and(|o| o.is_empty()) {
    return;
  }
  let Some(prefs) = app.try_state::<SharedPreferences>() else {
    tracing::warn!("PreferencesHandle not available during {flush} flush");
    return;
  };
  if let Err(e) = prefs.apply_patch(patch, app) {
    tracing::warn!("Failed to persist window patch ({flush} flush): {e}");
  }
}

pub fn restore_main_window(app: &AppHandle<Wry>) {
  let Some(prefs_handle) = app.try_state::<SharedPreferences>() else {
    tracing::warn!("PreferencesHandle not available, skipping window restore");
    return;
  };

  let Some(window) = app.get_webview_window("main") else {
    tracing::warn!("Main window not found, skipping window restore");
    return;
  };

  let prefs = prefs_handle.load();
  let s = &prefs.window;

  let (rx, ry) = if s.maximized {
    (s.prev_x, s.prev_y)
  } else {
    (s.x, s.y)
  };

  let has_size = s.width > 0 && s.height > 0;

  let ok_to_apply_position = if has_size {
    window_rect_is_on_some_monitor(&window, rx, ry, s.width, s.height).unwrap_or_else(|e| {
      tracing::warn!("Monitor check failed, skipping window position restore: {e}");
      false
    })
  } else {
    true
  };

  if has_size && let Err(e) = window.set_size(PhysicalSize::new(s.width, s.height)) {
    tracing::warn!("Failed to restore window size: {e}");
  }

  if ok_to_apply_position && let Err(e) = window.set_position(PhysicalPosition::new(rx, ry)) {
    tracing::warn!("Failed to restore window position: {e}");
  }

  if s.maximized
    && let Err(e) = window.maximize()
  {
    tracing::warn!("Failed to restore maximized state: {e}");
  }
}

pub fn track_main_window(app: &AppHandle<Wry>) {
  let Some(window) = app.get_webview_window("main") else {
    tracing::warn!("Main window not found, skipping window tracking");
    return;
  };

  let window_for_events = window.clone();
  let debouncer = PatchDebouncer::new(app.clone(), Duration::from_millis(300));

  window.on_window_event(move |event| {
    let debouncer = debouncer.clone();

    match event {
      WindowEvent::Moved(pos) => {
        if window_for_events.is_maximized().unwrap_or(false) {
          return;
        }

        push_patch(
          debouncer,
          WindowPreferencesPatch {
            x: Some(pos.x),
            y: Some(pos.y),
            prev_x: Some(pos.x),
            prev_y: Some(pos.y),
            ..WindowPreferencesPatch::default()
          },
        );
      }
      WindowEvent::Resized(_) => {
        if window_for_events.is_maximized().unwrap_or(false) {
          return;
        }

        if let Ok(size) = window_for_events.inner_size() {
          push_patch(
            debouncer,
            WindowPreferencesPatch {
              width: Some(size.width),
              height: Some(size.height),
              ..WindowPreferencesPatch::default()
            },
          );
        }
      }
      WindowEvent::CloseRequested { .. } => {
        // Waits for the save: when the app exits, a task started here might never run.
        tauri::async_runtime::block_on(debouncer.flush_now());
      }
      #[cfg(target_os = "linux")]
      // Workaround for Wayland environments on Linux:
      // On KWayland, after hiding and showing the window,
      // the title-bar buttons (close, minimize, maximize) may stop working.
      // Toggling the resizable property appears to resolve this issue.
      // Info: https://github.com/tauri-apps/tao/issues/1046
      WindowEvent::Focused(focused) => {
        if !focused {
          return;
        }

        let _ = window_for_events.set_resizable(false);
        let _ = window_for_events.set_resizable(true);
      }
      _ => {}
    }
  });
}

fn push_patch(debouncer: PatchDebouncer, window: WindowPreferencesPatch) {
  if let Ok(v) = serde_json::to_value(PreferencesPatch { window }) {
    tauri::async_runtime::spawn(async move {
      debouncer.push(v).await;
    });
  }
}

pub fn setup_close_behaviour(app: &AppHandle<Wry>) {
  let Some(window) = app.get_webview_window("main") else {
    tracing::warn!("Main window not found; cannot wire close behavior");
    return;
  };

  let app_handle = app.clone();
  let window_for_events = window.clone();

  window.on_window_event(move |event| {
    let WindowEvent::CloseRequested { api, .. } = event else {
      return;
    };

    let Some(cfg_handle) = app_handle.try_state::<SharedConfig>() else {
      tracing::warn!("Config handle missing; allowing close");
      return;
    };
    let cfg = cfg_handle.load();

    if cfg.system.tray_enabled && matches!(cfg.system.close_behavior, CloseBehavior::Hide) {
      api.prevent_close();
      if let Err(e) = window_for_events.hide() {
        tracing::warn!("Failed to hide window on close: {e}");
      }
    }
  });
}

fn rect_intersects_monitor(x: i32, y: i32, w: u32, h: u32, m: &Monitor) -> bool {
  let mp = *m.position();
  let ms = *m.size();

  let m_left = mp.x;
  let m_top = mp.y;
  let m_right = mp.x + ms.width as i32;
  let m_bottom = mp.y + ms.height as i32;

  let left = x;
  let top = y;
  let right = x + w as i32;
  let bottom = y + h as i32;

  left < m_right && right > m_left && top < m_bottom && bottom > m_top
}

fn window_rect_is_on_some_monitor(
  window: &WebviewWindow,
  x: i32,
  y: i32,
  w: u32,
  h: u32,
) -> tauri::Result<bool> {
  let monitors = window.available_monitors()?;
  if monitors.is_empty() {
    return Ok(true);
  }

  Ok(
    monitors
      .iter()
      .any(|m| rect_intersects_monitor(x, y, w, h, m)),
  )
}
