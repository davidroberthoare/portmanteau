mod bridge;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(bridge::State::new())
        .invoke_handler(tauri::generate_handler![bridge::execute, bridge::app_info])
        .run(tauri::generate_context!())
        .expect("error while running Portmanteau");
}
