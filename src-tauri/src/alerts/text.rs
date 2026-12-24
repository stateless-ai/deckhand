//! What an alert says. It can be read on a locked screen, so it never contains
//! a prompt, a command or a message.

use super::{Alert, Kind};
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
            title: format!("{}{}", tool_name(single.tool), kind_suffix(single)),
            body: single_body(single),
        },
        Some(_) => Text {
            title: multi_title(alerts),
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

fn kind_suffix(alert: &Alert) -> &'static str {
    match alert.kind {
        Kind::NeedsYou if alert.is_reminder => " still needs you",
        Kind::NeedsYou => " needs you",
        Kind::Finished => " is done",
        Kind::Failed => " stopped",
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

fn count_kind(alerts: &[Alert], kind: Kind) -> u64 {
    alerts.iter().filter(|a| a.kind == kind).count() as u64
}

fn multi_title(alerts: &[Alert]) -> String {
    let entries: [(u64, &str, &str); 3] = [
        (count_kind(alerts, Kind::NeedsYou), "needs you", "need you"),
        (count_kind(alerts, Kind::Finished), "is done", "are done"),
        (count_kind(alerts, Kind::Failed), "stopped", "stopped"),
    ];
    let mut parts = Vec::new();
    for (count, one, many) in entries {
        if count == 0 {
            continue;
        }
        let word = if count == 1 { one } else { many };
        if parts.is_empty() {
            let agents = if count == 1 { "agent" } else { "agents" };
            parts.push(format!("{count} {agents} {word}"));
        } else {
            parts.push(format!("{count} {word}"));
        }
    }
    parts.join(", ")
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
        kind: Kind,
        reason: Option<&'static str>,
        folder: &'static str,
        branch: Option<&'static str>,
    ) -> Alert {
        Alert {
            session: String::new(),
            since: 0,
            kind,
            is_reminder: false,
            tool,
            folder: folder.to_string(),
            branch: branch.map(str::to_string),
            reason: reason.map(str::to_string),
        }
    }

    #[test]
    fn title_single_needs_you() {
        let t = text(&[alert(Tool::Claude, Kind::NeedsYou, None, "shop", None)]);
        assert_eq!(t.title, "Claude Code needs you");
    }

    #[test]
    fn title_single_finished() {
        let t = text(&[alert(Tool::Codex, Kind::Finished, None, "shop", None)]);
        assert_eq!(t.title, "Codex is done");
    }

    #[test]
    fn title_single_failed() {
        let t = text(&[alert(Tool::Claude, Kind::Failed, None, "shop", None)]);
        assert_eq!(t.title, "Claude Code stopped");
    }

    #[test]
    fn title_three_needs_you() {
        let a = alert(Tool::Claude, Kind::NeedsYou, None, "shop", None);
        let b = alert(Tool::Codex, Kind::NeedsYou, None, "blog", None);
        let c = alert(Tool::Codex, Kind::NeedsYou, None, "docs", None);
        assert_eq!(text(&[a, b, c]).title, "3 agents need you");
    }

    #[test]
    fn title_two_finished() {
        let a = alert(Tool::Claude, Kind::Finished, None, "shop", None);
        let b = alert(Tool::Codex, Kind::Finished, None, "blog", None);
        assert_eq!(text(&[a, b]).title, "2 agents are done");
    }

    #[test]
    fn title_two_failed() {
        let a = alert(Tool::Claude, Kind::Failed, None, "shop", None);
        let b = alert(Tool::Codex, Kind::Failed, None, "blog", None);
        assert_eq!(text(&[a, b]).title, "2 agents stopped");
    }

    #[test]
    fn title_one_needs_you_one_finished() {
        let a = alert(Tool::Claude, Kind::NeedsYou, None, "shop", None);
        let b = alert(Tool::Codex, Kind::Finished, None, "blog", None);
        assert_eq!(text(&[a, b]).title, "1 agent needs you, 1 is done");
    }

    #[test]
    fn title_two_needs_you_one_finished_one_failed() {
        let a = alert(Tool::Claude, Kind::NeedsYou, None, "shop", None);
        let b = alert(Tool::Claude, Kind::NeedsYou, None, "shop", None);
        let c = alert(Tool::Codex, Kind::Finished, None, "blog", None);
        let d = alert(Tool::Codex, Kind::Failed, None, "docs", None);
        assert_eq!(
            text(&[a, b, c, d]).title,
            "2 agents need you, 1 is done, 1 stopped"
        );
    }

    #[test]
    fn title_kinds_are_ordered_not_input_order() {
        let a = alert(Tool::Claude, Kind::Finished, None, "shop", None);
        let b = alert(Tool::Codex, Kind::NeedsYou, None, "blog", None);
        let c = alert(Tool::Codex, Kind::NeedsYou, None, "docs", None);
        assert_eq!(text(&[a, b, c]).title, "2 agents need you, 1 is done");
    }

    #[test]
    fn body_reason_folder_branch() {
        let t = text(&[alert(
            Tool::Claude,
            Kind::NeedsYou,
            Some("Needs permission"),
            "shop",
            Some("main"),
        )]);
        assert_eq!(t.body, "Needs permission · shop · main");
    }

    #[test]
    fn body_reason_folder() {
        let t = text(&[alert(
            Tool::Claude,
            Kind::NeedsYou,
            Some("Needs permission"),
            "shop",
            None,
        )]);
        assert_eq!(t.body, "Needs permission · shop");
    }

    #[test]
    fn body_folder_only() {
        let t = text(&[alert(Tool::Codex, Kind::Finished, None, "shop", None)]);
        assert_eq!(t.body, "shop");
    }

    #[test]
    fn body_folders_in_order_without_repeats() {
        let a = alert(Tool::Claude, Kind::NeedsYou, None, "shop", None);
        let b = alert(Tool::Codex, Kind::Finished, None, "blog", None);
        let c = alert(Tool::Codex, Kind::Failed, None, "shop", None);
        assert_eq!(text(&[a, b, c]).body, "shop, blog");
    }

    #[test]
    fn no_alerts_gives_empty_texts() {
        let t = text(&[]);
        assert_eq!(t.title, "");
        assert_eq!(t.body, "");
    }
}
