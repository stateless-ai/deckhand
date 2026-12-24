mod clock;
pub mod connect;
pub mod demo;
mod git;
pub mod github;
pub mod ingest;
pub mod live;
pub mod sessions;
pub mod store;
mod tools;

use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(live::LiveDeck::default())
        .invoke_handler(tauri::generate_handler![
            live::get_deck,
            live::start_demo,
            live::leave_demo,
            live::close_session
        ])
        .setup(|app| {
            // The name lives in tauri.conf.json only, so take the title from there.
            let window = app
                .get_webview_window("main")
                .ok_or("tauri.conf.json defines no main window")?;
            window.set_title(&app.package_info().name)?;
            let is_demo = std::env::args().skip(1).any(|arg| arg == "--demo");
            if live::follow_sessions(app.handle()) && !is_demo {
                live::connect(app.handle());
            }
            if is_demo {
                live::play_demo(app.handle())?;
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the app could not start")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                live::finish(app);
            }
        });
}
