//! What an alert says. It can be read on a locked screen, so it never contains
//! a prompt, a command or a message.

use super::Alert;
use crate::sessions::event::Tool;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    pub title: String,
    pub body: String,
}

pub fn text(alerts: &[Alert]) -> Text {
    match alerts.first() {
        None => Text {
            title: String::new(),
            body: String::new(),
        },
        Some(single) if alerts.len() == 1 => Text {
            title: format!("{} needs you", tool_name(single.tool)),
            body: single_body(single),
        },
        Some(_) => Text {
            title: format!("{} agents need you", alerts.len()),
            body: multi_body(alerts),
        },
    }
}

fn tool_name(tool: Tool) -> &'static str {
    match tool {
        Tool::Claude => "Claude Code",
        Tool::Codex => "Codex",
    }
}

fn single_body(alert: &Alert) -> String {
    let mut parts = Vec::new();
    if let Some(reason) = &alert.reason {
        parts.push(reason.clone());
    }
    parts.push(alert.folder.clone());
    if let Some(branch) = &alert.branch {
        parts.push(branch.clone());
    }
    parts.join(" · ")
}

fn multi_body(alerts: &[Alert]) -> String {
    let mut folders = Vec::new();
    for alert in alerts {
        if !folders.iter().any(|f| f == &alert.folder) {
            folders.push(alert.folder.clone());
        }
    }
    folders.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alert(
        tool: Tool,
        reason: Option<&'static str>,
        folder: &'static str,
        branch: Option<&'static str>,
    ) -> Alert {
        Alert {
            session: String::new(),
            since: 0,
            tool,
            folder: folder.to_string(),
            branch: branch.map(str::to_string),
            reason: reason.map(str::to_string),
        }
    }

    #[test]
    fn one_agent_is_named_with_what_is_known() {
        let reason = Some("Needs permission");
        for (alert, title, body) in [
            (
                alert(Tool::Claude, reason, "shop", Some("main")),
                "Claude Code needs you",
                "Needs permission · shop · main",
            ),
            (
                alert(Tool::Codex, reason, "shop", None),
                "Codex needs you",
                "Needs permission · shop",
            ),
            (
                alert(Tool::Codex, None, "shop", None),
                "Codex needs you",
                "shop",
            ),
        ] {
            let text = text(&[alert]);
            assert_eq!((text.title.as_str(), text.body.as_str()), (title, body));
        }
    }

    #[test]
    fn several_agents_are_counted_and_each_folder_is_named_once() {
        let a = alert(Tool::Claude, None, "shop", None);
        let b = alert(Tool::Codex, None, "blog", None);
        let c = alert(Tool::Codex, None, "shop", None);
        let two = text(&[a.clone(), b.clone()]);
        assert_eq!(two.title, "2 agents need you");
        let three = text(&[a, b, c]);
        assert_eq!(three.title, "3 agents need you");
        assert_eq!(three.body, "shop, blog");
    }

    #[test]
    fn no_alerts_gives_empty_texts() {
        let t = text(&[]);
        assert_eq!(t.title, "");
        assert_eq!(t.body, "");
    }
}
