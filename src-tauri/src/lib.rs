mod agents;
mod alerts;
mod clock;
pub mod connect;
pub mod demo;
mod details;
mod git;
pub mod github;
pub mod ingest;
pub mod live;
mod places;
mod self_test;
pub mod sessions;
mod settings;
pub mod store;
mod terminal;
mod tools;
mod uninstall;

use tauri::Manager;

/// The label of the window with the cards, from tauri.conf.json.
const DECK: &str = "main";

pub fn run() {
    let has = |name: &str| std::env::args().skip(1).any(|arg| arg == name);
    if has("--uninstall") {
        std::process::exit(uninstall::run(has("--yes")));
    }
    let is_self_test = has("--self-test");
    let is_demo = is_self_test || has("--demo");
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(live::LiveDeck::default())
        .manage(ingest::shared::CodexTerminals::default())
        .manage(terminal::Terminals::default())
        .manage(details::Details::default())
        .manage(settings::commands::Watch::default())
        .manage(tools::installs::Installs::default())
        .menu(menu)
        .on_menu_event(|app, event| {
            if event.id() == settings::commands::LABEL {
                live::log_failure(settings::commands::show(app));
            }
        })
        .invoke_handler(tauri::generate_handler![
            live::get_deck,
            live::start_demo,
            live::leave_demo,
            live::close_session,
            live::facts::get_my_work,
            live::facts::get_pull_request,
            details::open_details,
            details::watch_details,
            details::get_older_details,
            details::get_step,
            agents::commands::get_start_options,
            agents::commands::choose_folder,
            agents::commands::clone_repo,
            agents::commands::start_agent,
            agents::commands::get_start_form,
            agents::commands::start_on_item,
            agents::commands::start_in_desktop,
            agents::commands::start_item_in_desktop,
            agents::commands::quit_agent,
            agents::bring_in::get_bring_in,
            agents::bring_in::bring_in,
            agents::bring_in::show_in_old_tab,
            settings::commands::open_settings,
            settings::commands::watch_settings,
            settings::commands::change_setting,
            settings::commands::adopt_theme,
            settings::commands::get_repo_folders,
            settings::commands::add_repo_folder,
            settings::commands::remove_repo_folder,
            settings::commands::get_agents,
            settings::commands::get_tools,
            settings::commands::install_tool,
            tools::installs::watch_tools,
            tools::installs::look_for_tools,
            tools::installs::install_tools,
            settings::commands::get_file_apps,
            settings::commands::open_settings_file,
            settings::commands::show_setup,
            settings::commands::finish_setup,
            settings::commands::ask_for_alerts,
            places::commands::go_to_session,
            places::commands::get_terminals,
            places::commands::pop_out,
            terminal::open_terminal,
            terminal::write_terminal,
            terminal::resize_terminal,
            terminal::close_terminal
        ])
        .setup(move |app| {
            // The name lives in tauri.conf.json only, so take the title from there.
            let window = app
                .get_webview_window(DECK)
                .ok_or("tauri.conf.json defines no main window")?;
            window.set_title(&app.package_info().name)?;
            // Before the page is drawn, so it never flashes the wrong colors.
            if let Err(problem) = live::facts::settings(app.handle()) {
                eprintln!("The settings are not used: {problem}");
            }
            live::start_alerts(app.handle());
            live::facts::start(app.handle());
            agents::start(app.handle());
            if live::follow_sessions(app.handle()) && !is_demo {
                live::connect(app.handle());
            }
            if is_demo {
                live::play_demo(app.handle())?;
            }
            if is_self_test {
                self_test::start(app.handle());
            }
            Ok(())
        })
        .on_page_load(|webview, page| {
            // The deck is the only page with terminals.
            let is_new = page.event() == tauri::webview::PageLoadEvent::Started;
            if is_new && webview.label() == DECK {
                webview.state::<terminal::Terminals>().close_all();
            }
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                window.state::<details::Details>().forget(window.label());
                window
                    .state::<settings::commands::Watch>()
                    .stop(window.label());
                window
                    .state::<tools::installs::Installs>()
                    .forget(window.label());
                // The other windows belong to the deck.
                if window.label() == DECK {
                    window.app_handle().exit(0);
                }
            }
            if window.label() != DECK {
                return;
            }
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

/// The usual menu, with Settings where Mac apps have it.
fn menu(app: &tauri::AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    let menu = Menu::default(app)?;
    let items = menu.items()?;
    if let Some(own) = items.first().and_then(|item| item.as_submenu()) {
        let keys = Some("CmdOrCtrl+,");
        let id = settings::commands::LABEL;
        let item = MenuItem::with_id(app, id, "Settings…", true, keys)?;
        // After "About" and its line.
        own.insert(&item, 2)?;
        own.insert(&PredefinedMenuItem::separator(app)?, 3)?;
    }
    Ok(menu)
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_command_can_be_called_from_one_kind_of_window() {
        let source = include_str!("lib.rs");
        let (_, rest) = source.split_once("generate_handler![").expect("commands");
        let (commands, _) = rest.split_once(']').expect("their end");
        let rights = include_str!("../permissions/commands.toml");
        for command in commands.split(',') {
            let name = command.trim().rsplit("::").next().expect("a name");
            let count = rights.matches(&format!("\"{name}\"")).count();
            assert_eq!(count, 1, "{name} in permissions/commands.toml");
        }
    }
}
