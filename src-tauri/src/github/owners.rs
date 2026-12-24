//! Whose repo is meant when only its name was typed.

use std::fmt::Write;
use std::path::Path;

use serde_json::{Map, Value};

use super::ask::{Trouble, ask};
use super::pulls::repo_named;
use crate::git::{Repo, is_name};

/// Looks for a repo of this name in the orgs, in their order, and then in the
/// user's own account.
pub fn find(gh: Option<&Path>, orgs: &[String], name: &str) -> Result<Option<Repo>, Trouble> {
    let (query, variables) = question(orgs, name);
    Ok(first(&ask(gh, &query, &variables)?, orgs.len()))
}

fn question(orgs: &[String], name: &str) -> (String, Value) {
    let (mut header, mut body) = (String::from("$n:String!"), String::new());
    let mut variables = Map::from_iter([("n".to_owned(), name.into())]);
    for (index, org) in orgs.iter().enumerate() {
        let _ = write!(header, ",$o{index}:String!");
        let _ = write!(
            body,
            "r{index}:repository(owner:$o{index},name:$n){{nameWithOwner}}"
        );
        variables.insert(format!("o{index}"), org.trim().into());
    }
    let own = "viewer{repository(name:$n){nameWithOwner}}";
    (format!("query({header}){{{body}{own}}}"), variables.into())
}

fn first(answer: &Value, orgs: usize) -> Option<Repo> {
    let of_orgs = (0..orgs).map(|index| format!("/r{index}/nameWithOwner"));
    of_orgs
        .chain(["/viewer/repository/nameWithOwner".to_owned()])
        .find_map(|path| repo_named(answer.pointer(&path)?.as_str()?))
}

/// The name, when the user typed nothing else.
pub fn only_name(typed: &str) -> Option<&str> {
    let name = typed.trim();
    let name = name.strip_suffix(".git").unwrap_or(name);
    (is_name(name) && !name.starts_with('-')).then_some(name)
}

/// Said when nobody has it.
pub fn nowhere(orgs: &[String], name: &str) -> String {
    if orgs.is_empty() {
        format!("There is no {name} in your own account")
    } else {
        format!(
            "There is no {name} in {} or your own account",
            orgs.join(", ")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn orgs(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn the_first_org_that_has_it_wins_and_the_own_account_is_last() {
        let has = |name: &str| json!({ "nameWithOwner": name });
        let own = json!({ "repository": has("me/shop") });
        for (answer, expected) in [
            (
                json!({ "r0": null, "r1": has("tide/shop"), "viewer": own }),
                Some("tide"),
            ),
            (
                json!({ "r0": has("acme/shop"), "r1": has("tide/shop") }),
                Some("acme"),
            ),
            (json!({ "r0": null, "r1": null, "viewer": own }), Some("me")),
            (
                json!({ "r0": null, "viewer": { "repository": null } }),
                None,
            ),
            (Value::Null, None),
        ] {
            let found = first(&answer, 2).map(|repo| repo.owner);
            assert_eq!(found.as_deref(), expected, "{answer}");
        }
    }

    #[test]
    fn names_only_travel_as_variables() {
        let (query, variables) = question(&orgs(&["a\"){evil}", " tide "]), "shop");
        assert!(!query.contains("evil"));
        assert_eq!(variables["o1"], "tide");
        assert_eq!(variables["n"], "shop");
    }

    #[test]
    fn only_a_plain_name_is_looked_for() {
        for (typed, name) in [
            (" shop ", Some("shop")),
            ("shop.git", Some("shop")),
            ("acme/shop", None),
            ("https://github.com/acme/shop", None),
            ("--upload-pack=x", None),
            ("my shop", None),
            ("", None),
        ] {
            assert_eq!(only_name(typed), name, "{typed}");
        }
    }

    #[test]
    fn it_says_where_it_looked() {
        assert_eq!(nowhere(&[], "shop"), "There is no shop in your own account");
        assert_eq!(
            nowhere(&orgs(&["acme", "tide"]), "shop"),
            "There is no shop in acme, tide or your own account"
        );
    }

    /// Asks the real GitHub: `cargo test finds_a_real_repo -- --ignored`.
    #[test]
    #[ignore = "needs a network and a signed-in gh"]
    fn it_finds_a_real_repo() {
        let gh = crate::tools::find().gh;
        let orgs = orgs(&["no-such-owner-xyz", "cli"]);
        let found = find(gh.as_deref(), &orgs, "cli").expect("an answer");
        assert_eq!(found.map(|repo| repo.owner).as_deref(), Some("cli"));
    }
}
