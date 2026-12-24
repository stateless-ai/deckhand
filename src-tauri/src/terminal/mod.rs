//! Shows agents' terminals in the window. Each view is a tmux client in a pty
//! of its own. Closing one never touches the agent.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt::Display;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Manager, State};

use crate::agents::Agents;
use crate::agents::id::AgentId;
use crate::agents::tmux::environment;

/// More than fits on any screen. Larger numbers are mistakes.
const MOST_CELLS: u16 = 1000;

/// What is pasted at once. The window cuts longer texts into pieces.
const MAX_INPUT: usize = 1024 * 1024;

#[derive(Default)]
pub struct Terminals {
    next: AtomicU32,
    views: Mutex<HashMap<u32, View>>,
}

struct View {
    pty: Box<dyn MasterPty + Send>,
    /// With a lock of its own: writing waits when its client is busy, and the
    /// other terminals must not wait with it.
    input: Arc<Mutex<Box<dyn Write + Send>>>,
    client: Box<dyn Child + Send + Sync>,
}

impl Terminals {
    fn views(&self) -> MutexGuard<'_, HashMap<u32, View>> {
        self.views.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Shows what this program draws until the view is closed. `on_output`
    /// returns whether anyone still looks, `on_end` gets the view.
    fn open(
        &self,
        (program, arguments): (OsString, Vec<OsString>),
        size: PtySize,
        mut on_output: impl FnMut(Vec<u8>) -> bool + Send + 'static,
        on_end: impl FnOnce(u32) + Send + 'static,
    ) -> Result<u32, String> {
        let mut command = CommandBuilder::new(program);
        command.args(arguments);
        command.env_clear();
        for (name, value) in environment() {
            command.env(name, value);
        }
        command.cwd("/");

        let pair = native_pty_system().openpty(size).map_err(failed)?;
        // Listening before it starts, so the first screen is not lost.
        let mut screen = pair.master.try_clone_reader().map_err(failed)?;
        let input = pair.master.take_writer().map_err(failed)?;
        let client = pair.slave.spawn_command(command).map_err(failed)?;
        drop(pair.slave);

        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let view = View {
            pty: pair.master,
            input: Arc::new(Mutex::new(input)),
            client,
        };
        self.views().insert(id, view);

        thread::spawn(move || {
            let mut bytes = vec![0; 64 * 1024];
            // macOS reports the end of a pty as an error.
            while let Ok(count @ 1..) = screen.read(&mut bytes) {
                if !on_output(bytes.get(..count).unwrap_or_default().to_vec()) {
                    break;
                }
            }
            on_end(id);
        });
        Ok(id)
    }

    fn write(&self, view: u32, text: &str) -> Result<(), String> {
        if text.len() > MAX_INPUT {
            return Err("This is too long to paste at once".to_owned());
        }
        // Gone means that the agent just ended.
        let Some(input) = self.views().get(&view).map(|view| view.input.clone()) else {
            return Ok(());
        };
        let mut input = input.lock().unwrap_or_else(PoisonError::into_inner);
        input
            .write_all(text.as_bytes())
            .and_then(|()| input.flush())
            .map_err(|error| format!("The terminal does not take input: {error}"))
    }

    /// For a page that is loaded anew and knows nothing of its old views.
    pub fn close_all(&self) {
        let open: Vec<u32> = self.views().keys().copied().collect();
        for view in open {
            self.close(view);
        }
    }

    fn close(&self, view: u32) {
        let Some(mut view) = self.views().remove(&view) else {
            return;
        };
        // Only the client that shows it. The agent belongs to the tmux server.
        if let Err(error) = view.client.kill() {
            eprintln!("A terminal's view had already ended: {error}");
        }
        // Collected, or it would stay behind as a zombie.
        thread::spawn(move || view.client.wait());
    }
}

fn size(columns: u16, rows: u16) -> PtySize {
    PtySize {
        cols: columns.clamp(2, MOST_CELLS),
        rows: rows.clamp(2, MOST_CELLS),
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn failed(error: impl Display) -> String {
    format!("The terminal could not be opened: {error}")
}

/// Sends an agent's screen to `output` until the view is closed. An empty
/// message says that the terminal is gone.
#[tauri::command(async)]
pub fn open_terminal(
    app: AppHandle,
    agent: String,
    columns: u16,
    rows: u16,
    output: Channel<InvokeResponseBody>,
) -> Result<u32, String> {
    let id = AgentId::read(&agent).ok_or("That is not an agent")?;
    let command = app.state::<Agents>().tmux(&app)?.attach(&id);
    let gone = output.clone();
    let of_app = app.clone();
    app.state::<Terminals>().open(
        command,
        size(columns, rows),
        move |bytes| output.send(InvokeResponseBody::Raw(bytes)).is_ok(),
        move |view| {
            // The window may be gone already.
            let _ = gone.send(InvokeResponseBody::Raw(Vec::new()));
            of_app.state::<Terminals>().close(view);
            of_app.state::<Agents>().look();
        },
    )
}

#[tauri::command(async)]
pub fn write_terminal(
    terminals: State<'_, Terminals>,
    view: u32,
    text: String,
) -> Result<(), String> {
    terminals.write(view, &text)
}

#[tauri::command(async)]
pub fn resize_terminal(
    terminals: State<'_, Terminals>,
    view: u32,
    columns: u16,
    rows: u16,
) -> Result<(), String> {
    match terminals.views().get(&view) {
        Some(view) => view
            .pty
            .resize(size(columns, rows))
            .map_err(|error| format!("The terminal keeps its size: {error}")),
        None => Ok(()),
    }
}

#[tauri::command(async)]
pub fn close_terminal(terminals: State<'_, Terminals>, view: u32) {
    terminals.close(view);
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Duration;

    use super::*;

    /// Opens a view of `sh` and returns what it draws and when it ends.
    fn open(terminals: &Terminals, script: &str) -> (u32, Receiver<Vec<u8>>, Receiver<u32>) {
        let (drawn, output) = channel();
        let (ended, end) = channel();
        let arguments = vec!["-c".into(), script.into()];
        let view = terminals.open(
            ("/bin/sh".into(), arguments),
            size(80, 24),
            move |bytes| drawn.send(bytes).is_ok(),
            move |view| ended.send(view).unwrap_or_default(),
        );
        (view.expect("it opens"), output, end)
    }

    /// Waits until this was drawn.
    fn expect(output: &Receiver<Vec<u8>>, wanted: &str) {
        let mut seen = String::new();
        while !seen.contains(wanted) {
            let bytes = output.recv_timeout(Duration::from_secs(5));
            let bytes = bytes.unwrap_or_else(|_| panic!("no {wanted:?} in {seen:?}"));
            seen.push_str(&String::from_utf8_lossy(&bytes));
        }
    }

    #[test]
    fn it_draws_takes_keys_and_changes_size() {
        let terminals = Terminals::default();
        let script = "stty size; read line; echo \"got $line\"; read line; stty size";
        let (view, output, end) = open(&terminals, script);
        expect(&output, "24 80");
        assert_eq!(terminals.write(view, "héy🚀\r"), Ok(()));
        expect(&output, "got héy🚀");
        let views = terminals.views();
        let pty = &views.get(&view).expect("it is open").pty;
        pty.resize(size(50, 11)).expect("it takes the size");
        drop(views);
        assert_eq!(terminals.write(view, "\r"), Ok(()));
        expect(&output, "11 50");
        assert_eq!(end.recv_timeout(Duration::from_secs(5)), Ok(view));
    }

    #[test]
    fn closing_one_leaves_the_others() {
        let terminals = Terminals::default();
        let (first, _output, first_end) = open(&terminals, "read line");
        let (second, output, second_end) = open(&terminals, "read line; echo still here");
        terminals.close(first);
        terminals.close(first);
        assert_eq!(first_end.recv_timeout(Duration::from_secs(5)), Ok(first));
        assert_eq!(terminals.write(first, "x"), Ok(()));
        assert_eq!(terminals.write(second, "\r"), Ok(()));
        expect(&output, "still here");
        terminals.close_all();
        assert!(terminals.views().is_empty());
        assert_eq!(second_end.recv_timeout(Duration::from_secs(5)), Ok(second));
    }

    #[test]
    fn a_terminal_that_takes_nothing_does_not_hold_up_the_others() {
        let terminals = Arc::new(Terminals::default());
        // Raw, or the system itself would drop what does not fit.
        let (stuck, output, _end) = open(&terminals, "stty raw; echo ready; sleep 20");
        expect(&output, "ready");
        let writer = terminals.clone();
        thread::spawn(move || writer.write(stuck, &"x".repeat(500_000)));
        thread::sleep(Duration::from_millis(200));
        let (view, output, _end) = open(&terminals, "read line; echo on time");
        assert_eq!(terminals.write(view, "\r"), Ok(()));
        expect(&output, "on time");
        terminals.close_all();
    }
}
