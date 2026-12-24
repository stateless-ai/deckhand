//! Finding the user's tools, and running them with a time limit.

pub mod check;

use std::ffi::OsString;
use std::fmt;
use std::io::{self, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

/// Starting up a shell with many plugins can take seconds.
const SHELL_LIMIT: Duration = Duration::from_secs(10);

/// More than this is not an answer Deckhand asked for.
const MAX_OUTPUT: u64 = 16 * 1024 * 1024;

#[derive(Clone, Debug, Default)]
pub struct Tools {
    pub git: Option<PathBuf>,
    pub gh: Option<PathBuf>,
    pub tmux: Option<PathBuf>,
    /// Whether the user's shell knows them, also as an alias or a function.
    pub has_claude: bool,
    pub has_codex: bool,
    /// Homebrew, which installs the others.
    pub has_brew: bool,
    /// The user's own `PATH`, for tools that start other tools.
    pub path: Option<OsString>,
}

/// Every line but the paths starts with a mark, so greetings are not mistaken.
const QUESTIONS: &str = "echo; command -v git; command -v gh; command -v tmux; \
     command -v claude >/dev/null && echo deckhand:claude; \
     command -v codex >/dev/null && echo deckhand:codex; \
     command -v brew >/dev/null && echo deckhand:brew; \
     echo \"deckhand:path=$PATH\"";

#[derive(Debug)]
pub enum Failure {
    TooSlow,
    TooMuch,
    Io(io::Error),
}

impl fmt::Display for Failure {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooSlow => write!(to, "it took too long"),
            Self::TooMuch => write!(to, "it answered too much"),
            Self::Io(error) => error.fmt(to),
        }
    }
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Debug)]
pub struct Answer {
    /// None when it was stopped from outside.
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// What happens to a program that takes too long.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Late {
    Stop,
    /// `gh` may be renewing its sign-in, and stopping that can lose it.
    Leave,
}

/// Asks the user's shell where the tools are, because an app opened from
/// Finder does not get the user's PATH.
pub fn find() -> Tools {
    let answer = ask_shell(&user_shell()).unwrap_or_else(|error| {
        eprintln!("The shell did not say where the tools are: {error}");
        String::new()
    });
    let git = pick(&answer, "git").filter(|path| is_real_git(path));
    let said = |mark: &str| answer.lines().any(|line| line.trim() == mark);
    let path = answer
        .lines()
        .rev()
        .find_map(|line| line.trim().strip_prefix("deckhand:path="));
    Tools {
        git,
        gh: pick(&answer, "gh"),
        tmux: pick(&answer, "tmux"),
        has_claude: said("deckhand:claude"),
        has_codex: said("deckhand:codex"),
        has_brew: said("deckhand:brew"),
        path: path.filter(|path| !path.is_empty()).map(Into::into),
    }
}

/// The shell the user works in.
pub fn user_shell() -> OsString {
    std::env::var_os("SHELL")
        .filter(|shell| !shell.is_empty())
        .unwrap_or_else(|| "/bin/zsh".into())
}

fn ask_shell(shell: &std::ffi::OsStr) -> Result<String, Failure> {
    let mut command = Command::new(shell);
    command.args(["-ilc", QUESTIONS]);
    let answer = run(command, &[], SHELL_LIMIT, Late::Stop)?;
    Ok(String::from_utf8_lossy(&answer.stdout).into_owned())
}

/// The tool's path from what the shell printed, which may hold greetings and
/// aliases too. Otherwise the first usual place that has it.
fn pick(answer: &str, name: &str) -> Option<PathBuf> {
    let said = answer.lines().map(str::trim).map(PathBuf::from);
    let usual = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"];
    said.filter(|path| path.is_absolute() && path.ends_with(name))
        .chain(usual.map(|folder| Path::new(folder).join(name)))
        .find(|path| is_program(path))
}

fn is_program(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|found| found.is_file() && found.permissions().mode() & 0o111 != 0)
}

/// Without Apple's command line tools, `/usr/bin/git` only opens a window that
/// offers to install them.
fn is_real_git(path: &Path) -> bool {
    if path != Path::new("/usr/bin/git") {
        return true;
    }
    let mut command = Command::new("/usr/bin/xcode-select");
    command.arg("-p");
    run(command, &[], SHELL_LIMIT, Late::Stop).is_ok_and(|answer| answer.code == Some(0))
}

/// Runs a program to its end and returns what it printed.
pub fn run(
    mut command: Command,
    input: &[u8],
    limit: Duration,
    late: Late,
) -> Result<Answer, Failure> {
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // A session of its own: it cannot ask anything in a terminal Deckhand was
    // started from, and whatever it starts can be stopped with it.
    // SAFETY: setsid is safe to call between fork and exec, and touches no memory.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = command.spawn()?;
    let missing = || io::Error::other("no pipe");
    let mut stdin = child.stdin.take().ok_or_else(missing)?;
    let stdout = child.stdout.take().ok_or_else(missing)?;
    let stderr = child.stderr.take().ok_or_else(missing)?;
    let input = input.to_owned();
    let (done, answer) = channel();
    thread::spawn(move || {
        let read = thread::scope(|scope| {
            scope.spawn(|| {
                // A program that does not read its input says why itself.
                let _ = stdin.write_all(&input);
                drop(stdin);
            });
            let errors = scope.spawn(|| read_all(stderr));
            let output = read_all(stdout);
            let errors = errors.join().unwrap_or(Err(Failure::TooMuch));
            Ok::<_, Failure>((output?, errors?))
        });
        // Nobody waits any more after the time limit.
        let _ = done.send(read);
    });
    let Ok(read) = answer.recv_timeout(limit) else {
        end_late(child, late);
        return Err(Failure::TooSlow);
    };
    if read.is_err() {
        stop(&mut child);
    }
    let code = child.wait()?.code();
    let (stdout, stderr) = read?;
    Ok(Answer {
        code,
        stdout,
        stderr,
    })
}

/// Closes the pipe at the end, so a program that says too much stops.
fn read_all(from: impl Read) -> Result<Vec<u8>, Failure> {
    let mut all = Vec::new();
    let size = from.take(MAX_OUTPUT + 1).read_to_end(&mut all)?;
    if u64::try_from(size).is_ok_and(|size| size <= MAX_OUTPUT) {
        Ok(all)
    } else {
        Err(Failure::TooMuch)
    }
}

fn end_late(mut child: Child, late: Late) {
    if late == Late::Stop {
        stop(&mut child);
    }
    // Collected when it ends, or it would stay behind as a zombie.
    thread::spawn(move || child.wait());
}

/// Stops the program and everything it started.
fn stop(child: &mut Child) {
    if let Ok(group) = libc::pid_t::try_from(child.id()) {
        // SAFETY: a plain system call. The child was not waited for yet, so its
        // number still belongs to it, and it leads a group of its own.
        unsafe { libc::kill(-group, libc::SIGKILL) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn shell(script: &str) -> Command {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        command
    }

    const LONG: Duration = Duration::from_secs(20);
    const SHORT: Duration = Duration::from_millis(200);

    #[test]
    fn it_returns_everything_a_program_says() {
        let command = shell("cat; echo problem >&2; exit 3");
        let input = vec![b'x'; 300_000];
        let answer = run(command, &input, LONG, Late::Stop).expect("it runs");
        assert_eq!(answer.code, Some(3));
        assert_eq!(answer.stdout, input);
        assert_eq!(answer.stderr, b"problem\n");
        // Nobody reads the input here.
        assert!(run(shell("exit 0"), &input, LONG, Late::Stop).is_ok());
    }

    #[test]
    fn a_missing_program_is_an_error() {
        let result = run(Command::new("/no/such/tool"), &[], LONG, Late::Stop);
        assert!(matches!(result, Err(Failure::Io(_))));
    }

    #[test]
    fn a_slow_program_is_stopped_with_what_it_started() {
        let file = std::env::temp_dir().join(format!("dt-{}-late", std::process::id()));
        let mut command = shell("(sleep 1; echo late > \"$FILE\") & sleep 30");
        command.env("FILE", &file);
        let began = Instant::now();
        let result = run(command, &[], SHORT, Late::Stop);
        assert!(matches!(result, Err(Failure::TooSlow)));
        assert!(began.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(1300));
        assert!(!file.exists());
    }

    #[test]
    fn a_program_that_must_not_be_stopped_goes_on() {
        let file = std::env::temp_dir().join(format!("dt-{}-left", std::process::id()));
        let mut command = shell("sleep 0.6; echo done > \"$FILE\"");
        command.env("FILE", &file);
        let result = run(command, &[], SHORT, Late::Leave);
        assert!(matches!(result, Err(Failure::TooSlow)));
        thread::sleep(Duration::from_millis(1500));
        assert!(file.exists());
        std::fs::remove_file(file).expect("removed");
    }

    #[test]
    fn endless_output_is_cut_off() {
        let result = run(shell("yes"), &[], LONG, Late::Stop);
        assert!(matches!(result, Err(Failure::TooMuch)));
    }

    #[test]
    fn it_finds_a_tool_among_greetings_and_aliases() {
        let noisy = "Welcome!\nalias sh='sh -x'\n/no/such/sh\n/bin/sh\n";
        assert_eq!(pick(noisy, "sh"), Some("/bin/sh".into()));
        assert_eq!(pick("bin/sh\n/etc/hosts\n", "no-such-tool"), None);
        // Said nothing, but it is in a usual place.
        assert_eq!(pick("", "env"), Some("/usr/bin/env".into()));
        let tools = find();
        assert!(tools.git.is_some());
        assert!(tools.path.is_some_and(|path| !path.is_empty()));
    }
}
