//! The Antigravity (`agy`) process that a command runs under, one of its hooks or a command it
//! runs: the nearest ancestor whose program is `agy`, with its command line and its folder,
//! which is its workspace. Read from Linux's /proc; elsewhere none is found.

use std::path::{Path, PathBuf};

const INTERPRETERS: [&str; 7] = ["sh", "bash", "dash", "zsh", "node", "python3", "python"];

#[derive(Debug, Clone, PartialEq)]
pub struct AgyProc {
    pub pid: u32,
    pub argv: Vec<String>,
    pub cwd: PathBuf,
}

pub fn above() -> Option<AgyProc> {
    let pids = crate::ancestors::above().into_iter().map(|(pid, _)| pid);
    pids.filter_map(|pid| u32::try_from(pid).ok())
        .find_map(|pid| of(Path::new("/proc"), pid))
}

pub fn of(proc: &Path, pid: u32) -> Option<AgyProc> {
    let dir = proc.join(pid.to_string());
    let argv = argv_of(&std::fs::read(dir.join("cmdline")).ok()?)?;
    let cwd = std::fs::read_link(dir.join("cwd")).ok()?;
    Some(AgyProc { pid, argv, cwd })
}

pub fn argv_of(cmdline: &[u8]) -> Option<Vec<String>> {
    let text = String::from_utf8_lossy(cmdline);
    let argv: Vec<String> = text
        .strip_suffix('\0')
        .unwrap_or(&text)
        .split('\0')
        .map(String::from)
        .collect();
    let name = |a: &String| Path::new(a).file_name().map(|n| n.to_string_lossy().into_owned());
    let script = argv
        .first()
        .and_then(name)
        .is_some_and(|n| INTERPRETERS.contains(&n.as_str()));
    let at = argv
        .iter()
        .take(1 + usize::from(script))
        .position(|a| name(a).as_deref() == Some("agy"))?;
    Some(argv[at..].to_vec())
}

#[cfg(test)]
#[path = "tests/test_agy_proc.rs"]
mod tests;
