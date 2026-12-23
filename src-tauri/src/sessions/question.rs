//! Does an agent's last message end by asking the user something?

/// Openings that ask for a choice or approval, even without a question mark.
const OPENINGS: &[&str] = &[
    "should i",
    "shall i",
    "would you like",
    "do you want",
    "want me to",
    "which one",
    "which option",
    "please confirm",
    "please choose",
    "please pick",
    "let me know which",
    "let me know if you want",
    "let me know if you'd like",
    "ready to proceed",
];

/// Whether an agent's last message ends by asking the user something. Only the
/// last paragraph counts, and code never does.
pub fn ends_on_question(message: &str) -> bool {
    let paragraph = without_inline_code(&last_paragraph(message));
    let closers = |c: char| c.is_whitespace() || "*_\"')]”’".contains(c);
    let text = paragraph.trim_end_matches(closers);
    if text.ends_with(['?', '？']) {
        let is_link = text
            .split_whitespace()
            .next_back()
            .is_some_and(|word| word.contains("://"));
        return !is_link;
    }
    let openers = |c: char| c.is_whitespace() || "*_#>-".contains(c);
    let text = text.trim_start_matches(openers).to_ascii_lowercase();
    OPENINGS.iter().any(|opening| {
        text.strip_prefix(opening)
            .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
    })
}

/// The last paragraph outside fenced code blocks.
fn last_paragraph(message: &str) -> String {
    let mut in_code = false;
    let mut paragraph = String::new();
    let mut ended = false;
    for line in message.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
            ended = true;
        } else if in_code {
        } else if line.trim().is_empty() {
            ended = true;
        } else {
            if ended {
                paragraph.clear();
                ended = false;
            }
            paragraph.push_str(line);
            paragraph.push('\n');
        }
    }
    paragraph
}

/// Removes text between pairs of backticks. A lone backtick stays.
fn without_inline_code(text: &str) -> String {
    let mut kept = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('`') {
        let Some((_, after_code)) = after.split_once('`') else {
            break;
        };
        kept.push_str(before);
        rest = after_code;
    }
    kept.push_str(rest);
    kept
}

#[cfg(test)]
mod tests {
    use super::ends_on_question;

    #[test]
    fn questions() {
        for message in [
            "Which database do you prefer?",
            "Done with part one.\n\nShould I continue with part two?",
            "**Shall I go on?**",
            "Ready (or wait?)",
            "Would you like me to push it.",
            "Please confirm the new name",
            "- Do you want tests too",
            "続けますか？",
            "Here is the code:\n```\nlet a = 1;\n```\nIs that fine?",
            "Two ways:\n\n- fast\n- safe\n\nWhich one",
            "Is `a` right?",
            "A lone ` here, fine?",
        ] {
            assert!(ends_on_question(message), "{message:?}");
        }
    }

    #[test]
    fn false_alarms() {
        for message in [
            "",
            "   ",
            "All done.",
            "Why did it fail? The cache was cold. I fixed it.",
            "Should I use a cache? I decided yes.\n\nThe cache is in place.",
            "I added this:\n```\nis_ready?\n```",
            "Should I explain?\n\nNo:\n```\nis_ready?\n```\nDone.",
            "The method is `empty?`",
            "See https://example.com/search?",
            "Should indent the block",
            "```\nWhat now?",
            "Shall Iterate over it",
        ] {
            assert!(!ends_on_question(message), "{message:?}");
        }
    }
}
