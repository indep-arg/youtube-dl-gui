pub mod legacy_vault;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

pub const SERVICE: &str = "io.github.indep-arg.youtube-dl-gui";

/// Keys the authentication view stores. Each one is its own keyring entry.
pub const KEYS: [&str; 5] = [
  "auth.username",
  "auth.password",
  "video.password",
  "auth.bearer",
  "auth.headers",
];

const PROBE_ACCOUNT: &str = "probe";

#[derive(Debug, Default, Clone)]
pub struct AuthSecrets {
  pub username: Option<String>,
  pub password: Option<String>,
  pub video_password: Option<String>,
  pub bearer_token: Option<String>,
  pub headers: Vec<String>,
}

pub trait SecretBackend: Send + Sync {
  fn get(&self, account: &str) -> Result<Option<Vec<u8>>, String>;
  /// Reads an entry written as a password, which Windows stores as UTF-16.
  fn get_password(&self, account: &str) -> Result<Option<String>, String>;
  fn set(&self, account: &str, value: &[u8]) -> Result<(), String>;
  fn delete(&self, account: &str) -> Result<(), String>;
}

pub struct KeyringBackend {
  service: String,
}

impl KeyringBackend {
  pub fn new(service: &str) -> Self {
    Self {
      service: service.to_string(),
    }
  }

  fn entry(&self, account: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(&self.service, account).map_err(|e| e.to_string())
  }
}

impl SecretBackend for KeyringBackend {
  fn get(&self, account: &str) -> Result<Option<Vec<u8>>, String> {
    match self.entry(account)?.get_secret() {
      Ok(value) => Ok(Some(value)),
      Err(keyring::Error::NoEntry) => Ok(None),
      Err(e) => Err(e.to_string()),
    }
  }

  fn get_password(&self, account: &str) -> Result<Option<String>, String> {
    match self.entry(account)?.get_password() {
      Ok(value) => Ok(Some(value)),
      Err(keyring::Error::NoEntry) => Ok(None),
      Err(e) => Err(e.to_string()),
    }
  }

  fn set(&self, account: &str, value: &[u8]) -> Result<(), String> {
    self
      .entry(account)?
      .set_secret(value)
      .map_err(|e| e.to_string())
  }

  fn delete(&self, account: &str) -> Result<(), String> {
    match self.entry(account)?.delete_credential() {
      Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
      Err(e) => Err(e.to_string()),
    }
  }
}

/// Credentials kept in the system keyring.
///
/// `index_path` lists the stored keys and exists once the user enables the store,
/// so the keyring is only touched for users who turned it on.
pub struct SecretStore {
  index_path: PathBuf,
  backend: Box<dyn SecretBackend>,
  values: Mutex<Option<BTreeMap<String, Vec<u8>>>>,
  init_error: Mutex<Option<String>>,
}

impl SecretStore {
  pub fn new(index_path: PathBuf, backend: Box<dyn SecretBackend>) -> Self {
    Self {
      index_path,
      backend,
      values: Mutex::new(None),
      init_error: Mutex::new(None),
    }
  }

  pub fn is_unlocked(&self) -> bool {
    self.values.lock().unwrap().is_some()
  }

  pub fn init_error(&self) -> Option<String> {
    self.init_error.lock().unwrap().clone()
  }

  pub fn set_init_error(&self, error: String) {
    *self.init_error.lock().unwrap() = Some(error);
  }

  fn read_index(&self) -> Result<Option<Vec<String>>, String> {
    match std::fs::read(&self.index_path) {
      Ok(bytes) => serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|e| format!("failed to read {}: {e}", self.index_path.display())),
      Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
      Err(e) => Err(format!("failed to read {}: {e}", self.index_path.display())),
    }
  }

  fn write_index(&self, values: &BTreeMap<String, Vec<u8>>) -> Result<(), String> {
    let keys: Vec<&String> = values.keys().collect();
    let json = serde_json::to_vec(&keys).map_err(|e| e.to_string())?;
    std::fs::write(&self.index_path, json)
      .map_err(|e| format!("failed to write {}: {e}", self.index_path.display()))
  }

  fn load_values(&self, keys: &[String]) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut values = BTreeMap::new();
    for key in keys {
      if let Some(value) = self.backend.get(key)? {
        values.insert(key.clone(), value);
      }
    }
    Ok(values)
  }

  /// Reads the stored values if the user enabled the store.
  pub fn load(&self) {
    let result = self.read_index().and_then(|index| match index {
      Some(keys) => self.load_values(&keys).map(Some),
      None => Ok(None),
    });
    match result {
      Ok(values) => *self.values.lock().unwrap() = values,
      Err(e) => self.set_init_error(format!("Secure keyring unavailable: {e}")),
    }
  }

  /// Turns the store on after checking that the keyring accepts writes.
  pub fn enable(&self) -> Result<(), String> {
    self.backend.set(PROBE_ACCOUNT, b"ok")?;
    self.backend.delete(PROBE_ACCOUNT)?;
    let keys = self.read_index()?.unwrap_or_default();
    let values = self.load_values(&keys)?;
    self.write_index(&values)?;
    *self.values.lock().unwrap() = Some(values);
    *self.init_error.lock().unwrap() = None;
    Ok(())
  }

  pub fn keys(&self) -> Result<Vec<String>, String> {
    let guard = self.values.lock().unwrap();
    let values = guard.as_ref().ok_or_else(|| "vault locked".to_string())?;
    Ok(values.keys().cloned().collect())
  }

  pub fn get(&self, keys: &[String]) -> Result<BTreeMap<String, Option<Vec<u8>>>, String> {
    let guard = self.values.lock().unwrap();
    let values = guard.as_ref().ok_or_else(|| "vault locked".to_string())?;
    Ok(
      keys
        .iter()
        .map(|key| (key.clone(), values.get(key).cloned()))
        .collect(),
    )
  }

  /// Stores or removes each entry. `None` removes the key.
  pub fn set(&self, entries: BTreeMap<String, Option<Vec<u8>>>) -> Result<(), String> {
    if let Some(key) = entries.keys().find(|key| !KEYS.contains(&key.as_str())) {
      return Err(format!("unknown key: {key}"));
    }
    let mut guard = self.values.lock().unwrap();
    let values = guard.as_mut().ok_or_else(|| "vault locked".to_string())?;

    // Stops at the first failure, but still records the keys stored before it.
    let applied = entries.into_iter().try_for_each(|(key, value)| {
      match value {
        Some(value) => {
          self.backend.set(&key, &value)?;
          values.insert(key, value);
        }
        None => {
          self.backend.delete(&key)?;
          values.remove(&key);
        }
      }
      Ok(())
    });
    self.write_index(values)?;
    applied
  }

  /// Replaces all values, as the migration from the old vault does.
  fn import(&self, imported: BTreeMap<String, Vec<u8>>) -> Result<(), String> {
    for (key, value) in &imported {
      self.backend.set(key, value)?;
    }
    self.write_index(&imported)
  }

  pub fn load_auth_secrets(&self) -> Result<AuthSecrets, String> {
    let guard = self.values.lock().unwrap();
    let values = guard.as_ref().ok_or_else(|| "vault locked".to_string())?;

    // Empty or blank values count as missing.
    let get = |key: &str| -> Result<Option<String>, String> {
      let Some(bytes) = values.get(key) else {
        return Ok(None);
      };
      let s = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
      let t = s.trim();
      Ok((!t.is_empty()).then(|| t.to_string()))
    };

    let headers = get("auth.headers")?
      .map(|blob| {
        blob
          .lines()
          .map(str::trim)
          .filter(|line| line.contains(':'))
          .map(str::to_string)
          .collect()
      })
      .unwrap_or_default();

    Ok(AuthSecrets {
      username: get("auth.username")?,
      password: get("auth.password")?,
      video_password: get("video.password")?,
      bearer_token: get("auth.bearer")?,
      headers,
    })
  }
}

#[cfg(test)]
pub mod tests {
  use super::*;

  #[derive(Default)]
  pub struct MemoryBackend {
    pub entries: Mutex<BTreeMap<String, Vec<u8>>>,
    pub fail_writes: Mutex<bool>,
  }

  impl SecretBackend for std::sync::Arc<MemoryBackend> {
    fn get(&self, account: &str) -> Result<Option<Vec<u8>>, String> {
      Ok(self.entries.lock().unwrap().get(account).cloned())
    }

    fn get_password(&self, account: &str) -> Result<Option<String>, String> {
      self
        .get(account)?
        .map(|bytes| String::from_utf8(bytes).map_err(|e| e.to_string()))
        .transpose()
    }

    fn set(&self, account: &str, value: &[u8]) -> Result<(), String> {
      if *self.fail_writes.lock().unwrap() {
        return Err("keyring is locked".into());
      }
      self
        .entries
        .lock()
        .unwrap()
        .insert(account.to_string(), value.to_vec());
      Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), String> {
      self.entries.lock().unwrap().remove(account);
      Ok(())
    }
  }

  pub fn temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ovd-secrets-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
  }

  pub fn store(dir: &std::path::Path) -> (SecretStore, std::sync::Arc<MemoryBackend>) {
    let backend = std::sync::Arc::new(MemoryBackend::default());
    let store = SecretStore::new(dir.join("secrets.json"), Box::new(backend.clone()));
    (store, backend)
  }

  fn entries(pairs: &[(&str, Option<&str>)]) -> BTreeMap<String, Option<Vec<u8>>> {
    pairs
      .iter()
      .map(|(k, v)| (k.to_string(), v.map(|v| v.as_bytes().to_vec())))
      .collect()
  }

  #[test]
  fn the_store_stays_locked_until_enabled() {
    let dir = temp_dir();
    let (store, backend) = store(&dir);
    store.load();
    assert!(!store.is_unlocked());
    assert!(store.init_error().is_none());
    assert!(store.keys().is_err());
    assert!(backend.entries.lock().unwrap().is_empty());
  }

  #[test]
  fn saved_values_reach_the_auth_secrets_and_survive_a_restart() {
    let dir = temp_dir();
    let (store, backend) = store(&dir);
    store.enable().unwrap();
    store
      .set(entries(&[
        ("auth.username", Some("me")),
        ("auth.password", Some(" secret ")),
        ("auth.headers", Some("X-A: 1\nnot a header\nX-B: 2")),
      ]))
      .unwrap();

    let secrets = store.load_auth_secrets().unwrap();
    assert_eq!(secrets.username.as_deref(), Some("me"));
    assert_eq!(secrets.password.as_deref(), Some("secret"));
    assert_eq!(secrets.headers, vec!["X-A: 1", "X-B: 2"]);
    assert!(!backend.entries.lock().unwrap().contains_key(PROBE_ACCOUNT));

    let restarted = SecretStore::new(dir.join("secrets.json"), Box::new(backend.clone()));
    restarted.load();
    assert_eq!(
      restarted.keys().unwrap(),
      vec!["auth.headers", "auth.password", "auth.username"]
    );
    let read = restarted
      .get(&["auth.username".to_string(), "auth.bearer".to_string()])
      .unwrap();
    assert_eq!(read["auth.username"].as_deref(), Some(&b"me"[..]));
    assert_eq!(read["auth.bearer"], None);
  }

  #[test]
  fn a_none_value_removes_the_key() {
    let dir = temp_dir();
    let (store, backend) = store(&dir);
    store.enable().unwrap();
    store.set(entries(&[("auth.bearer", Some("t"))])).unwrap();
    store.set(entries(&[("auth.bearer", None)])).unwrap();
    assert!(store.keys().unwrap().is_empty());
    assert!(backend.entries.lock().unwrap().is_empty());
  }

  #[test]
  fn unknown_keys_are_rejected() {
    let dir = temp_dir();
    let (store, backend) = store(&dir);
    store.enable().unwrap();
    assert!(store.set(entries(&[("master_key", Some("x"))])).is_err());
    assert!(backend.entries.lock().unwrap().is_empty());
  }

  #[test]
  fn enabling_fails_when_the_keyring_rejects_writes() {
    let dir = temp_dir();
    let (store, backend) = store(&dir);
    *backend.fail_writes.lock().unwrap() = true;
    assert!(store.enable().is_err());
    assert!(!store.is_unlocked());
    assert!(!dir.join("secrets.json").exists());
  }

  #[test]
  #[ignore = "uses the system keyring"]
  fn values_round_trip_through_the_real_keyring() {
    let service = format!("ovd-test-{}", uuid::Uuid::new_v4());
    let dir = temp_dir();
    let open = || {
      SecretStore::new(
        dir.join("secrets.json"),
        Box::new(KeyringBackend::new(&service)),
      )
    };
    let store = open();
    store.enable().unwrap();
    store
      .set(entries(&[
        ("auth.username", Some("me")),
        ("auth.headers", Some("X-Name: Zoë")),
      ]))
      .unwrap();

    let restarted = open();
    restarted.load();
    assert_eq!(restarted.init_error(), None);
    let secrets = restarted.load_auth_secrets().unwrap();
    assert_eq!(secrets.username.as_deref(), Some("me"));
    assert_eq!(secrets.headers, vec!["X-Name: Zoë"]);

    restarted
      .set(entries(&[("auth.username", None), ("auth.headers", None)]))
      .unwrap();
    let backend = KeyringBackend::new(&service);
    assert_eq!(backend.get("auth.username").unwrap(), None);
    assert_eq!(backend.get("auth.headers").unwrap(), None);
  }
}
