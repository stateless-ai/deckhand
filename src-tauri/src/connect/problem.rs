//! Why Claude Code or Codex could not be connected.

use std::io;

#[derive(Debug)]
pub enum Problem {
    NotJson {
        line: usize,
        column: usize,
    },
    OddSettings,
    LinkToNothing,
    HooksOff,
    HooksOffByCompany,
    /// The path to the reporter is not readable text.
    OddPath,
    NoReporter(io::Error),
    KeepsChanging,
    Settings(io::Error),
    /// Nothing was saved, for this reason.
    Unusable(String),
}

impl Problem {
    /// Ends the sentence "Real sessions cannot be shown: …" in the window.
    /// `file` is the settings file, as the user knows it.
    pub fn text(&self, file: &str) -> String {
        match self {
            Self::NotJson { line, column } => {
                format!("{file} is not valid JSON, see line {line}, column {column}")
            }
            Self::OddSettings => format!("the hooks in {file} are not written the usual way"),
            Self::LinkToNothing => format!("{file} is a link to a file that does not exist"),
            Self::HooksOff => format!("hooks are switched off in {file}"),
            Self::HooksOffByCompany => {
                "your organization's Claude Code settings switch hooks off".to_owned()
            }
            Self::OddPath => "the path to your home folder is not readable text".to_owned(),
            Self::NoReporter(error) => {
                format!("a part of the app could not be put in place ({error})")
            }
            Self::KeepsChanging => format!("{file} kept changing while it was being edited"),
            Self::Settings(error) => format!("{file} could not be changed ({error})"),
            Self::Unusable(why) => why.clone(),
        }
    }
}
