//! The chief's digest: every repository's news past the chief's own cursor for it
//! (<state>/chief/cursors.json, `{"<repo's state folder>": <offset in its news.log>}`),
//! the coordinators' cursors left alone. A line whose kind never reaches the chief
//! (kind.rs's chief column) is passed over; the rest go in one message, grouped by
//! repository, each line as it was logged. A line about the chief's own work (a task of
//! its jobs, or a coordinator it waits on or that holds one: chief/work.rs) has that
//! column: those tasks and coordinators are `chiefs`.

use crate::chief::work::is_chiefs;
use crate::news::kind::Chief;
use crate::news::read::news_size;
use crate::news::recent::when;
use crate::news::record::{self, Record};
use bullpen_core::json::{self, Obj};
use bullpen_core::marks::{with_margin, NEWS};
use bullpen_core::paths::state;
use bullpen_core::timeutil::{parse, Stamp};
use bullpen_core::{Repo, Res};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

pub struct Unread {
    pub repo: Repo,
    pub start: u64,
    pub end: u64,
    pub records: Vec<Record>,
    pub chiefs: HashSet<String>,
}

impl Unread {
    pub fn wakes_since(&self) -> Option<&str> {
        let first = self.records.iter().find(|r| self.column(r) == Chief::Wakes);
        first.map(|r| r.stamp.as_str())
    }

    fn column(&self, r: &Record) -> Chief {
        r.for_chief_on(self.chiefs.contains(&r.task))
    }
}

fn cursors_path() -> PathBuf {
    super::chief::folder().join("cursors.json")
}

fn cursors_lock() -> PathBuf {
    super::chief::folder().join("cursors.lock")
}

pub fn key(repo: &Repo) -> String {
    repo.dir
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned())
}

fn cursors() -> Obj {
    json::read_obj(&cursors_path()).ok().flatten().unwrap_or_default()
}

fn update_cursors(change: impl FnOnce(&mut Obj)) -> Res<()> {
    std::fs::create_dir_all(super::chief::folder())?;
    let _held = bullpen_core::lock::lock(&cursors_lock())?;
    let mut c = cursors();
    let before = c.clone();
    change(&mut c);
    if c != before {
        json::write_obj(&cursors_path(), &c)?;
    }
    Ok(())
}

pub fn cursor(repo: &Repo) -> Option<u64> {
    cursors().get(&key(repo)).and_then(Value::as_u64)
}

pub fn start_at(repo: &Repo, offset: u64) -> Res<()> {
    update_cursors(|c| {
        c.entry(key(repo)).or_insert(json!(offset));
    })
}

pub fn moved(read: &[Unread]) -> Res<()> {
    move_to(&ends(read))
}

pub fn ends(read: &[Unread]) -> Obj {
    read.iter().map(|u| (key(&u.repo), json!(u.end))).collect()
}

pub fn move_to(ends: &Obj) -> Res<()> {
    update_cursors(|c| {
        for (k, end) in ends {
            c.insert(k.clone(), end.clone());
        }
    })
}

pub fn move_forward(ends: &Obj) -> Res<()> {
    update_cursors(|c| {
        for (k, end) in ends {
            let now = c.get(k).and_then(Value::as_u64);
            let end = end.as_u64().unwrap_or(0);
            c.insert(k.clone(), json!(now.map_or(end, |n| n.max(end))));
        }
    })
}

pub fn already_read(from: &Obj) -> Res<Vec<Unread>> {
    let mut out = Vec::new();
    for repo in bullpen_core::fleet::repos(&state())? {
        let Some(start) = from.get(&key(&repo)).and_then(Value::as_u64) else {
            continue;
        };
        let to = cursor(&repo).unwrap_or(0).min(news_size(&repo));
        if start < to {
            out.push(read_from(repo, start, to)?);
        }
    }
    Ok(out)
}

pub fn unread() -> Res<Vec<Unread>> {
    let mut out = Vec::new();
    for repo in bullpen_core::fleet::repos(&state())? {
        let size = news_size(&repo);
        let at = match cursor(&repo) {
            Some(at) if at <= size => at,
            Some(_) => 0,
            None => {
                start_at(&repo, size)?;
                size
            }
        };
        if at < size {
            out.push(read_from(repo, at, size)?);
        }
    }
    Ok(out)
}

fn read_from(repo: Repo, start: u64, to: u64) -> Res<Unread> {
    let mut f = std::fs::File::open(repo.dir.join("news.log"))?;
    f.seek(SeekFrom::Start(start))?;
    let mut data = Vec::new();
    f.take(to - start).read_to_end(&mut data)?;
    let mut end = start;
    let mut records = Vec::new();
    let (mut chiefs, mut seen) = (HashSet::new(), HashSet::new());
    for raws in record::raw(&data) {
        end += raws.iter().map(|r| r.len() as u64).sum::<u64>();
        let Some(r) = Record::read(&raws) else { continue };
        if seen.insert(r.task.clone()) && is_chiefs(&repo, &r.task) {
            chiefs.insert(r.task.clone());
        }
        if r.for_chief_on(chiefs.contains(&r.task)) != Chief::Never {
            records.push(r);
        }
    }
    Ok(Unread {
        repo,
        start,
        end,
        records,
        chiefs,
    })
}

pub fn first_wake(read: &[Unread]) -> Option<&str> {
    let stamps = read.iter().filter_map(Unread::wakes_since);
    stamps.min_by_key(|s| parse(s))
}

pub fn digest(read: &[Unread], at: Stamp) -> Option<String> {
    let mut groups: Vec<&Unread> = read.iter().filter(|u| !u.records.is_empty()).collect();
    groups.sort_by_key(|u| parse(&u.records[0].stamp));
    let first = groups.iter().map(|u| &u.records[0].stamp).min_by_key(|s| parse(s))?;
    let n = groups.len();
    let repos = if n == 1 {
        "1 repository".to_string()
    } else {
        format!("{n} repositories")
    };
    let mut lines = vec![format!("{NEWS}news from {repos} since {}:", when(first, at))];
    for u in groups {
        let name = u.repo.name();
        for r in &u.records {
            lines.push(with_margin(&format!("{name}: {}", r.text())));
            lines.extend(r.more.iter().map(|m| with_margin(&format!("  {m}"))));
        }
    }
    Some(lines.join("\n"))
}

#[cfg(test)]
#[path = "tests/test_chief_digest.rs"]
mod tests;
