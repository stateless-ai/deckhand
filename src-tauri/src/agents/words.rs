//! The branch name and the prompt that are suggested for an issue or a pull request.

/// What a prompt template can name.
pub struct Work<'a> {
    pub url: &'a str,
    pub number: u32,
    pub title: &'a str,
    pub branch: &'a str,
}

/// The branch name suggested for an issue or a pull request.
pub fn branch_name(pattern: &str, number: u32, title: &str) -> String {
    let start = pattern.replace("<number>", &number.to_string());
    let short = short_title(title);
    if short.is_empty() {
        return start;
    }
    if start.is_empty() {
        return short;
    }
    if start.ends_with(['-', '_', '/']) {
        format!("{start}{short}")
    } else {
        format!("{start}-{short}")
    }
}

/// A short, dashed, lower-case form of a title, at most 40 characters.
fn short_title(title: &str) -> String {
    let mut kept: Vec<char> = Vec::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            kept.push(c.to_ascii_lowercase());
        } else if !kept.is_empty() && kept.last() != Some(&'-') {
            kept.push('-');
        }
    }
    while kept.first() == Some(&'-') {
        kept.remove(0);
    }
    while kept.last() == Some(&'-') {
        kept.pop();
    }

    let mut out: Vec<char> = Vec::new();
    for (index, word) in kept.split(|&c| c == '-').enumerate() {
        let word_len = word.len();
        if index == 0 {
            out.extend(word.iter().take(40).copied());
        } else if out.len() + 1 + word_len <= 40 {
            out.push('-');
            out.extend(word.iter().copied());
        } else {
            break;
        }
    }
    out.into_iter().collect()
}

/// The template with what it names. Goes through it once, so a title that
/// holds `{url}` stays as it is.
pub fn fill(template: &str, work: &Work) -> String {
    let number = work.number.to_string();
    let known = [
        ("{url}", work.url),
        ("{number}", &number),
        ("{title}", work.title),
        ("{branch}", work.branch),
    ];
    let mut filled = String::new();
    let mut rest = template;
    while let Some(at) = rest.find('{') {
        let (before, from) = rest.split_at(at);
        filled.push_str(before);
        let found = known
            .iter()
            .find_map(|(name, value)| Some((value, from.strip_prefix(name)?)));
        rest = if let Some((value, after)) = found {
            filled.push_str(value);
            after
        } else {
            filled.push('{');
            from.strip_prefix('{').unwrap_or_default()
        };
    }
    filled + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work() -> Work<'static> {
        Work {
            url: "u",
            number: 7,
            title: "T {url}",
            branch: "b",
        }
    }

    #[test]
    fn branch_name_appends_plain_title() {
        assert_eq!(
            branch_name("issue-<number>", 12, "Add rate limits"),
            "issue-12-add-rate-limits"
        );
    }

    #[test]
    fn branch_name_collapses_symbols_into_one_dash() {
        assert_eq!(
            branch_name("issue-<number>", 12, "Fix: \"crash\" on  start!"),
            "issue-12-fix-crash-on-start"
        );
    }

    #[test]
    fn branch_name_without_ascii_keeps_pattern_only() {
        assert_eq!(branch_name("issue-<number>", 12, "日本語"), "issue-12");
    }

    #[test]
    fn branch_name_after_dash_pattern_has_no_extra_dash() {
        assert_eq!(branch_name("<number>-", 12, "Add it"), "12-add-it");
    }

    #[test]
    fn branch_name_after_slash_pattern_has_no_extra_dash() {
        assert_eq!(branch_name("gh/<number>", 12, "Add it"), "gh/12-add-it");
    }

    #[test]
    fn branch_name_takes_whole_words_up_to_limit() {
        assert_eq!(
            branch_name(
                "issue-<number>",
                12,
                "one two three four five six seven eight nine"
            ),
            "issue-12-one-two-three-four-five-six-seven-eight"
        );
    }

    #[test]
    fn fill_replaces_url() {
        assert_eq!(fill("Do {url} now", &work()), "Do u now");
    }

    #[test]
    fn fill_does_not_rescan_replacements() {
        assert_eq!(fill("{number}: {title}", &work()), "7: T {url}");
    }

    #[test]
    fn fill_keeps_unknown_braces() {
        assert_eq!(fill("{branch} {other} {} {", &work()), "b {other} {} {");
    }

    #[test]
    fn fill_of_empty_template_is_empty() {
        assert_eq!(fill("", &work()), "");
    }
}
