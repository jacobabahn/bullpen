//! `bullpen limit`: the usage limits in force, a line each with when it resets and the
//! agents waiting for it; `--clear [SCOPE]` forgets one (every one, with no scope), and
//! continues the agents it held as its reset would. Clearing is the person's: refused to
//! a worker or reviewer, and asked of the person when the chief does it (`clear-limit`).

use crate::args::{flag, pos, Arg, Args, Nargs};
use crate::chief::gate::{gate, Act, Go};
use crate::events::stuck::continue_held;
use crate::limit::{limit_file, limit_phrase};
use bullpen_core::json::{obj, s, Obj};
use bullpen_core::limit::{self, scope_in, GLOBAL};
use bullpen_core::repo::{known_repos, repo_root};
use bullpen_core::task::is_limited;
use bullpen_core::text::upper_first;
use bullpen_core::{fail, Repo, Res};

const LIMIT: &[Arg] = &[
    pos(
        "scope",
        Nargs::Maybe,
        "a model's limit, like fable, or global (5-hour, weekly); default: every one",
    ),
    flag(
        "--clear",
        "forget the limit, as if it had reset: what it held starts, and what waits for it is continued",
    ),
];

pub fn cmd_limit(argv: &[String]) -> Res<i32> {
    let a = Args::parse("limit", argv, LIMIT);
    let scope = a.arg("scope").map(scope_named).filter(|s| !s.is_empty());
    let waits = waiting()?;
    if a.flag("--clear") {
        return clear(argv, scope, &waits);
    }
    let all = limit::in_force(&limit_file(), None)?;
    let shown: Vec<&(String, Obj)> = all
        .iter()
        .filter(|(s, _)| scope.as_ref().is_none_or(|w| w == s))
        .collect();
    if shown.is_empty() {
        println!("no usage limit is in force");
    }
    for (scope, lim) in shown {
        let mut line = format!(
            "{scope}: {}, {}",
            limit::name(scope),
            limit_phrase(lim.get("resets"), None)
        );
        let of: Vec<&str> = waits
            .iter()
            .filter(|(s, _)| s == scope)
            .map(|(_, w)| w.as_str())
            .collect();
        if !of.is_empty() {
            line += &format!(" · waiting: {}", of.join(", "));
        }
        println!("{line} · {}", s(lim, "text"));
    }
    Ok(0)
}

fn scope_named(word: &str) -> String {
    match word.trim().to_lowercase().as_str() {
        "usage" | "5-hour" | "session" | "weekly" => GLOBAL.into(),
        w => w.into(),
    }
}

fn waiting() -> Res<Vec<(String, String)>> {
    let mut out = Vec::new();
    for repo in known_repos()? {
        for t in repo.tasks()?.iter().filter(|t| is_limited(t)) {
            let lim = obj(t, "limit");
            let who = if s(lim, "who") == "reviewer" { "'s reviewer" } else { "" };
            out.push((
                scope_in(lim).to_string(),
                format!("{} {}{who}", repo.name(), s(t, "id")),
            ));
        }
    }
    Ok(out)
}

fn clear(argv: &[String], scope: Option<String>, waits: &[(String, String)]) -> Res<i32> {
    let mut known: Vec<String> = limit::noted(&limit_file())?.into_iter().map(|(s, _)| s).collect();
    known.extend(waits.iter().map(|(s, _)| s.clone()));
    known.sort();
    known.dedup();
    let scopes: Vec<String> = match scope {
        Some(w) if !known.contains(&w) => {
            return fail(format!(
                "{} isn't noted, so there's nothing to clear: `bullpen limit` lists those in force",
                upper_first(&limit::name(&w))
            ))
        }
        Some(w) => vec![w],
        None => known,
    };
    if scopes.is_empty() {
        println!("no usage limit is noted: nothing to clear");
        return Ok(0);
    }
    let doing = "clearing a usage limit";
    if crate::persons::chief_here() {
        let Some(repo) = a_repo()? else {
            return fail(format!("not {doing}: bullpen knows no repository"));
        };
        let act = Act {
            verb: "limit",
            argv,
            repo: &repo,
            task: None,
            coordinator: None,
            rule: crate::chief::rules::clear_limit(),
            prompt: None,
        };
        if let Go::Asked = gate(act)? {
            return Ok(0);
        }
    } else {
        crate::persons::check_anywhere(doing, crate::persons::SAY)?;
    }
    limit::change(&limit_file(), |all| all.retain(|s, _| !scopes.contains(s)))?;
    let (_, continued) = continue_held(Some(&scopes))?;
    let names: Vec<String> = scopes.iter().map(|s| limit::name(s)).collect();
    let and = match continued {
        0 => "nothing waited for it".to_string(),
        n => format!(
            "continued {n} agent{} (the news names them)",
            if n == 1 { "" } else { "s" }
        ),
    };
    println!("cleared {}: {and}", names.join(" and "));
    Ok(0)
}

fn a_repo() -> Res<Option<Repo>> {
    if let Ok(repo) = repo_root().and_then(Repo::new) {
        return Ok(Some(repo));
    }
    Ok(known_repos()?.into_iter().next())
}
