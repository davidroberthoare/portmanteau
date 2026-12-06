//! The one door between the web view and the command API (migration plan §5.1).
//! Commands run on a blocking thread so export, import and page counts never
//! freeze the window.

use portmanteau_api::{ApiResponse, Workspace};
use std::sync::{Arc, Mutex};

pub struct State(pub Arc<Mutex<Workspace>>);

impl State {
    pub fn new() -> Self {
        State(Arc::new(Mutex::new(Workspace::demo())))
    }
}

#[tauri::command]
pub async fn execute(
    state: tauri::State<'_, State>,
    command: String,
    payload: serde_json::Value,
) -> Result<ApiResponse, String> {
    let workspace = Arc::clone(&state.0);
    tauri::async_runtime::spawn_blocking(move || {
        let mut ws = workspace.lock().map_err(|_| "the project is unavailable".to_string())?;
        Ok(ws.execute(&command, payload))
    })
    .await
    .map_err(|e| e.to_string())?
}
