use portmanteau_api::{ApiResponse, Workspace};
use std::sync::Mutex;

#[tauri::command]
fn execute(
    state: tauri::State<Mutex<Workspace>>,
    command: String,
    payload: serde_json::Value,
) -> ApiResponse {
    state.lock().unwrap().execute(&command, payload)
}

fn main() {
    tauri::Builder::default()
        .manage(Mutex::new(Workspace::demo()))
        .invoke_handler(tauri::generate_handler![execute])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
