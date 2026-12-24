//! Claude Code calls a skill with `/name`, Codex with `$name`.

use std::fs;
use std::path::{Path, PathBuf};

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ':'
}

/// A skill name is a call only when what follows it is the end of the
/// prompt, whitespace, one of `,` `!` `?` `)`, or a `.` that is itself
/// followed by the end of the prompt or whitespace.
fn boundary_ok(next: Option<char>, after_next: Option<char>) -> bool {
    match next {
        None => true,
        Some(c) if c.is_whitespace() => true,
        Some(',' | '!' | '?' | ')') => true,
        Some('.') => after_next.is_none_or(char::is_whitespace),
        _ => false,
    }
}

/// The skills Codex finds: the user's, and those of this repo.
pub fn known(repo: &Path) -> Vec<String> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let codex = std::env::var_os("CODEX_HOME").map(PathBuf::from);
    let codex = codex.or_else(|| Some(home.as_ref()?.join(".codex")));
    let folders = [
        Some(repo.join(".agents/skills")),
        home.map(|home| home.join(".agents/skills")),
        codex.map(|codex| codex.join("skills")),
    ];
    folders
        .into_iter()
        .flatten()
        .filter_map(|folder| fs::read_dir(folder).ok())
        .flatten()
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let name = path.file_name()?.to_str()?.to_owned();
            path.join("SKILL.md").is_file().then_some(name)
        })
        .collect()
}

/// Changes calls of these skills, and never a path such as `/usr/bin`.
pub fn for_codex(prompt: &str, skills: &[String]) -> String {
    let chars: Vec<char> = prompt.chars().collect();
    let mut out = String::with_capacity(prompt.len());
    let mut i = 0;

    while let Some(&c) = chars.get(i) {
        if c == '/' {
            let starts_call = i == 0
                || chars
                    .get(i.wrapping_sub(1))
                    .is_some_and(|prev| prev.is_whitespace());

            if starts_call {
                // Longest run of name characters after the `/`.
                let mut name = String::new();
                let mut j = i + 1;
                while let Some(n) = chars.get(j) {
                    if is_name_char(*n) {
                        name.push(*n);
                        j += 1;
                    } else {
                        break;
                    }
                }

                if skills.contains(&name)
                    && boundary_ok(chars.get(j).copied(), chars.get(j + 1).copied())
                {
                    out.push('$');
                    out.push_str(&name);
                    i = j;
                    continue;
                }
            }
        }

        out.push(c);
        i += 1;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::for_codex;

    #[test]
    fn rewrites_skill_calls() {
        let skills = vec![
            "review".to_string(),
            "fix-issue".to_string(),
            "usr".to_string(),
        ];

        let cases = [
            ("/review", "$review"),
            ("/review the code", "$review the code"),
            (
                "please /review, then /fix-issue 12",
                "please $review, then $fix-issue 12",
            ),
            ("/unknown thing", "/unknown thing"),
            ("look in /usr/bin", "look in /usr/bin"),
            ("see src/review", "see src/review"),
            ("/reviewer", "/reviewer"),
            ("/review.md", "/review.md"),
            ("Use /review.", "Use $review."),
            ("a\n/review\n  b", "a\n$review\n  b"),
            ("é /review 🚀", "é $review 🚀"),
            ("/", "/"),
            ("", ""),
        ];

        for (prompt, expected) in cases {
            assert_eq!(for_codex(prompt, &skills), expected);
        }
    }
}
