use crate::SharedConfig;
use include_dir::{Dir, include_dir};
use serde_json::Value;
use std::{collections::HashMap, sync::RwLock};
use tauri::{AppHandle, Manager};

pub const FALLBACK_LOCALE: &str = "en";

static LOCALES_DIR: Dir = include_dir!("./locales");

#[derive(Debug)]
pub struct I18nManager {
  locales: HashMap<String, Value>,
  current_locale: RwLock<String>,
}

impl I18nManager {
  pub fn new(app: &AppHandle) -> Self {
    let locales = load_locales_from_embedded();

    let cfg_handle = app.state::<SharedConfig>();
    let cfg = cfg_handle.load();
    let initial = resolve_locale_from_sources(&locales, Some(cfg.appearance.language.as_str()));

    Self {
      locales,
      current_locale: RwLock::new(initial),
    }
  }

  pub fn set_locale(&self, locale: &str) -> bool {
    let Some(resolved) = match_locale(&self.locales, &normalize_locale_code(locale)) else {
      return false;
    };

    let mut guard = self
      .current_locale
      .write()
      .expect("i18n current_locale lock poisoned");

    if *guard == resolved {
      return false;
    }

    *guard = resolved;
    true
  }

  pub fn unset_locale(&self) -> bool {
    let locale = resolve_locale_from_sources(&self.locales, None);
    self.set_locale(&locale)
  }

  pub fn t(&self, key: &str) -> String {
    let locale = self
      .current_locale
      .read()
      .expect("i18n locale lock poisoned");

    self.t_in(&locale, key).unwrap_or_else(|| key.to_string())
  }

  pub fn t_in(&self, locale: &str, key: &str) -> Option<String> {
    lookup_str(self.locale_root(locale), key)
      .or_else(|| {
        if locale == FALLBACK_LOCALE {
          None
        } else {
          lookup_str(self.locale_root(FALLBACK_LOCALE), key)
        }
      })
      .map(str::to_string)
  }

  pub fn t_with(&self, key: &str, params: Option<&HashMap<String, String>>) -> String {
    let raw = self.t(key);
    let count = params
      .and_then(|p| p.get("n"))
      .and_then(|v| v.trim().parse::<i64>().ok());

    let mut s = match count {
      Some(count) if raw.contains('|') => select_plural_variant(&raw, count),
      _ => raw,
    };

    if let Some(params) = params {
      for (k, v) in params {
        let needle = format!("{{{k}}}");
        s = s.replace(&needle, v);
      }
    }

    s
  }

  fn locale_root(&self, locale: &str) -> &Value {
    self.locales.get(locale).unwrap_or_else(|| {
      self
        .locales
        .get(FALLBACK_LOCALE)
        .expect("fallback must exist")
    })
  }
}

fn load_locales_from_embedded() -> HashMap<String, Value> {
  let mut out = HashMap::<String, Value>::new();

  for file in LOCALES_DIR.files() {
    let path = file.path();
    if path.extension().and_then(|s| s.to_str()) != Some("json") {
      continue;
    }

    let locale_code = match path.file_stem().and_then(|s| s.to_str()) {
      Some(stem) if !stem.is_empty() => stem.to_string(),
      _ => continue,
    };

    let json: Value = serde_json::from_slice(file.contents()).unwrap_or_else(|err| {
      panic!(
        "Failed to parse locale JSON for '{locale_code}' ({}): {err}",
        path.display()
      )
    });

    out.insert(locale_code, json);
  }

  if !out.contains_key(FALLBACK_LOCALE) {
    panic!("Missing fallback locale '{FALLBACK_LOCALE}' in embedded locales folder.");
  }

  out
}

fn lookup_str<'a>(root: &'a Value, key: &str) -> Option<&'a str> {
  let mut cur = root;
  for part in key.split('.') {
    cur = cur.get(part)?;
  }
  cur.as_str()
}

pub fn normalize_locale_code(input: &str) -> String {
  let s = input.trim().replace('_', "-");
  if s.is_empty() {
    return FALLBACK_LOCALE.to_string();
  }

  let mut parts: Vec<String> = s.split('-').map(|p| p.to_string()).collect();
  parts[0] = parts[0].to_lowercase();

  if parts.len() >= 2 && parts[1].len() == 2 {
    parts[1] = parts[1].to_uppercase();
  }

  parts.join("-")
}

fn resolve_locale_from_sources(
  locales: &HashMap<String, Value>,
  config_locale: Option<&str>,
) -> String {
  config_locale
    .map(str::trim)
    .filter(|raw| !raw.is_empty())
    .and_then(|raw| match_locale(locales, &normalize_locale_code(raw)))
    .or_else(|| {
      sys_locale::get_locale().and_then(|sys| match_locale(locales, &normalize_locale_code(&sys)))
    })
    .unwrap_or_else(|| FALLBACK_LOCALE.to_string())
}

/// The locale itself if it is available, otherwise its language without the region.
fn match_locale(locales: &HashMap<String, Value>, norm: &str) -> Option<String> {
  if locales.contains_key(norm) {
    return Some(norm.to_string());
  }
  norm
    .split('-')
    .next()
    .filter(|primary| locales.contains_key(*primary))
    .map(str::to_string)
}

fn select_plural_variant(raw: &str, count: i64) -> String {
  if !raw.contains('|') {
    return raw.to_string();
  }

  let parts: Vec<&str> = raw
    .split('|')
    .map(|p| p.trim())
    .filter(|p| !p.is_empty())
    .collect();

  match parts.len() {
    0 => raw.to_string(),
    1 => parts[0].to_string(),

    2 => {
      if count == 1 {
        parts[0].to_string()
      } else {
        parts[1].to_string()
      }
    }

    _ => match count {
      0 => parts[0].to_string(),
      1 => parts[1].to_string(),
      _ => parts[parts.len() - 1].to_string(),
    },
  }
}
