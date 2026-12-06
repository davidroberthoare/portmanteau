mod bridge;

fn main() {
    tauri::Builder::default()
        .manage(bridge::State::new())
        .invoke_handler(tauri::generate_handler![bridge::execute])
        .run(tauri::generate_context!())
        .expect("error while running Portmanteau");
}
