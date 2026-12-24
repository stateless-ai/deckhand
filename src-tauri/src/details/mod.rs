//! A window for each conversation the user wants to read. It only reads: the
//! file Claude Code or Codex keeps, and only while the window is open.

mod changes;
mod codex;
mod entries;
mod follow;
mod question;
mod words;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::agents::shell::is_conversation;
use crate::connect::{claude_home, codex_home};
use crate::live::LiveDeck;
use crate::places::Place;
use crate::sessions::card::{Card, Millis, Status};
use crate::sessions::event::Tool;
use changes::Opened;
use entries::Entry;
use follow::{Follower, News};

/// The names of these windows begin with this. Their rights are in
/// `capabilities/details.json`.
const LABEL: &str = "details-";

/// How often to look for something new.
const LOOK: Duration = Duration::from_millis(500);

/// The open windows, by their label.
#[derive(Default)]
pub struct Details(Mutex<HashMap<String, Arc<Viewer>>>);

struct Viewer {
    session: String,
    /// As it was last known, because an ended session has no card any more.
    head: Mutex<Head>,
    follower: Mutex<Follower>,
    /// Counts how often the page was loaded. Only the last one gets news.
    run: AtomicU32,
}

/// What the top of the window shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Head {
    session: String,
    tool: Tool,
    /// Where it runs, when Deckhand did not start it.
    place: Option<Place>,
    model: Option<String>,
    title: String,
    path: String,
    branch: Option<String>,
    status: Status,
    reason: Option<String>,
    needs_you_since: Option<Millis>,
    has_ended: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    head: Head,
    #[serde(flatten)]
    page: Page,
    /// Some lines were not understood.
    has_gaps: bool,
    problem: Option<String>,
}

/// Entries that are new or changed.
#[derive(Clone, Debug, Serialize)]
pub struct Page {
    /// Another one than before means that everything was read anew.
    edition: u32,
    entries: Vec<Entry>,
}

impl Details {
    fn windows(&self) -> MutexGuard<'_, HashMap<String, Arc<Viewer>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The one that belongs to this window, and no other.
    fn of(&self, window: &WebviewWindow) -> Result<Arc<Viewer>, String> {
        let viewer = self.windows().get(window.label()).cloned();
        viewer.ok_or_else(|| "This window shows no conversation".to_owned())
    }

    /// Stops reading for a window that was closed.
    pub fn forget(&self, label: &str) {
        if let Some(viewer) = self.windows().remove(label) {
            viewer.run.fetch_add(1, Ordering::Relaxed);
        }
    }
}

impl Head {
    fn new(session: &str, card: Card) -> Self {
        Self {
            session: session.to_owned(),
            tool: card.tool,
            place: card.place,
            model: card.model,
            title: card.title,
            path: card.path,
            branch: card.branch,
            status: card.status,
            reason: card.reason,
            needs_you_since: card.needs_you_since,
            has_ended: false,
        }
    }
}

impl Viewer {
    fn follower(&self) -> MutexGuard<'_, Follower> {
        self.follower.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The head as it is now, and whether that is new.
    fn head(&self, app: &AppHandle) -> (Head, bool) {
        let card = app.state::<LiveDeck>().lock().real.view_of(&self.session);
        let mut head = self.head.lock().unwrap_or_else(PoisonError::into_inner);
        let now = match card {
            Some(card) => Head::new(&self.session, card),
            None => Head {
                has_ended: true,
                ..head.clone()
            },
        };
        let is_new = *head != now;
        *head = now;
        (head.clone(), is_new)
    }

    /// What to tell the page, if anything. A page that was just loaded gets the
    /// end of the conversation.
    fn update(
        &self,
        app: &AppHandle,
        is_first: bool,
        problem: &mut Option<String>,
    ) -> Option<Update> {
        let (head, has_new_head) = self.head(app);
        let mut follower = self.follower();
        let looked = follower.look();
        let before = problem.take();
        let news = looked.unwrap_or_else(|error| {
            *problem = Some(format!("The conversation cannot be read: {error}"));
            News::Nothing
        });
        let entries = match news {
            _ if is_first => follower.page(None),
            News::Anew => follower.page(None),
            News::Changed(ids) => {
                let all = &follower.conversation.entries;
                ids.iter().filter_map(|id| all.get(*id).cloned()).collect()
            }
            News::Nothing if has_new_head || *problem != before => Vec::new(),
            News::Nothing => return None,
        };
        Some(Update {
            head,
            page: Page {
                edition: follower.edition,
                entries,
            },
            has_gaps: follower.conversation.has_gaps,
            problem: problem.clone(),
        })
    }
}

/// Opens the conversation of a card, or brings its window to the front.
#[tauri::command(async)]
pub fn open_details(app: AppHandle, card: String) -> Result<(), String> {
    let (session, tool, shown) = {
        let live = app.state::<LiveDeck>();
        let decks = live.lock();
        if decks.is_demo() {
            return Err("This is a made-up session, so there is nothing to read".to_owned());
        }
        let found = decks.real.whereabouts(&card);
        let found = found.ok_or("This session is not known any more")?;
        let shown = decks.real.view_of(&found.session);
        (found.session, found.tool, shown)
    };
    let shown = shown.filter(|_| is_conversation(&session));
    let shown = shown.ok_or("Nothing was asked in this session yet")?;
    let home = match tool {
        Tool::Claude => claude_home().ok_or("The folder of Claude Code was not found")?,
        Tool::Codex => codex_home().ok_or("The folder of Codex was not found")?,
    };

    let label = format!("{LABEL}{session}");
    let failed = |error: tauri::Error| format!("The window could not be opened: {error}");
    let details = app.state::<Details>();
    if details.windows().contains_key(&label) {
        // Missing while the first click still opens it.
        let Some(window) = app.get_webview_window(&label) else {
            return Ok(());
        };
        return window
            .unminimize()
            .and_then(|()| window.set_focus())
            .map_err(failed);
    }
    let title = shown.title.clone();
    let viewer = Viewer {
        head: Mutex::new(Head::new(&session, shown)),
        follower: Mutex::new(Follower::new(tool, home, session.clone())),
        session,
        run: AtomicU32::new(0),
    };
    // Not held while the window is built: that waits for the main thread, which
    // may be waiting for the list to forget another window.
    details.windows().insert(label.clone(), Arc::new(viewer));
    let window = WebviewWindowBuilder::new(&app, &label, WebviewUrl::default())
        .title(title)
        .inner_size(760.0, 800.0)
        .min_inner_size(420.0, 300.0)
        // Links open in the browser. Nothing may take the place of the page.
        .on_navigation(is_own_page)
        .build();
    if let Err(error) = window {
        details.forget(&label);
        return Err(failed(error));
    }
    Ok(())
}

pub fn is_own_page(url: &Url) -> bool {
    url.scheme() == "tauri" || (cfg!(dev) && url.host_str() == Some("localhost"))
}

/// Sends the end of this window's conversation to `output`, and then whatever
/// changes until the window is closed.
#[tauri::command]
pub fn watch_details(
    window: WebviewWindow,
    details: State<'_, Details>,
    output: Channel<Update>,
) -> Result<(), String> {
    let viewer = details.of(&window)?;
    let run = viewer.run.fetch_add(1, Ordering::Relaxed) + 1;
    thread::spawn(move || {
        let app = window.app_handle();
        let mut is_first = true;
        let mut problem = None;
        let mut title = String::new();
        while viewer.run.load(Ordering::Relaxed) == run {
            if let Some(update) = viewer.update(app, is_first, &mut problem) {
                if update.head.title != title {
                    title.clone_from(&update.head.title);
                    if let Err(error) = window.set_title(&title) {
                        eprintln!("A window keeps its old title: {error}");
                    }
                }
                if let Err(error) = output.send(update) {
                    eprintln!("A window does not follow its conversation any more: {error}");
                    break;
                }
            }
            is_first = false;
            thread::sleep(LOOK);
        }
    });
    Ok(())
}

/// The entries before this one.
#[tauri::command(async)]
pub fn get_older_details(
    window: WebviewWindow,
    details: State<'_, Details>,
    before: usize,
) -> Result<Page, String> {
    let viewer = details.of(&window)?;
    let follower = viewer.follower();
    Ok(Page {
        edition: follower.edition,
        entries: follower.page(Some(before)),
    })
}

/// The output of a step and what it changed.
#[tauri::command(async)]
pub fn get_step(
    window: WebviewWindow,
    details: State<'_, Details>,
    id: usize,
) -> Result<Opened, String> {
    let viewer = details.of(&window)?;
    let opened = viewer.follower().open(id);
    opened.map_err(|error| format!("This step cannot be shown: {error}"))
}
