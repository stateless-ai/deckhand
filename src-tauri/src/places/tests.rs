use super::*;

/// Processes from the agent up, by their programs.
fn found(paths: &[&str]) -> Option<Host> {
    let above: Vec<Above> = (100..)
        .zip(paths)
        .map(|(pid, path)| Above {
            pid,
            path: PathBuf::from(path),
        })
        .collect();
    host(&above, |bundle| {
        let name = bundle.file_name()?.to_str()?;
        match name {
            "claude.app" => None,
            "Ghostty.app" => Some(Known::Ghostty),
            "Terminal.app" => Some(Known::Terminal),
            "iTerm.app" => Some(Known::Iterm),
            "Visual Studio Code.app" => Some(Known::VsCode),
            "Claude.app" => Some(Known::Claude),
            _ => Some(Known::Other),
        }
    })
}

fn place(paths: &[&str]) -> Option<(Kind, String)> {
    let place = found(paths)?.place();
    Some((place.kind, place.app))
}

const GHOSTTY: &str = "/Applications/Ghostty.app/Contents/MacOS/ghostty";
const LOGIN: &str = "/usr/bin/login";

#[test]
fn it_finds_the_app_around_a_session() {
    for (paths, kind, app) in [
        (&["/bin/zsh", LOGIN, GHOSTTY][..], Kind::Terminal, "Ghostty"),
        (
            &[
                "/bin/zsh",
                LOGIN,
                "/System/Applications/Utilities/Terminal.app/Contents/MacOS/Terminal",
            ],
            Kind::Terminal,
            "Terminal",
        ),
        (
            &[
                "/bin/zsh",
                "/Applications/Visual Studio Code.app/Contents/Frameworks/Code Helper.app/Contents/MacOS/Code Helper",
                "/Applications/Visual Studio Code.app/Contents/MacOS/Electron",
            ],
            Kind::Editor,
            "VS Code",
        ),
        (
            &[
                "/Applications/Claude.app/Contents/Helpers/disclaimer",
                "/Applications/Claude.app/Contents/MacOS/Claude",
            ],
            Kind::Claude,
            "Claude",
        ),
        (
            &[
                "/bin/zsh",
                LOGIN,
                "/Applications/iTerm.app/Contents/MacOS/iTerm2",
            ],
            Kind::Terminal,
            "iTerm",
        ),
    ] {
        assert_eq!(place(paths), Some((kind, app.to_owned())), "{paths:?}");
    }
}

#[test]
fn what_only_started_the_agent_is_not_the_place() {
    let python = "/Library/Frameworks/Python.framework/Resources/Python.app/Contents/MacOS/Python";
    let claude = "/Users/me/.local/share/claude/claude.app/Contents/MacOS/claude";
    let inside = [python, claude, "/bin/zsh", LOGIN, GHOSTTY];
    assert_eq!(place(&inside), Some((Kind::Terminal, "Ghostty".into())));
    // Ghostty opened from a terminal stays the one that shows it.
    let nested = [
        GHOSTTY,
        "/bin/zsh",
        "/Applications/iTerm.app/Contents/MacOS/iTerm2",
    ];
    assert_eq!(place(&nested), Some((Kind::Terminal, "Ghostty".into())));
    assert_eq!(found(&[claude]), None);
}

#[test]
fn tmux_is_found_before_what_started_it() {
    let paths = ["/bin/zsh", "/opt/homebrew/bin/tmux", "/bin/zsh", GHOSTTY];
    assert_eq!(found(&paths), Some(Host::Tmux(101)));
    assert_eq!(place(&paths), Some((Kind::Terminal, "tmux".into())));
}

#[test]
fn a_terminal_that_deckhand_opened_is_not_deckhand() {
    let paths = [
        "/bin/zsh",
        "/Applications/kitty.app/Contents/MacOS/kitty",
        "/Applications/Deckhand.app/Contents/MacOS/deckhand",
    ];
    let pids = [1000, 1001, std::process::id()];
    let above: Vec<Above> = pids
        .into_iter()
        .zip(paths)
        .map(|(pid, path)| Above {
            pid,
            path: path.into(),
        })
        .collect();
    let found = host(&above, |_| Some(Known::Other)).expect("an app");
    assert_eq!(found.place().app, "kitty");
}

#[test]
fn some_run_in_no_app() {
    assert_eq!(found(&["/bin/zsh", "/usr/sbin/sshd"]), None);
    assert_eq!(found(&[]), None);
}

#[test]
fn iterm_is_found_by_the_helper_it_runs_shells_in() {
    let server = "/Users/me/Library/Application Support/iTerm2/iTermServer-3.7.10";
    let expected = Some((Kind::Terminal, "iTerm".to_owned()));
    assert_eq!(place(&["/bin/zsh", LOGIN, server]), expected);
}
