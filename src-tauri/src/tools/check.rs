//! What Deckhand works with, whether it is there, and what to type when it is
//! not.

use std::process::Command;

use serde::Serialize;

use super::install::Installable;
use super::{Late, SHELL_LIMIT, Tools, run, user_shell};
use crate::github::ask::Trouble;
use crate::settings::AgentName;

/// Older ones do not know one of the events Deckhand asks for, and say so each
/// time a session starts.
const CLAUDE: [u32; 3] = [2, 1, 335];

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    id: Id,
    is_found: bool,
    about: Option<String>,
    note: Option<String>,
    command: Option<&'static str>,
    /// Missing, and Deckhand can install it.
    can_install: bool,
}

impl Installed {
    /// It is missing, and this is how to install it.
    pub fn can_be_installed_as(&self, what: Installable) -> bool {
        let id = match what {
            Installable::Claude => Id::Agent(AgentName::Claude),
            Installable::ClaudeDesktop => Id::Agent(AgentName::ClaudeDesktop),
            Installable::Codex => Id::Agent(AgentName::Codex),
            Installable::CodexDesktop => Id::Agent(AgentName::CodexDesktop),
            Installable::Tmux => Id::Tool("tmux"),
            Installable::Gh => Id::Tool("gh"),
        };
        self.can_install && self.id == id
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
enum Id {
    Agent(AgentName),
    Tool(&'static str),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Versions {
    claude: Option<String>,
    codex: Option<String>,
}

/// Asks the agents in the user's shell, because they can be aliases there.
pub fn versions(tools: &Tools) -> Versions {
    if !tools.has_claude && !tools.has_codex {
        return Versions::default();
    }
    let mut command = Command::new(user_shell());
    command.args([
        "-ilc",
        "echo; echo \"deckhand:claude=$(claude --version </dev/null 2>/dev/null)\"; \
         echo \"deckhand:codex=$(codex --version </dev/null 2>/dev/null)\"",
    ]);
    match run(command, &[], SHELL_LIMIT, Late::Stop) {
        Ok(answer) => read_versions(&String::from_utf8_lossy(&answer.stdout)),
        Err(error) => {
            eprintln!("The agents did not say their versions: {error}");
            Versions::default()
        }
    }
}

fn read_versions(answer: &str) -> Versions {
    let of = |mark: &str| {
        let said = answer.lines().find_map(|line| line.strip_prefix(mark))?;
        let is_version = |word: &&str| numbers(word).is_some();
        said.split_whitespace().find(is_version).map(str::to_owned)
    };
    Versions {
        claude: of("deckhand:claude="),
        codex: of("deckhand:codex="),
    }
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.').map(|part| {
        let digits = part.split(|letter: char| !letter.is_ascii_digit()).next();
        digits.and_then(|digits| digits.parse().ok())
    });
    Some([parts.next()??, parts.next()??, parts.next()??])
}

/// `account` is None without `gh`.
pub fn list(
    tools: &Tools,
    agents: &[AgentName],
    versions: &Versions,
    account: Option<Result<String, Trouble>>,
) -> Vec<Installed> {
    let can_install = tools.brew.is_some();
    let version = |version: &Option<String>| version.as_ref().map(|it| format!("Version {it}"));
    // The usual way to install the others.
    let brewed = |note: &str| {
        Some(if can_install {
            note.to_owned()
        } else {
            format!("{note}. The command needs Homebrew, from brew.sh")
        })
    };
    let path = |path: &Option<std::path::PathBuf>| {
        path.as_ref()
            .map(|path| path.to_string_lossy().into_owned())
    };

    let is_old = versions
        .claude
        .as_deref()
        .and_then(numbers)
        .is_some_and(|version| version < CLAUDE);
    let (note, command) = match (tools.has_claude, is_old) {
        (false, _) => (
            Some("Without it there are no sessions to show"),
            Some("curl -fsSL https://claude.ai/install.sh | bash"),
        ),
        (true, true) => (
            Some("This version warns about Deckhand when a session starts. A newer one does not"),
            Some("claude update"),
        ),
        (true, false) => (None, None),
    };
    let claude = Installed {
        id: Id::Agent(AgentName::Claude),
        is_found: tools.has_claude,
        about: version(&versions.claude),
        note: note.map(str::to_owned),
        command,
        can_install: can_install && !tools.has_claude,
    };

    let no_tmux = tools.tmux.is_none();
    let tmux = Installed {
        id: Id::Tool("tmux"),
        is_found: !no_tmux,
        about: path(&tools.tmux),
        note: brewed("Without it no agent can start in Deckhand").filter(|_| no_tmux),
        command: no_tmux.then_some("brew install tmux"),
        can_install: can_install && no_tmux,
    };

    let no_git = tools.git.is_none();
    let git = Installed {
        id: Id::Tool("git"),
        is_found: !no_git,
        about: path(&tools.git),
        note: no_git.then(|| "Without it cards show no branch and no unsaved work".to_owned()),
        command: no_git.then_some("xcode-select --install"),
        // Apple's own window does that.
        can_install: false,
    };

    let (about, note, command) = match account {
        None => (
            None,
            brewed("Without it there are no pull requests and issues, and My work is empty"),
            Some("brew install gh"),
        ),
        Some(Ok(account)) => (Some(format!("Signed in as {account}")), None, None),
        Some(Err(Trouble::SignedOut)) => (
            path(&tools.gh),
            Some("Nobody is signed in yet".to_owned()),
            Some("gh auth login"),
        ),
        Some(Err(_)) => (
            path(&tools.gh),
            Some("GitHub does not answer right now".to_owned()),
            None,
        ),
    };
    let gh = Installed {
        id: Id::Tool("gh"),
        is_found: tools.gh.is_some(),
        about,
        note,
        command,
        can_install: can_install && tools.gh.is_none(),
    };

    let no_codex = !tools.has_codex;
    let codex = Installed {
        id: Id::Agent(AgentName::Codex),
        is_found: !no_codex,
        about: version(&versions.codex),
        note: brewed("You only need it if you use Codex").filter(|_| no_codex),
        command: no_codex.then_some("brew install --cask codex"),
        can_install: can_install && no_codex,
    };
    let desktop = |name, page| {
        let is_found = agents.contains(&name);
        let note = "You only need it if you want sessions in the desktop app";
        Installed {
            id: Id::Agent(name),
            is_found,
            about: None,
            note: (!is_found).then(|| note.to_owned()),
            command: (!is_found).then_some(page),
            can_install: can_install && !is_found,
        }
    };
    vec![
        claude,
        desktop(AgentName::ClaudeDesktop, "open https://claude.com/download"),
        codex,
        desktop(AgentName::CodexDesktop, "open https://chatgpt.com/download"),
        tmux,
        git,
        gh,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn versions(claude: &str) -> Versions {
        read_versions(&format!(
            "Welcome!\n\ndeckhand:claude={claude}\ndeckhand:codex=codex-cli 0.150.0-beta.1\n"
        ))
    }

    fn all() -> Tools {
        Tools {
            git: Some("/usr/bin/git".into()),
            gh: Some("/b/gh".into()),
            tmux: Some("/b/tmux".into()),
            has_claude: true,
            has_codex: true,
            brew: Some("/b/brew".into()),
            path: None,
        }
    }

    fn is_desktop(tool: &Installed) -> bool {
        [AgentName::ClaudeDesktop, AgentName::CodexDesktop]
            .map(Id::Agent)
            .contains(&tool.id)
    }

    #[test]
    fn it_reads_versions_among_other_words() {
        let found = versions("2.1.358 (Claude Code)");
        assert_eq!(found.claude.as_deref(), Some("2.1.358"));
        assert_eq!(found.codex.as_deref(), Some("0.150.0-beta.1"));
        assert_eq!(versions("").claude, None);
        assert_eq!(read_versions("nothing"), Versions::default());
    }

    #[test]
    fn all_is_well_when_everything_is_there() {
        let list = list(
            &all(),
            &AgentName::ALL,
            &versions("2.1.335"),
            Some(Ok("sam".into())),
        );
        assert_eq!(list.len(), 7);
        for tool in &list {
            assert!(tool.is_found && tool.note.is_none() && tool.command.is_none());
            // Only the desktop apps do not say more.
            assert_eq!(tool.about.is_none(), is_desktop(tool), "{tool:?}");
        }
        assert_eq!(list[6].about.as_deref(), Some("Signed in as sam"));
    }

    #[test]
    fn it_says_what_is_missing_and_what_to_type() {
        let none = list(&Tools::default(), &[], &Versions::default(), None);
        for tool in &none {
            assert!(!tool.is_found && tool.about.is_none());
            assert!(
                tool.note.is_some() && tool.command.is_some() && !tool.can_install,
                "{tool:?}"
            );
        }
        let needs_brew = |tool: &Installed| tool.note.as_ref().unwrap().contains("brew.sh");
        assert_eq!(
            none.iter().map(needs_brew).collect::<Vec<_>>(),
            [false, false, true, false, true, false, true]
        );

        let brew = Tools {
            brew: Some("/b/brew".into()),
            ..Tools::default()
        };
        let can: Vec<bool> = list(&brew, &[], &Versions::default(), None)
            .iter()
            .map(|tool| tool.can_install)
            .collect();
        assert_eq!(can, [true, true, true, true, true, false, true]);

        let old = list(
            &all(),
            &AgentName::ALL,
            &versions("2.1.99"),
            Some(Err(Trouble::SignedOut)),
        );
        assert_eq!(old[0].command, Some("claude update"));
        assert_eq!(old[6].command, Some("gh auth login"));
        let offline = list(
            &all(),
            &AgentName::ALL,
            &versions("3.0.0"),
            Some(Err(Trouble::Offline)),
        );
        assert_eq!(offline[0].note, None);
        assert_eq!(
            (offline[6].command, offline[6].note.is_some()),
            (None, true)
        );
    }
}
