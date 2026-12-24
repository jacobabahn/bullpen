//! A repo's tasks for a command that shows the open ones: most of a repo's tasks are closed,
//! and all such a command asks of a closed one is in STUB (what a task that waits on it, or that
//! it reverts, looks at). `<dir>/closed.index` holds that much of each closed task beside its
//! file's stamp, so a closed task's file is asked its stamp and not read. One whose stamp isn't
//! the index's is read, whoever changed it. The index is only a copy: without it, or with one
//! that can't be read or written, every file is read.
//!
//! The stamp is the file's size, times and inode. The time of its last change (ctime) can't be
//! set by hand, so an edit that puts its mtime back is seen too. A change in the same moment as a
//! read may share its time, so a file is kept only once its last change is SETTLED seconds old.
//!
//! The index is text: HEAD, then a line for each task: its file's name, its stamp and the stub
//! as JSON, by tabs. HEAD's number goes up when STUB changes. The Blood has the same file.

use crate::config::task_files;
use crate::json::{self, s, Obj};
use crate::task::is_closed;
use crate::Res;
use serde_json::Value;
use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const INDEX: &str = "closed.index";
const HEAD: &str = "bullpen closed tasks 1";
const STUB: [&str; 7] = ["id", "status", "kept", "reverts", "merged", "pr", "closed"];
const SETTLED: i64 = 2;

pub fn tasks(dir: &Path) -> Vec<Res<Obj>> {
    let index = dir.join(INDEX);
    let text = std::fs::read_to_string(&index).unwrap_or_default();
    let known = known(&text);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let (mut out, mut lines, mut same) = (Vec::new(), vec![HEAD.to_string()], 0);
    for p in task_files(dir) {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let stamp = stamp(&p, now).filter(|_| !name.is_empty() && !name.contains(['\t', '\n']));
        let was = known.get(name).filter(|(at, _)| Some(*at) == stamp.as_deref());
        if let Some((o, (at, stub))) = was.and_then(|w| Some((serde_json::from_str(w.1).ok()?, w))) {
            out.push(Ok(o));
            lines.push(format!("{name}\t{at}\t{stub}"));
            same += 1;
            continue;
        }
        let read = json::read_obj(&p);
        if let (Ok(Some(t)), Some(at)) = (&read, stamp) {
            if is_closed(s(t, "status")) {
                lines.push(format!("{name}\t{at}\t{}", Value::Object(stub(t))));
            }
        }
        out.extend(read.transpose());
    }
    if same != known.len() || same + 1 != lines.len() {
        let _ = json::replace(&index, &lines.join("\n"));
    }
    out
}

fn known(text: &str) -> HashMap<&str, (&str, &str)> {
    let mut lines = text.lines();
    if lines.next() != Some(HEAD) {
        return HashMap::new();
    }
    let entry = |l| {
        let mut parts = str::splitn(l, 3, '\t');
        Some((parts.next()?, (parts.next()?, parts.next()?)))
    };
    lines.filter_map(entry).collect()
}

fn stamp(path: &Path, now: i64) -> Option<String> {
    let m = std::fs::metadata(path).ok()?;
    let (mtime, ctime) = (m.mtime(), m.ctime());
    (now - mtime.max(ctime) > SETTLED).then(|| {
        let (mn, cn) = (m.mtime_nsec(), m.ctime_nsec());
        format!("{}.{mtime}.{mn}.{ctime}.{cn}.{}", m.size(), m.ino())
    })
}

fn stub(t: &Obj) -> Obj {
    let kept = t.iter().filter(|(k, _)| STUB.contains(&k.as_str()));
    kept.map(|(k, v)| (k.clone(), v.clone())).collect()
}

#[cfg(test)]
#[path = "tests/test_closed.rs"]
mod tests;
