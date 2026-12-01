//! `config --commits conventional`: the first line of each commit of a task's branch is
//! `type(scope)!: summary`. `ready` refuses one that isn't (`refuse`), and a worker is told
//! at its start (`rule`). Off (`commits` none), both do nothing.

use bullpen_core::json::{s, Obj};
use bullpen_core::proc::git;
use bullpen_core::text::strip;
use bullpen_core::{fail, Repo, Res};

/// The types a commit's first line can start with.
const TYPES: &str = "feat, fix, docs, test, refactor, perf, chore, build, ci, style, revert";

/// Is the rule on in this repository?
pub fn on(repo: &Repo) -> bool {
    repo.cfg_str("commits") == "conventional"
}

/// Does a commit's first line keep the rule? Git's own `Merge ...` does on a merge, which
/// is no change of its own. Its `Revert "..."` doesn't (`revert: ` says it), and nor do
/// `fixup!` and `squash!`, which accept would land as they are.
fn fits(line: &str, merge: bool) -> bool {
    if merge && line.starts_with("Merge ") {
        return true;
    }
    let Some((before, summary)) = line.split_once(": ") else {
        return false;
    };
    let before = before.strip_suffix('!').unwrap_or(before);
    let (kind, scope) = match before.split_once('(') {
        None => (before, "any"),
        Some((kind, rest)) => (kind, rest.strip_suffix(')').unwrap_or("")),
    };
    TYPES.split(", ").any(|t| t == kind)
        && !strip(scope).is_empty()
        && !scope.contains(['(', ')'])
        && !strip(summary).is_empty()
}

/// The commits that don't fit, as "  hash line", in the output of git log's
/// `-z --format=%h %p%n%B`.
fn misfits(log: &str) -> Vec<String> {
    let commits = log.split('\0').filter(|c| !c.is_empty()).filter_map(|c| {
        let (top, message) = c.split_once('\n').unwrap_or((c, ""));
        let (hash, parents) = top.split_once(' ').unwrap_or((top, ""));
        let line = message.split('\n').next().unwrap_or("");
        (!fits(line, parents.contains(' '))).then(|| format!("  {hash} {line}"))
    });
    commits.collect()
}

/// `ready`'s refusal of a branch with a commit of its own that doesn't fit: one of its
/// first-parent line above its base, so not what a merge brought in.
pub fn refuse(repo: &Repo, t: &Obj, base_ref: &str) -> Res<()> {
    if !on(repo) {
        return Ok(());
    }
    let range = format!("{base_ref}..HEAD");
    let log = ["log", "-z", "--reverse", "--first-parent", "--no-show-signature"];
    let args = [&log[..], &["--format=%h %p%n%B", &range]].concat();
    let bad = misfits(&git(s(t, "worktree"), &args, true)?.stdout);
    if bad.is_empty() {
        return Ok(());
    }
    fail(format!(
        "these commits' first lines aren't conventional:\n{}\nThe form is `type(scope)!: summary`, the (scope) and \
         the ! optional, the type one of {TYPES}. Reword them however suits, then run ready again.",
        bad.join("\n")
    ))
}

/// The rule as a worker (and its reviewer) is told it, with the repository's rules; None
/// while it's off.
pub fn rule(repo: &Repo) -> Option<String> {
    on(repo).then(|| {
        format!(
            "- Every commit's first line is `type(scope)!: summary`, the (scope) and the ! optional, the type one of \
             {TYPES}. `ready` refuses any other, `Revert \"...\"` (write `revert: ...`), `fixup!` and `squash!` too; a \
             merge's `Merge ...` is fine."
        )
    })
}

#[cfg(test)]
#[path = "tests/test_conventional.rs"]
mod tests;
