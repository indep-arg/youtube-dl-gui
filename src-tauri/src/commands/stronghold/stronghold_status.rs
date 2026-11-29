use crate::stronghold::stronghold_state::StrongholdState;
use tauri::State;

#[derive(serde::Serialize)]
pub struct VaultStatus {
  pub unlocked: bool,
  pub init_error: Option<String>,
}

impl VaultStatus {
  pub fn of(state: &StrongholdState) -> Self {
    Self {
      unlocked: state.inner.lock().unwrap().is_some(),
      init_error: state.init_error.lock().unwrap().clone(),
    }
  }
}

#[tauri::command]
pub async fn stronghold_status(state: State<'_, StrongholdState>) -> Result<VaultStatus, String> {
  Ok(VaultStatus::of(&state))
}
