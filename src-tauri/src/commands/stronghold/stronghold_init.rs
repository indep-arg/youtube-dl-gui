use crate::commands::VaultStatus;
use crate::secrets::SecretStore;
use tauri::State;

#[tauri::command]
pub async fn stronghold_init(state: State<'_, SecretStore>) -> Result<VaultStatus, String> {
  if let Err(init_err) = state.enable() {
    state.set_init_error(format!("Vault initialize failed: {init_err}"));
  }
  Ok(VaultStatus::of(&state))
}
