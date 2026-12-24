//! The command of the user's own for opening a terminal.

/// Where the agent's command goes.
pub const MARK: &str = "{command}";

/// A character that separates words.
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// The program and its arguments, with `{command}` still in one of them.
pub fn words(text: &str) -> Result<Vec<String>, &'static str> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    let mut quote: Option<char> = None;

    for c in text.chars() {
        match quote {
            None => {
                if is_space(c) {
                    if in_word {
                        out.push(std::mem::take(&mut cur));
                        in_word = false;
                    }
                } else if c == '"' || c == '\'' {
                    in_word = true;
                    quote = Some(c);
                } else {
                    in_word = true;
                    cur.push(c);
                }
            }
            Some(q) => {
                if c == q {
                    quote = None;
                } else {
                    cur.push(c);
                }
            }
        }
    }

    if quote.is_some() {
        return Err("a quote is not closed");
    }
    if in_word {
        out.push(cur);
    }

    if out.is_empty() {
        return Err("it is empty");
    }

    let total: usize = out.iter().map(|w| w.matches(MARK).count()).sum();
    if total != 1 {
        return Err("it needs {command} exactly once");
    }

    match out.first() {
        Some(first) if first.contains(MARK) => Err("it has to start with a program"),
        _ => Ok(out),
    }
}

#[cfg(test)]
mod tests {
    use super::words;

    #[test]
    fn table() {
        let cases: &[(&str, Result<Vec<&str>, &str>)] = &[
            (
                "wezterm start -- {command}",
                Ok(vec!["wezterm", "start", "--", "{command}"]),
            ),
            ("  kitty   {command} ", Ok(vec!["kitty", "{command}"])),
            (
                "open -na \"My Term\" --args -e {command}",
                Ok(vec!["open", "-na", "My Term", "--args", "-e", "{command}"]),
            ),
            (
                "x -c 'exec {command}'",
                Ok(vec!["x", "-c", "exec {command}"]),
            ),
            (
                "x a\"b c\"d '' {command}",
                Ok(vec!["x", "ab cd", "", "{command}"]),
            ),
            ("x \"it's\" {command}", Ok(vec!["x", "it's", "{command}"])),
            (
                "x $HOME\\n ; {command}",
                Ok(vec!["x", "$HOME\\n", ";", "{command}"]),
            ),
            ("x \"a {command}", Err("a quote is not closed")),
            ("", Err("it is empty")),
            ("   ", Err("it is empty")),
            ("wezterm start", Err("it needs {command} exactly once")),
            (
                "x {command} {command}",
                Err("it needs {command} exactly once"),
            ),
            (
                "x \"{command}{command}\"",
                Err("it needs {command} exactly once"),
            ),
            ("{command}", Err("it has to start with a program")),
        ];

        for (text, expected) in cases {
            let expected = expected
                .clone()
                .map(|words| words.into_iter().map(str::to_owned).collect::<Vec<_>>());
            assert_eq!(words(text), expected, "text: {text:?}");
        }
    }
}
