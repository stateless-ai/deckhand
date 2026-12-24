//! Which GitHub repo the user means.

use crate::git::{Repo, is_name};

const PREFIXES: [&str; 6] = [
    "https://github.com/",
    "http://github.com/",
    "https://www.github.com/",
    "github.com/",
    "git@github.com:",
    "ssh://git@github.com/",
];

/// Parse what the user typed into an owner/name GitHub repo.
/// `owner` is used when only a name was typed.
pub fn repo_typed(text: &str, owner: Option<&str>) -> Option<Repo> {
    let text = text.trim();

    let (had_prefix, rest) = match PREFIXES.iter().find_map(|p| text.strip_prefix(*p)) {
        Some(rest) => (true, rest),
        None => (false, text),
    };

    // Without a known start, other syntax such as `git://` is not a repo.
    if !had_prefix && rest.contains(':') {
        return None;
    }

    // Cut the query or fragment, and any trailing slashes.
    let cut = rest
        .split(['?', '#'])
        .next()
        .unwrap_or(rest)
        .trim_end_matches('/');

    let (owner_part, name_part) = if had_prefix {
        let mut it = cut.split('/');
        let o = it.next()?;
        let n = it.next()?;
        (Some(o), n)
    } else {
        let mut it = cut.split('/');
        match (it.next(), it.next()) {
            (Some(n), None) => (None, n),
            (Some(o), Some(n)) if it.next().is_none() => (Some(o), n),
            _ => return None,
        }
    };

    let name = name_part.strip_suffix(".git").unwrap_or(name_part);
    let owner = match owner_part {
        Some(o) => o,
        None => owner?,
    };

    if owner.is_empty() || name.is_empty() {
        return None;
    }
    if !is_name(owner) || !is_name(name) {
        return None;
    }
    if owner.starts_with('-') || name.starts_with('-') {
        return None;
    }

    Some(Repo {
        owner: owner.to_owned(),
        name: name.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(owner: &str, name: &str) -> Repo {
        Repo {
            owner: owner.to_owned(),
            name: name.to_owned(),
        }
    }

    #[test]
    fn table() {
        let cases: [(&str, Option<Repo>); 16] = [
            ("shop", Some(repo("me", "shop"))),
            (" acme/shop ", Some(repo("acme", "shop"))),
            ("https://github.com/acme/shop", Some(repo("acme", "shop"))),
            (
                "https://github.com/acme/shop.git",
                Some(repo("acme", "shop")),
            ),
            (
                "https://github.com/acme/shop/pull/12?x=1",
                Some(repo("acme", "shop")),
            ),
            ("github.com/acme/shop/", Some(repo("acme", "shop"))),
            ("git@github.com:acme/shop.git", Some(repo("acme", "shop"))),
            ("ssh://git@github.com/acme/shop", Some(repo("acme", "shop"))),
            ("https://gitlab.com/acme/shop", None),
            ("https://github.com/acme", None),
            ("a/b/c", None),
            ("--upload-pack=x", None),
            ("acme/-x", None),
            ("../shop", None),
            ("my shop", None),
            ("", None),
        ];
        for (text, want) in cases {
            assert_eq!(repo_typed(text, Some("me")), want, "{text}");
        }
        assert_eq!(repo_typed("shop", None), None);
    }
}
