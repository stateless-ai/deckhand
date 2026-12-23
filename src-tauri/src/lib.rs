use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            // The name lives in tauri.conf.json only, so take the title from there.
            let window = app
                .get_webview_window("main")
                .ok_or("tauri.conf.json defines no main window")?;
            window.set_title(&app.package_info().name)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("the app could not start");
}
