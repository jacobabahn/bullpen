//! `completions zsh|bash|fish`: a shell's completion script for bullpen. Its commands and
//! their options come from each command's own arguments (args::probe); the open tasks' IDs
//! and the known repositories' names come, as you type, from `_complete`, a quick hidden call.

mod bash;
mod fish;
mod zsh;

use crate::args::{pos, probe, value, Arg, Args, Described, Kind, Nargs};
use crate::commands::COMMANDS;
use crate::go::repo_or_here;
use bullpen_core::json::s;
use bullpen_core::repo::{known_repos, repo_root};
use bullpen_core::task::is_closed;
use bullpen_core::{Repo, Res};

const COMPLETIONS: &[Arg] =
    &[pos("shell", Nargs::One, "the shell to print the script for").choices(&["zsh", "bash", "fish"])];

const COMPLETE: &[Arg] = &[
    pos(
        "what",
        Nargs::One,
        "ids: the open tasks' IDs, each with its title after a tab; repos: the known repositories' names",
    )
    .choices(&["ids", "repos"]),
    value("--repo", "REPO", "the repository whose tasks (default: this folder's)"),
];

const TASK_IDS: [&str; 3] = ["id", "ID", "tid"];

const FILE_METAVARS: [&str; 4] = ["FILE", "DIR", "PATH", "PATHS"];

const HELP_WIDTH: usize = 80;

pub struct Cmd {
    pub name: &'static str,
    pub help: String,
    pub opts: Vec<Opt>,
    pub pos: Vec<Pos>,
}

pub struct Opt {
    pub name: String,
    pub help: String,
    pub takes: Takes,
}

pub enum Takes {
    Nothing,
    Repo,
    Choices(Vec<String>),
    Files,
    Text(String),
}

pub struct Pos {
    pub name: String,
    pub nargs: Nargs,
    pub fill: Fill,
}

pub enum Fill {
    Ids,
    Choices(Vec<String>),
    Nothing,
}

impl Cmd {
    pub fn takes_ids(&self) -> bool {
        self.pos.iter().any(|p| matches!(p.fill, Fill::Ids))
    }

    pub fn words(&self) -> Vec<&str> {
        let choices = self.pos.iter().filter_map(|p| match &p.fill {
            Fill::Choices(c) => Some(c),
            _ => None,
        });
        choices.flatten().map(String::as_str).collect()
    }
}

pub fn cmd_completions(argv: &[String]) -> Res<i32> {
    let a = Args::parse("completions", argv, COMPLETIONS);
    let cmds = cmds();
    let script = match a.arg("shell") {
        Some("zsh") => zsh::script(&cmds),
        Some("bash") => bash::script(&cmds),
        _ => fish::script(&cmds),
    };
    print!("{script}");
    Ok(0)
}

pub fn cmd_complete(argv: &[String]) -> Res<i32> {
    let a = Args::parse("_complete", argv, COMPLETE);
    let lines = match a.arg("what") {
        Some("repos") => repo_names(),
        _ => open_ids(a.opt("--repo").unwrap_or("")),
    };
    for line in lines.unwrap_or_default() {
        println!("{line}");
    }
    Ok(0)
}

pub fn cmds() -> Vec<Cmd> {
    let listed = COMMANDS.iter().filter(|c| c.group.is_some());
    listed
        .map(|c| {
            let args = probe(c.run).unwrap_or_default();
            Cmd {
                name: c.name,
                help: short(c.help),
                opts: args.iter().filter_map(opt).collect(),
                pos: args.iter().filter_map(positional).collect(),
            }
        })
        .collect()
}

fn opt(d: &Described) -> Option<Opt> {
    let takes = match d.kind {
        Kind::Pos(_) => return None,
        Kind::Flag => Takes::Nothing,
        Kind::Value(_) if d.name == "--repo" => Takes::Repo,
        Kind::Value(_) if !d.choices.is_empty() => Takes::Choices(d.choices.clone()),
        Kind::Value(m) if FILE_METAVARS.contains(&m) => Takes::Files,
        Kind::Value(m) => Takes::Text(m.into()),
    };
    Some(Opt {
        name: d.name.clone(),
        help: short(&d.help),
        takes,
    })
}

fn positional(d: &Described) -> Option<Pos> {
    let Kind::Pos(nargs) = d.kind else { return None };
    let fill = match () {
        _ if !d.choices.is_empty() => Fill::Choices(d.choices.clone()),
        _ if TASK_IDS.contains(&d.name.as_str()) => Fill::Ids,
        _ => Fill::Nothing,
    };
    Some(Pos {
        name: d.name.clone(),
        nargs,
        fill,
    })
}

fn short(help: &str) -> String {
    let mut out = String::new();
    for word in help.split_whitespace() {
        if out.chars().count() + word.chars().count() + 1 > HELP_WIDTH {
            out.push('…');
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

fn repo_names() -> Res<Vec<String>> {
    let mut names: Vec<String> = known_repos()?.iter().map(Repo::name).collect();
    names.sort();
    names.dedup();
    Ok(names)
}

fn open_ids(repo: &str) -> Res<Vec<String>> {
    let repo = match repo {
        "" => Repo::new(repo_root()?)?,
        named => repo_or_here(named, "")?,
    };
    let open = repo.open_tasks()?.into_iter().filter(|t| !is_closed(s(t, "status")));
    Ok(open
        .map(|t| format!("{}\t{}", s(&t, "id"), one_line(s(&t, "title"))))
        .collect())
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
#[path = "tests/test_completions.rs"]
mod tests;
