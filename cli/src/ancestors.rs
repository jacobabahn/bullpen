//! The processes above this one, each with when it started, so that a process given the
//! ID of one that ended isn't taken for it. From /proc on Linux, proc_pidinfo on macOS;
//! anywhere else, or where a process can't be read, nothing.

/// How far up it looks: a process tree is never this deep.
const DEEPEST: usize = 64;

/// The process pid's parent, and when pid started: a text that differs for another
/// process with the same ID (a restart of the machine included).
#[cfg(target_os = "linux")]
fn read(pid: i64) -> Option<(i64, String)> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").ok()?;
    parent_and_start(&stat).map(|(parent, ticks)| (parent, format!("{} {ticks}", boot.trim())))
}

/// The parent and the start (in ticks since boot) that a /proc/PID/stat says. The name
/// may have spaces and brackets in it: the rest is after its last bracket.
#[cfg(target_os = "linux")]
fn parent_and_start(stat: &str) -> Option<(i64, u64)> {
    let fields: Vec<&str> = stat.rsplit_once(')')?.1.split_whitespace().collect();
    Some((fields.get(1)?.parse().ok()?, fields.get(19)?.parse().ok()?))
}

#[cfg(target_os = "macos")]
fn read(pid: i64) -> Option<(i64, String)> {
    // SAFETY: all zeroes is a proc_bsdinfo (numbers and arrays of them)
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
    let to = (&mut info as *mut libc::proc_bsdinfo).cast::<libc::c_void>();
    // SAFETY: proc_pidinfo writes at most size bytes to info
    let got = unsafe { libc::proc_pidinfo(pid as libc::c_int, libc::PROC_PIDTBSDINFO, 0, to, size) };
    let started = format!("{}.{:06}", info.pbi_start_tvsec, info.pbi_start_tvusec);
    (got == size).then(|| (i64::from(info.pbi_ppid), started))
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn read(_pid: i64) -> Option<(i64, String)> {
    None
}

/// When the process started; None when it can't be read (it's gone).
pub fn started(pid: i64) -> Option<String> {
    read(pid).map(|(_, started)| started)
}

/// The processes above this one, nearest first: (ID, when it started).
pub fn above() -> Vec<(i64, String)> {
    let mut out = Vec::new();
    let mut pid = i64::from(std::os::unix::process::parent_id());
    while pid > 1 && out.len() < DEEPEST {
        let Some((parent, started)) = read(pid) else { break };
        out.push((pid, started));
        pid = parent;
    }
    out
}

#[cfg(test)]
#[path = "tests/test_ancestors.rs"]
mod tests;
