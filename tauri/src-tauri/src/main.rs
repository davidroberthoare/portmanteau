mod bridge;
mod recovery;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(bridge::State::new())
        .register_uri_scheme_protocol("pm-asset", |ctx, request| {
            use tauri::Manager;
            let state = ctx.app_handle().state::<bridge::State>();
            let (status, media, bytes) = match state.ws.lock() {
                Ok(ws) => bridge::asset_response(&ws, request.uri().path()),
                Err(_) => (500, "text/plain", Vec::new()),
            };
            tauri::http::Response::builder().status(status).header("Content-Type", media).body(bytes).unwrap()
        })
        .invoke_handler(tauri::generate_handler![bridge::execute, bridge::app_info, bridge::settings_get, bridge::settings_update, bridge::style_defaults_get,
            bridge::style_defaults_save,
            bridge::theme_save,
            bridge::theme_delete,
            bridge::theme_import,
            bridge::theme_export,
            bridge::themes_user, bridge::languages_user, bridge::welcome_localize, bridge::copy_close, bridge::open_written_file, bridge::print_window, bridge::open_attachment, bridge::language_import, bridge::language_export, bridge::recovery_info, bridge::recovery_keep, bridge::recovery_answer])
        .run(tauri::generate_context!())
        .expect("error while running Portmanteau");
}
