//! Moves credentials from the Stronghold vault (`vault.hold`) of earlier versions
//! into the keyring. Remove this file and tauri-plugin-stronghold once enough
//! users have run a version that includes it.

use super::{KEYS, SecretStore};
use base64::Engine;
use base64::engine::general_purpose;
use std::collections::BTreeMap;
use std::path::Path;
use tauri_plugin_stronghold::stronghold::Stronghold;

const CLIENT: &[u8] = b"ovd";
const MASTER_KEY_ACCOUNT: &str = "master_key";

fn read_vault(path: &Path, key: Vec<u8>) -> Result<BTreeMap<String, Vec<u8>>, String> {
  let sh = Stronghold::new(path, key).map_err(|e| e.to_string())?;
  let client = sh.load_client(CLIENT).map_err(|e| e.to_string())?;
  let store = client.store();
  let mut values = BTreeMap::new();
  for key in KEYS {
    if let Some(value) = store.get(key.as_bytes()).map_err(|e| e.to_string())? {
      values.insert(key.to_string(), value);
    }
  }
  Ok(values)
}

/// Copies the old vault into `store`, then deletes the vault and its key.
///
/// The vault is kept when anything fails, so the next start tries again.
pub fn migrate(store: &SecretStore, vault_path: &Path) -> Result<(), String> {
  if !vault_path.exists() {
    return Ok(());
  }
  let encoded = store
    .backend
    .get(MASTER_KEY_ACCOUNT)
    .map_err(|e| format!("Secure keyring unavailable: {e}"))?;
  let Some(encoded) = encoded else {
    tracing::warn!("The old vault cannot be migrated: its key is not in the keyring");
    return Ok(());
  };
  let values = match general_purpose::STANDARD
    .decode(&encoded)
    .map_err(|e| e.to_string())
    .and_then(|key| read_vault(vault_path, key))
  {
    Ok(values) => values,
    Err(e) => {
      tracing::warn!("The old vault cannot be migrated: {e}");
      return Ok(());
    }
  };

  store
    .import(values)
    .map_err(|e| format!("Moving the old vault to the keyring failed: {e}"))?;
  std::fs::remove_file(vault_path)
    .map_err(|e| format!("failed to remove {}: {e}", vault_path.display()))?;
  if let Err(e) = store.backend.delete(MASTER_KEY_ACCOUNT) {
    tracing::warn!("The key of the old vault was not removed from the keyring: {e}");
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::secrets::tests::{MemoryBackend, store, temp_dir};

  const KEY: [u8; 32] = [7; 32];

  fn write_vault(path: &Path, values: &[(&str, &str)]) {
    let sh = Stronghold::new(path, KEY.to_vec()).unwrap();
    let client = sh.create_client(CLIENT).unwrap();
    for (key, value) in values {
      client
        .store()
        .insert(key.as_bytes().to_vec(), value.as_bytes().to_vec(), None)
        .unwrap();
    }
    sh.write_client(CLIENT).unwrap();
    sh.save().unwrap();
  }

  fn has_master_key(backend: &MemoryBackend) -> bool {
    backend
      .entries
      .lock()
      .unwrap()
      .contains_key(MASTER_KEY_ACCOUNT)
  }

  fn put_master_key(backend: &MemoryBackend) {
    backend.entries.lock().unwrap().insert(
      MASTER_KEY_ACCOUNT.to_string(),
      general_purpose::STANDARD.encode(KEY).into_bytes(),
    );
  }

  #[test]
  fn the_old_vault_moves_to_the_keyring() {
    let dir = temp_dir();
    let vault = dir.join("vault.hold");
    write_vault(&vault, &[("auth.username", "me"), ("auth.bearer", "token")]);
    let (store, backend) = store(&dir);
    put_master_key(&backend);

    migrate(&store, &vault).unwrap();
    store.load();

    assert!(!vault.exists());
    assert!(!has_master_key(&backend));
    let secrets = store.load_auth_secrets().unwrap();
    assert_eq!(secrets.username.as_deref(), Some("me"));
    assert_eq!(secrets.bearer_token.as_deref(), Some("token"));
  }

  #[test]
  fn the_vault_is_kept_when_the_keyring_rejects_writes() {
    let dir = temp_dir();
    let vault = dir.join("vault.hold");
    write_vault(&vault, &[("auth.password", "secret")]);
    let (store, backend) = store(&dir);
    put_master_key(&backend);
    *backend.fail_writes.lock().unwrap() = true;

    assert!(migrate(&store, &vault).is_err());
    assert!(vault.exists());
    assert!(has_master_key(&backend));
  }

  #[test]
  fn a_vault_without_its_key_is_left_alone() {
    let dir = temp_dir();
    let vault = dir.join("vault.hold");
    write_vault(&vault, &[("auth.password", "secret")]);
    let (store, _backend) = store(&dir);

    migrate(&store, &vault).unwrap();
    store.load();

    assert!(vault.exists());
    assert!(!store.is_unlocked());
  }
}
