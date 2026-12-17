use crate::secrets::SecretStore;
use std::collections::BTreeMap;
use tauri::State;

#[tauri::command]
pub async fn stronghold_get(
  state: State<'_, SecretStore>,
  keys: Vec<String>,
) -> Result<BTreeMap<String, Option<Vec<u8>>>, String> {
  state.get(&keys)
}
