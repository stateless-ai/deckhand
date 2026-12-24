//! The question a script of Codex asks of the user.

/// A broken `\uXXXX` becomes this letter.
const REPLACEMENT: char = '\u{FFFD}';

/// The first question in a script of Codex. None when it asks nothing.
pub fn question(script: &str) -> Option<String> {
    // The `(` belongs to the call, so `/request_user_input|x/` does not count.
    let (_, after) = script.split_once("request_user_input(")?;
    let chars: Vec<char> = after.chars().collect();
    let key: Vec<char> = "question".chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c != 'q'
            || !key
                .iter()
                .enumerate()
                .all(|(k, want)| chars.get(i + k) == Some(want))
        {
            continue;
        }
        // A letter, digit or `_` before or after means another key, such as `my_question` or `questions`.
        let before = i.checked_sub(1).and_then(|before| chars.get(before));
        if before.is_some_and(|before| is_ident(*before))
            || chars.get(i + key.len()).is_some_and(|next| is_ident(*next))
        {
            continue;
        }
        let mut j = i + key.len();
        // The end of a key in quotes.
        if matches!(chars.get(j), Some('"' | '\'')) {
            j += 1;
        }
        while chars.get(j).is_some_and(char::is_ascii_whitespace) {
            j += 1;
        }
        if chars.get(j).copied() != Some(':') {
            continue;
        }
        j += 1;
        while chars.get(j).is_some_and(char::is_ascii_whitespace) {
            j += 1;
        }
        let Some(&quote) = chars.get(j) else {
            continue;
        };
        if !matches!(quote, '"' | '\'' | '`') {
            continue;
        }
        let text = string(&chars, j)?.trim().to_owned();
        return Some(text).filter(|text| !text.is_empty());
    }
    None
}

/// The value of a string that opens at `start`, with escapes resolved.
/// None when the string never ends.
fn string(chars: &[char], start: usize) -> Option<String> {
    let quote = chars.get(start).copied()?;
    let mut text = String::new();
    let mut i = start + 1;
    while let Some(&c) = chars.get(i) {
        if c == '\\' {
            match chars.get(i + 1).copied() {
                Some('n') => {
                    text.push('\n');
                    i += 2;
                }
                Some('t') => {
                    text.push('\t');
                    i += 2;
                }
                Some('u') => {
                    let mut value = 0u32;
                    let mut digits = 0usize;
                    let mut pos = i + 2;
                    while digits < 4 {
                        match chars.get(pos).and_then(|digit| digit.to_digit(16)) {
                            Some(escape) => {
                                value = value * 16 + escape;
                                digits += 1;
                                pos += 1;
                            }
                            None => break,
                        }
                    }
                    if digits == 4 {
                        match char::from_u32(value) {
                            Some(letter) => text.push(letter),
                            None => text.push(REPLACEMENT),
                        }
                    } else {
                        text.push(REPLACEMENT);
                    }
                    i = pos;
                }
                // A backslash before anything else becomes that letter.
                Some(letter) => {
                    text.push(letter);
                    i += 2;
                }
                None => return None,
            }
        } else if c == quote {
            return Some(text);
        } else {
            text.push(c);
            i += 1;
        }
    }
    None
}

/// A letter, a digit or `_`, which belongs to a key.
fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions() {
        let cases = [
            (
                "const r = await tools.message_user__request_user_input({questions:[{header:\"File name\",id:\"file_name\",question:\"Should it be a.txt?\",options:[{label:\"a.txt\",description:\"Use a.txt.\"}]}]});\n    text(r);",
                Some("Should it be a.txt?"),
            ),
            (
                "request_user_input({\"questions\":[{\"question\":\"A \\\"b\\\"?\"}]})",
                Some("A \"b\"?"),
            ),
            (
                "request_user_input({questions:[{question:'It\\'s ok?'}]})",
                Some("It's ok?"),
            ),
            (
                "request_user_input({questions:[{question:`Line one?\nLine two?`}]});",
                Some("Line one?\nLine two?"),
            ),
            (
                "request_user_input({questions:[{my_question:\"no\",question : \"yes?\"}]})",
                Some("yes?"),
            ),
            (
                "request_user_input({questions:[{question:\"\\u00e9t\\u00e9?\\\\n\"}]})",
                Some("été?\\n"),
            ),
            (
                "filter(x => /request_user_input|ask/.test(x)); question:\"no\";",
                None,
            ),
            ("question:\"no\"; request_user_input({})", None),
            ("request_user_input({question:\"never ends", None),
            ("request_user_input({question:\"  \"})", None),
            ("", None),
        ];
        for (script, want) in cases {
            assert_eq!(question(script).as_deref(), want);
        }
    }
}
