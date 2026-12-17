use crate::secrets::SecretStore;
use tauri::State;

#[tauri::command]
pub async fn stronghold_keys(state: State<'_, SecretStore>) -> Result<Vec<Vec<u8>>, String> {
  Ok(state.keys()?.into_iter().map(String::into_bytes).collect())
}
