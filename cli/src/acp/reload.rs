//! A running `bullpen acp` moving onto a rebuilt bullpen (docs/acp.md, A rebuilt bullpen).
//! T3 keeps its `bullpen acp` processes as long as their threads, and a build renames a
//! whole new program over the one they run (build.rs). Once that file is a new one (its
//! `ExeId` changed) and no build is running, the server stops at the next message that
//! comes while no run is going (server.rs), and the process execs the new program in
//! place: the same process, stdin and stdout, so T3 sees nothing and keeps its sessions.
//! What it carries over (`Carry`) is the sessions it knew and what it had read but not
//! handled, that message first, in a file named by `--carry`, which the new process reads
//! and removes. If the exec fails, the old program carries on with it.

use bullpen_core::paths::state;
use std::collections::HashMap;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExeId {
    dev: u64,
    ino: u64,
    len: u64,
    mtime: (i64, i64),
}

impl ExeId {
    /// The file at path, if it's a whole program (executable, not empty).
    pub fn of(path: &Path) -> Option<ExeId> {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let m = std::fs::metadata(path).ok()?;
        if !m.is_file() || m.len() == 0 || m.permissions().mode() & 0o111 == 0 {
            return None;
        }
        Some(ExeId {
            dev: m.dev(),
            ino: m.ino(),
            len: m.len(),
            mtime: (m.mtime(), m.mtime_nsec()),
        })
    }
}

/// The program a build replaces, and the file it was when last seen.
pub struct Program {
    pub path: PathBuf,
    seen: Mutex<Option<ExeId>>,
}

impl Program {
    pub fn at(path: PathBuf) -> Program {
        let seen = Mutex::new(ExeId::of(&path));
        Program { path, seen }
    }

    /// Is it a new whole program since it was last seen, with no build running? Says so
    /// once a change: a failed exec isn't tried again until the next build.
    pub fn rebuilt(&self, building: impl Fn() -> bool) -> bool {
        let Some(now) = ExeId::of(&self.path) else { return false };
        let Ok(mut seen) = self.seen.lock() else { return false };
        if *seen == Some(now) || building() {
            return false;
        }
        *seen = Some(now);
        true
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Carry {
    pub sessions: HashMap<String, PathBuf>,
    pub pending: Vec<u8>,
}

impl Carry {
    /// Its file: the sessions as a JSON line, then the bytes read but not handled.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let mut bytes = serde_json::to_vec(&self.sessions)?;
        bytes.push(b'\n');
        bytes.extend_from_slice(&self.pending);
        std::fs::write(path, bytes)
    }

    /// What the process before left at path, which goes; nothing when it can't be read.
    pub fn take(path: &Path) -> Carry {
        let bytes = std::fs::read(path).unwrap_or_default();
        let _ = std::fs::remove_file(path);
        let Some(end) = bytes.iter().position(|b| *b == b'\n') else {
            return Carry::default();
        };
        Carry {
            sessions: serde_json::from_slice(&bytes[..end]).unwrap_or_default(),
            pending: bytes[end + 1..].to_vec(),
        }
    }
}

fn carry_file() -> PathBuf {
    state().join(format!("acp-carry-{}", std::process::id()))
}

/// Exec the program as `bullpen acp --carry FILE`. Returns only when that failed, with why.
pub fn exec(program: &Path, carry: &Carry) -> std::io::Error {
    let file = carry_file();
    if let Err(e) = std::fs::create_dir_all(state()).and_then(|_| carry.save(&file)) {
        return e;
    }
    let err = std::process::Command::new(program)
        .arg("acp")
        .arg("--carry")
        .arg(&file)
        .exec();
    let _ = std::fs::remove_file(&file);
    err
}

#[cfg(test)]
#[path = "tests/test_reload.rs"]
mod tests;
