mod alerts;
mod clock;
pub mod connect;
pub mod demo;
mod git;
pub mod github;
pub mod ingest;
pub mod live;
pub mod sessions;
mod settings;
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
            live::close_session,
            live::can_turn_on_alerts,
            live::turn_on_alerts,
            live::facts::get_my_work,
            live::facts::get_pull_request
        ])
        .setup(|app| {
            // The name lives in tauri.conf.json only, so take the title from there.
            let window = app
                .get_webview_window("main")
                .ok_or("tauri.conf.json defines no main window")?;
            window.set_title(&app.package_info().name)?;
            live::hear_clicks(app.handle());
            live::facts::start(app.handle());
            let is_demo = std::env::args().skip(1).any(|arg| arg == "--demo");
            if live::follow_sessions(app.handle()) && !is_demo {
                live::connect(app.handle());
            }
            if is_demo {
                live::play_demo(app.handle())?;
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Focused(is_focused) = event {
                window.state::<live::LiveDeck>().set_in_front(*is_focused);
                // Missing while the app is still starting.
                let facts = window.try_state::<live::facts::Facts>();
                if let Some(facts) = facts.filter(|_| *is_focused) {
                    facts.look_everywhere();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("the app could not start")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                live::finish(app);
            }
        });
}
