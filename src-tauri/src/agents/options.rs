//! The options Claude Code was started with, for starting it again.

/// What is given again, and what the user is told about.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Whole arguments, in the order they were in.
    pub kept: Vec<String>,
    /// Names of options that are left out, each once, such as `--effort`.
    pub left_out: Vec<String>,
    /// It was started to print one answer and end.
    pub is_print: bool,
}

/// `arguments` come after the name of the program.
pub fn sort(arguments: &[String]) -> Options {
    let mut options = Options::default();
    let mut rest = arguments;
    while let Some((arg, tail)) = rest.split_first() {
        if arg == "--" {
            break;
        }
        if !arg.starts_with('-') || arg == "-" {
            rest = tail;
            continue;
        }
        let name = arg.split('=').next().unwrap_or(arg.as_str());
        match name {
            "-p" | "--print" => {
                options.is_print = true;
                rest = tail;
            }
            "-r" | "--resume" | "-c" | "--continue" | "--session-id" | "--fork-session"
            | "--from-pr" => {
                rest = tail;
            }
            "--dangerously-skip-permissions" => {
                options.kept.push(arg.clone());
                rest = tail;
            }
            "--model" | "--permission-mode" | "--settings" => {
                if arg.contains('=') {
                    options.kept.push(arg.clone());
                    rest = tail;
                } else if let Some((value, tail_after)) = tail.split_first() {
                    options.kept.push(arg.clone());
                    options.kept.push(value.clone());
                    rest = tail_after;
                } else {
                    // Its value is missing.
                    rest = tail;
                }
            }
            "--remote-control" => {
                options.kept.push(arg.clone());
                rest = tail;
                // Its name, when it has one.
                if !arg.contains('=')
                    && let Some((value, tail_after)) = tail.split_first()
                    && !value.starts_with('-')
                {
                    options.kept.push(value.clone());
                    rest = tail_after;
                }
            }
            "--add-dir" | "--mcp-config" => {
                options.kept.push(arg.clone());
                if !arg.contains('=') {
                    let mut values = tail;
                    while let Some((value, tail_after)) = values.split_first() {
                        if value.starts_with('-') {
                            break;
                        }
                        options.kept.push(value.clone());
                        values = tail_after;
                    }
                    rest = values;
                } else {
                    rest = tail;
                }
            }
            _ => {
                if !options.left_out.iter().any(|left| left == name) {
                    options.left_out.push(name.to_string());
                }
                rest = tail;
            }
        }
    }
    options
}

#[cfg(test)]
mod tests {
    use super::Options;
    use super::sort;

    #[test]
    fn sorts_arguments() {
        // Cases whose arguments are split at spaces.
        let cases: &[(&str, &[&str], &[&str], bool)] = &[
            ("", &[], &[], false),
            ("fix", &[], &[], false),
            ("--model opus fix", &["--model", "opus"], &[], false),
            ("--model=opus fix", &["--model=opus"], &[], false),
            (
                "--remote-control desk --model opus",
                &["--remote-control", "desk", "--model", "opus"],
                &[],
                false,
            ),
            (
                "--remote-control --model=opus fix",
                &["--remote-control", "--model=opus"],
                &[],
                false,
            ),
            (
                "--remote-control=desk fix",
                &["--remote-control=desk"],
                &[],
                false,
            ),
            (
                "--effort high --effort=low -d",
                &[],
                &["--effort", "-d"],
                false,
            ),
            (
                "--add-dir ../a ../b --dangerously-skip-permissions x",
                &[
                    "--add-dir",
                    "../a",
                    "../b",
                    "--dangerously-skip-permissions",
                ],
                &[],
                false,
            ),
            (
                "--mcp-config a.json -- --model opus",
                &["--mcp-config", "a.json"],
                &[],
                false,
            ),
            (
                "--resume abc --fork-session -c --session-id=x",
                &[],
                &[],
                false,
            ),
            ("-p --output-format json", &[], &["--output-format"], true),
            ("--permission-mode", &[], &[], false),
            ("- --model -x", &["--model", "-x"], &[], false),
        ];
        for &(arguments, kept, left_out, is_print) in cases {
            let args: Vec<String> = arguments
                .split(' ')
                .filter(|argument| !argument.is_empty())
                .map(String::from)
                .collect();
            assert_eq!(
                sort(&args),
                Options {
                    kept: kept.iter().copied().map(String::from).collect(),
                    left_out: left_out.iter().copied().map(String::from).collect(),
                    is_print,
                },
            );
        }

        // Cases whose arguments have spaces in them, or none before `--`.
        let sorted = |arguments: &[&str]| {
            let arguments: Vec<String> = arguments.iter().copied().map(String::from).collect();
            sort(&arguments)
        };
        let settings = sorted(&["--settings", "{\"a\": \"--b\"}", "do it"]);
        assert_eq!(settings.kept, ["--settings", "{\"a\": \"--b\"}"]);
        assert!(settings.left_out.is_empty());
        let secret = sorted(&["--append-system-prompt=a secret", "x"]);
        assert_eq!(secret.left_out, ["--append-system-prompt"]);
        assert!(secret.kept.is_empty());
        assert_eq!(sorted(&["--", "--effort"]), Options::default());
    }
}
