//! What is on this Mac and what is being installed, the same for every window.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, WebviewWindow};

use super::check::{self, Installed};
use super::install::{Installable, Progress, Step, forget, install};
use crate::agents::commands::installed;
use crate::github::my_work;
use crate::live::facts::Facts;
use crate::settings::AgentName;

const NOT_FOUND: &str = "Homebrew says that it is installed, but it was not found on this Mac";

/// How installing one of them goes. Neither when it is done.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
struct Install {
    installing: Option<Progress>,
    /// Why it was not installed.
    problem: Option<String>,
}

/// What the windows get, now and after every change.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    /// Those on this Mac. None until they were looked for.
    agents: Option<Vec<AgentName>>,
    /// With more about each one, which takes longer to find out.
    tools: Option<Vec<Installed>>,
    is_looking: bool,
    installs: BTreeMap<Installable, Install>,
}

#[derive(Default)]
struct Inner {
    shown: Shown,
    windows: BTreeMap<String, Channel<Shown>>,
    looks: u32,
    queue: VecDeque<Installable>,
    is_working: bool,
}

impl Inner {
    /// Sent while it is locked, so an older state never comes last.
    fn send(&mut self) {
        let shown = &self.shown;
        self.windows.retain(|window, output| {
            let sent = output.send(shown.clone());
            if let Err(error) = &sent {
                eprintln!("The window {window} does not hear about tools any more: {error}");
            }
            sent.is_ok()
        });
    }
}

#[derive(Default)]
pub struct Installs {
    inner: Mutex<Inner>,
    /// Held while looking, so the newest answer is always the last one.
    turn: Mutex<()>,
}

impl Installs {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes something, and tells every window.
    fn change<Answer>(&self, change: impl FnOnce(&mut Inner) -> Answer) -> Answer {
        let mut inner = self.lock();
        let answer = change(&mut inner);
        inner.send();
        answer
    }

    fn follow(&self, window: &str, output: Channel<Shown>) {
        self.change(|inner| inner.windows.insert(window.to_owned(), output));
    }

    /// The window is gone, or shows something else now.
    pub fn forget(&self, window: &str) {
        self.lock().windows.remove(window);
    }

    /// Puts them in the queue. True when somebody has to start working on it.
    fn add(&self, wanted: &[Installable]) -> bool {
        self.change(|inner| {
            for &what in wanted {
                let install = inner.shown.installs.entry(what).or_default();
                if install.installing.is_some() {
                    continue;
                }
                *install = Install {
                    installing: Some(Progress::of(Step::Waiting)),
                    problem: None,
                };
                inner.queue.push_back(what);
            }
            let is_new = !inner.is_working && !inner.queue.is_empty();
            inner.is_working |= is_new;
            is_new
        })
    }

    /// The next one of the queue. The work is over when there is none.
    fn next(&self) -> Option<Installable> {
        let mut inner = self.lock();
        let next = inner.queue.pop_front();
        inner.is_working = next.is_some();
        next
    }

    fn set(&self, what: Installable, installing: Option<Progress>, problem: Option<String>) {
        let install = Install {
            installing,
            problem,
        };
        self.change(|inner| inner.shown.installs.insert(what, install));
    }

    /// None until it was looked for.
    fn can_install(&self, what: Installable) -> Option<bool> {
        let inner = self.lock();
        let tools = inner.shown.tools.as_ref()?;
        Some(tools.iter().any(|tool| tool.can_be_installed_as(what)))
    }

    /// Looks for all of them. `find` tells which agents are there as soon as it
    /// knows, and returns the rest.
    fn look(&self, find: impl FnOnce(&dyn Fn(Vec<AgentName>)) -> Vec<Installed>) {
        self.change(|inner| {
            inner.looks += 1;
            inner.shown.is_looking = true;
        });
        let turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let tools = find(&|agents| self.change(|inner| inner.shown.agents = Some(agents)));
        self.change(|inner| {
            inner.shown.tools = Some(tools);
            inner.looks -= 1;
            inner.shown.is_looking = inner.looks > 0;
        });
        drop(turn);
    }

    /// Installs what is in the queue, one after another. `install` is told when
    /// Homebrew has an old record of an agent that is gone.
    fn work(
        &self,
        look: impl Fn(),
        install: impl Fn(Installable, bool, &dyn Fn(Progress)) -> Result<(), String>,
    ) {
        while let Some(what) = self.next() {
            if self.can_install(what).is_none() {
                // A window that just opened may be looking already.
                drop(self.turn.lock().unwrap_or_else(PoisonError::into_inner));
            }
            if self.can_install(what).is_none() {
                look();
            }
            // It is there, or its row says what to type without Homebrew.
            if self.can_install(what) != Some(true) {
                self.set(what, None, None);
                continue;
            }
            let attempt = |is_gone| {
                let done = install(what, is_gone, &|now| self.set(what, Some(now), None));
                done.err().or_else(|| {
                    // The row stays busy until the tool is found.
                    look();
                    (self.can_install(what) == Some(true)).then(|| NOT_FOUND.to_owned())
                })
            };
            let mut problem = attempt(false);
            // The user deleted it, and Homebrew does not know.
            if problem.as_deref() == Some(NOT_FOUND) && what.is_agent() {
                problem = attempt(true);
            }
            self.set(what, None, problem);
        }
    }
}

fn look(app: &AppHandle) {
    app.state::<Installs>().look(|tell| {
        let tools = app.state::<Facts>().look_for_tools();
        let agents = installed(&tools);
        tell(agents.clone());
        let versions = check::versions(&tools);
        let account = tools
            .gh
            .as_ref()
            .map(|gh| my_work::login(Some(gh.as_path())));
        check::list(&tools, &agents, &versions, account)
    });
}

/// Sends what is known to `output` now and after every change, and looks again.
#[tauri::command]
pub fn watch_tools(app: AppHandle, window: WebviewWindow, output: Channel<Shown>) {
    app.state::<Installs>().follow(window.label(), output);
    thread::spawn(move || look(&app));
}

/// Looks for the user's tools again.
#[tauri::command(async)]
pub fn look_for_tools(app: AppHandle) {
    look(&app);
}

/// Installs those that are missing, because the user picked them.
#[tauri::command]
pub fn install_tools(app: AppHandle, tools: Vec<Installable>) {
    if !app.state::<Installs>().add(&tools) {
        return;
    }
    thread::spawn(move || {
        let installs = app.state::<Installs>();
        installs.work(
            || look(&app),
            |what, is_gone, tell| run(&app, what, is_gone, tell),
        );
    });
}

fn run(
    app: &AppHandle,
    what: Installable,
    is_gone: bool,
    tell: &dyn Fn(Progress),
) -> Result<(), String> {
    let tools = app
        .state::<Facts>()
        .tools_with(|tools| tools.brew.is_some());
    let brew = tools.brew.ok_or("Homebrew was not found on this Mac")?;
    if is_gone {
        tell(Progress::of(Step::Preparing));
        forget(&brew, tools.path.as_deref(), what)?;
    }
    let downloads = std::env::home_dir().map(|home| home.join("Library/Caches/Homebrew/downloads"));
    install(
        &brew,
        tools.path.as_deref(),
        what,
        downloads.as_deref(),
        tell,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::Tools;
    use std::cell::{Cell, RefCell};
    use std::sync::Arc;
    use tauri::ipc::InvokeResponseBody;

    type Said = Arc<Mutex<Vec<serde_json::Value>>>;

    /// A window that keeps everything it is told.
    fn window(installs: &Installs, name: &str) -> Said {
        let said = Said::default();
        let to = said.clone();
        let output = Channel::new(move |body| {
            if let InvokeResponseBody::Json(text) = body {
                let value = serde_json::from_str(&text).expect("JSON");
                to.lock().expect("a lock").push(value);
            }
            Ok(())
        });
        installs.follow(name, output);
        said
    }

    fn last(said: &Said) -> serde_json::Value {
        said.lock().expect("a lock").last().expect("some").clone()
    }

    /// A Mac with Homebrew and these agents.
    fn find(installs: &Installs, agents: &[AgentName]) {
        installs.look(|tell| {
            tell(agents.to_vec());
            let tools = Tools {
                brew: Some("/b/brew".into()),
                has_claude: true,
                ..Tools::default()
            };
            check::list(&tools, agents, &check::Versions::default(), None)
        });
    }

    #[test]
    fn every_window_sees_an_install_from_any_of_them() {
        let installs = Installs::default();
        let setup = window(&installs, "main");
        let settings = window(&installs, "settings");
        find(&installs, &[]);
        assert_eq!(last(&settings)["isLooking"], false);
        assert!(installs.add(&[Installable::CodexDesktop]));
        let is_there = Cell::new(false);
        let look = || {
            let there = [AgentName::CodexDesktop];
            find(&installs, if is_there.get() { &there } else { &[] });
        };
        installs.work(look, |_, _, tell| {
            tell(Progress::of(Step::Downloading));
            // One that opens in the middle knows it too.
            let late = window(&installs, "late");
            for said in [&setup, &settings, &late] {
                let install = &last(said)["installs"]["codexDesktop"];
                assert_eq!(install["installing"]["step"], "downloading");
            }
            is_there.set(true);
            Ok(())
        });
        assert_eq!(last(&setup), last(&settings));
        assert_eq!(last(&setup)["agents"], serde_json::json!(["codexDesktop"]));
        let done = serde_json::json!({ "installing": null, "problem": null });
        assert_eq!(last(&setup)["installs"]["codexDesktop"], done);
        installs.forget("main");
        let count = setup.lock().expect("a lock").len();
        find(&installs, &[]);
        assert_eq!(setup.lock().expect("a lock").len(), count);
    }

    #[test]
    fn they_are_installed_one_after_another_and_only_once() {
        let installs = Installs::default();
        assert!(installs.add(&[Installable::CodexDesktop, Installable::Tmux]));
        // The other window asks too. Claude Code is there already.
        assert!(!installs.add(&[Installable::Tmux, Installable::Claude]));
        let done = RefCell::new(Vec::new());
        // Nobody has looked before, so that comes first.
        let look = || find(&installs, &[]);
        installs.work(look, |what, _, _| {
            done.borrow_mut().push(what);
            Err("No internet".to_owned())
        });
        assert_eq!(
            *done.borrow(),
            [Installable::CodexDesktop, Installable::Tmux]
        );
        let problem = |what| installs.lock().shown.installs[&what].problem.clone();
        assert_eq!(problem(Installable::Tmux).as_deref(), Some("No internet"));
        assert_eq!(problem(Installable::Claude), None);
        // Trying again starts anew, and forgets the reason.
        assert!(installs.add(&[Installable::Tmux]));
        assert_eq!(problem(Installable::Tmux), None);
        installs.work(look, |_, is_gone, _| {
            assert!(!is_gone, "others may need tmux");
            Ok(())
        });
        assert_eq!(problem(Installable::Tmux).as_deref(), Some(NOT_FOUND));
    }

    #[test]
    fn an_agent_that_the_user_deleted_is_installed_again() {
        let installs = Installs::default();
        let is_there = Cell::new(false);
        let look = || {
            let there = [AgentName::CodexDesktop];
            find(&installs, if is_there.get() { &there } else { &[] });
        };
        let problem = || {
            let what = Installable::CodexDesktop;
            installs.lock().shown.installs[&what].problem.clone()
        };
        let asked = RefCell::new(Vec::new());
        installs.add(&[Installable::CodexDesktop]);
        installs.work(look, |_, is_gone, _| {
            asked.borrow_mut().push(is_gone);
            // Homebrew does nothing while it has the old record.
            is_there.set(is_gone);
            Ok(())
        });
        assert_eq!(*asked.borrow(), [false, true]);
        assert_eq!(problem(), None);
        // Only once more, and then it says so.
        is_there.set(false);
        look();
        asked.borrow_mut().clear();
        installs.add(&[Installable::CodexDesktop]);
        installs.work(look, |_, is_gone, _| {
            asked.borrow_mut().push(is_gone);
            Ok(())
        });
        assert_eq!(*asked.borrow(), [false, true]);
        assert_eq!(problem().as_deref(), Some(NOT_FOUND));
    }
}
