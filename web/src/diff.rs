//! A change as the page's drawers show it: `bullpen diff`'s text (its branch against
//! the base, then what isn't committed yet) or a tour step's patch, into
//! `{files: [{path, added, removed, uncommitted, untracked, binary, hunks: [{at, lines}]}],
//! note, cut}`. A hunk's lines keep their first character (`+`, `-`, ` `, `\`); the page
//! sets them as text. A very long change is cut, and says so.

use serde_json::{json, Value};

/// At most this many lines of hunks in all; the rest is cut.
pub const MOST: usize = 6000;

/// The line `bullpen diff` puts between the committed change and the rest.
const UNCOMMITTED: &str = "Uncommitted (not in any commit yet):";

#[derive(Default)]
struct File {
    path: String,
    added: usize,
    removed: usize,
    uncommitted: bool,
    untracked: bool,
    binary: bool,
    hunks: Vec<(String, Vec<String>)>,
}

impl File {
    fn json(&self) -> Value {
        let hunks: Vec<Value> = self
            .hunks
            .iter()
            .map(|(at, lines)| json!({"at": at, "lines": lines}))
            .collect();
        json!({"path": self.path, "added": self.added, "removed": self.removed, "uncommitted": self.uncommitted,
               "untracked": self.untracked, "binary": self.binary, "hunks": hunks})
    }
}

/// The change in this text: each file with its hunks. `note` is a line that isn't part
/// of any file ("BP-3 has no changes against main.").
pub fn parse(text: &str) -> Value {
    let (mut files, mut notes): (Vec<File>, Vec<String>) = (Vec::new(), Vec::new());
    let (mut uncommitted, mut kept, mut cut) = (false, 0usize, false);
    for line in text.lines() {
        if line == UNCOMMITTED {
            uncommitted = true;
        } else if let Some(rest) = line.strip_prefix("diff --git ") {
            files.push(File {
                path: git_path(rest),
                uncommitted,
                ..File::default()
            });
        } else if let Some(f) = line.strip_prefix("untracked: ") {
            files.push(File {
                path: f.into(),
                uncommitted: true,
                untracked: true,
                ..File::default()
            });
        } else if let Some(file) = files.last_mut().filter(|f| !f.untracked) {
            if line.starts_with("@@") {
                file.hunks.push((line.into(), Vec::new()));
            } else if let Some((_, lines)) = file.hunks.last_mut() {
                match line.chars().next() {
                    Some('+') => file.added += 1,
                    Some('-') => file.removed += 1,
                    Some(' ' | '\\') => {}
                    _ => continue,
                }
                if kept < MOST {
                    lines.push(line.into());
                    kept += 1;
                } else {
                    cut = true;
                }
            } else if let Some(p) = line.strip_prefix("+++ b/") {
                file.path = p.into();
            } else if line.starts_with("Binary files ") {
                file.binary = true;
            }
        } else if !line.trim().is_empty() {
            notes.push(line.trim().into());
        }
    }
    let files: Vec<Value> = files.iter().map(File::json).collect();
    json!({"files": files, "note": notes.join(" "), "cut": cut})
}

/// The path from `diff --git a/x b/x`: the b side (where the file is now).
fn git_path(rest: &str) -> String {
    match rest.rfind(" b/") {
        Some(i) => rest[i + 3..].into(),
        None => rest.trim_start_matches("a/").into(),
    }
}

#[cfg(test)]
#[path = "tests/test_diff.rs"]
mod tests;
