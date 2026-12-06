//! The one door between the web view and the command API (migration plan §5.1).
//! Commands run on a blocking thread so export, import and page counts never
//! freeze the window. After a command that changed the project, the bridge
//! tells every view with the `project-changed` event (§5.3).

use portmanteau_api::{ApiResponse, Workspace};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::Emitter;

pub struct State(pub Arc<Mutex<Workspace>>);

impl State {
    pub fn new() -> Self {
        State(Arc::new(Mutex::new(Workspace::demo())))
    }
}

/// What the web view receives for every command: the API's answer plus the
/// project's revision after it, so a caller knows which change was its own.
#[derive(Serialize)]
pub struct Reply {
    #[serde(flatten)]
    pub response: ApiResponse,
    pub revision: u64,
}

/// The event's payload.
#[derive(Serialize, Clone)]
pub struct ProjectChanged {
    pub revision: u64,
    pub command: String,
}

/// Run one command; returns the reply and, if the revision moved, the event to send.
pub fn run(ws: &mut Workspace, command: &str, payload: serde_json::Value) -> (Reply, Option<ProjectChanged>) {
    let before = ws.revision;
    let response = ws.execute(command, payload);
    let revision = ws.revision;
    let event = (revision != before).then(|| ProjectChanged { revision, command: command.to_string() });
    (Reply { response, revision }, event)
}

#[tauri::command]
pub async fn execute(
    app: tauri::AppHandle,
    state: tauri::State<'_, State>,
    command: String,
    payload: serde_json::Value,
) -> Result<Reply, String> {
    let workspace = Arc::clone(&state.0);
    let (reply, event) = tauri::async_runtime::spawn_blocking(move || {
        let mut ws = workspace.lock().map_err(|_| "the project is unavailable".to_string())?;
        Ok::<_, String>(run(&mut ws, &command, payload))
    })
    .await
    .map_err(|e| e.to_string())??;
    if let Some(event) = event {
        let _ = app.emit("project-changed", event);
    }
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_change_sends_an_event_and_a_read_does_not() {
        let mut ws = Workspace::demo();
        let (read, event) = run(&mut ws, "document.list", json!({}));
        assert!(read.response.ok);
        assert!(event.is_none());

        let (changed, event) = run(&mut ws, "project.update", json!({"author": "New Name"}));
        let event = event.expect("a change must be announced");
        assert_eq!(event.command, "project.update");
        assert_eq!(event.revision, changed.revision);
        assert!(changed.revision > read.revision);
    }

    #[test]
    fn the_reply_carries_the_revision_next_to_the_api_fields() {
        let mut ws = Workspace::demo();
        let (reply, _) = run(&mut ws, "project.info", json!({}));
        let value = serde_json::to_value(&reply).unwrap();
        assert!(value["ok"].is_boolean() && value["revision"].is_u64() && value["data"].is_object());
    }
}
