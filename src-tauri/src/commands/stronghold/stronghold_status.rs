use crate::secrets::SecretStore;
use tauri::State;

#[derive(serde::Serialize)]
pub struct VaultStatus {
  pub unlocked: bool,
  pub init_error: Option<String>,
}

impl VaultStatus {
  pub fn of(state: &SecretStore) -> Self {
    Self {
      unlocked: state.is_unlocked(),
      init_error: state.init_error(),
    }
  }
}

#[tauri::command]
pub async fn stronghold_status(state: State<'_, SecretStore>) -> Result<VaultStatus, String> {
  Ok(VaultStatus::of(&state))
}
