use crate::secrets::SecretStore;
use std::collections::BTreeMap;
use tauri::State;

#[tauri::command]
pub async fn stronghold_set(
  state: State<'_, SecretStore>,
  entries: BTreeMap<String, Option<Vec<u8>>>,
) -> Result<(), String> {
  state.set(entries)
}
