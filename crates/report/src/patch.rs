//! Reads which files a patch of Codex changes. Never looks at their contents.

/// The paths in the headers of a patch, in order, each one once.
pub fn files(patch: &str) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();

    for line in patch.lines() {
        if let Some(rest) = line
            .strip_prefix("*** Add File: ")
            .or_else(|| line.strip_prefix("*** Update File: "))
            .or_else(|| line.strip_prefix("*** Delete File: "))
        {
            let path = rest.trim();
            if !path.is_empty() && !out.contains(&path) {
                out.push(path);
            }
        } else if let Some(rest) = line.strip_prefix("*** Move to: ") {
            // Replaces the path of the file directly before it; without a
            // file before it (or with an empty path) it is ignored.
            let path = rest.trim();
            if !path.is_empty() && !out.is_empty() && !out.contains(&path) {
                let _ = out.pop();
                out.push(path);
            }
        }
        // Lines that start with `+`, `-` or a space are contents, never headers.
    }

    out
}

#[cfg(test)]
mod tests {
    use super::files;

    #[test]
    fn example_patch() {
        let patch = "*** Begin Patch\n\
                     *** Add File: /p/new.txt\n\
                     +one\n\
                     *** Update File: src/a b.rs\n\
                     *** Move to: src/c.rs\n\
                     @@\n\
                     -old\n\
                     +new\n\
                     *** Delete File: gone.txt\n\
                     *** End Patch\n";
        assert_eq!(files(patch), vec!["/p/new.txt", "src/c.rs", "gone.txt"]);
    }

    #[test]
    fn empty_and_plain_text_give_nothing() {
        assert!(files("").is_empty());
        assert!(files("hello").is_empty());
    }

    #[test]
    fn content_lines_are_never_headers() {
        let patch = "+*** Add File: a\n *** Delete File: b\n-*** Update File: c";
        assert!(files(patch).is_empty());
    }

    #[test]
    fn move_to_replaces_previous_path() {
        let with_move = "*** Add File:  a.txt \r\n*** Add File: \n*** Move to: x";
        assert_eq!(files(with_move), vec!["x"]);

        let without_move = "*** Add File:  a.txt \r\n*** Add File: \n";
        assert_eq!(files(without_move), vec!["a.txt"]);
    }

    #[test]
    fn same_file_updated_twice_is_listed_once() {
        let patch = "*** Update File: a.rs\n@@\n-old\n+new\n\
                     *** Update File: a.rs\n@@\n-old2\n+new2\n";
        assert_eq!(files(patch), vec!["a.rs"]);
    }
}
