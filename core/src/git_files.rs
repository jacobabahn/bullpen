//! Two of git's answers read from its files, as a run of git costs a command more than all the
//! rest it does: which repository a folder is in (`common_dir`), and whether a branch is on
//! origin (`has_branch_on`). Only the plain cases are answered. None means ask git: what it says
//! about the rest (GIT_DIR and its like set, a submodule, a bare repository, a folder of someone
//! else's, another filesystem, a symlinked .git, refs kept as reftable, a broken HEAD or ref, a
//! repository version other than 0) is its own, and so is every error.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

const STEERS: [&str; 6] = [
    "GIT_DIR",
    "GIT_COMMON_DIR",
    "GIT_WORK_TREE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_CEILING_DIRECTORIES",
    "GIT_DISCOVERY_ACROSS_FILESYSTEM",
];

pub fn common_dir(path: &Path) -> Option<PathBuf> {
    // SAFETY: geteuid only reads, and can't fail
    let me = unsafe { libc::geteuid() };
    if me == 0 || STEERS.iter().any(|k| std::env::var_os(k).is_some()) {
        return None;
    }
    let mine = |p: &Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.uid() == me);
    let start = path.canonicalize().ok()?;
    let dev = start.metadata().ok()?.dev();
    for dir in start.ancestors() {
        if dir.metadata().ok()?.dev() != dev {
            return None;
        }
        let git = dir.join(".git");
        let Ok(m) = std::fs::symlink_metadata(&git) else {
            if dir.join("HEAD").exists() {
                return None;
            }
            continue;
        };
        if m.uid() != me || !mine(dir) {
            return None;
        }
        if m.is_dir() {
            return is_git_dir(&git).then_some(git);
        }
        if !m.is_file() {
            return None;
        }
        let text = std::fs::read_to_string(&git).ok()?;
        let own = dir.join(text.strip_prefix("gitdir: ")?.trim_end_matches(['\n', '\r']));
        let up = std::fs::read_to_string(own.join("commondir")).ok()?;
        let common = own.join(up.trim_end_matches(['\n', '\r'])).canonicalize().ok()?;
        let whole = has_head(&own) && is_git_dir(&common) && mine(&own) && mine(&common);
        return whole.then_some(common);
    }
    None
}

fn is_git_dir(dir: &Path) -> bool {
    has_head(dir) && dir.join("objects").is_dir() && dir.join("refs").is_dir() && is_version_0(dir)
}

fn has_head(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("HEAD")).is_ok_and(|t| t.starts_with("ref: refs/") || is_sha(t.trim_end()))
}

fn is_version_0(dir: &Path) -> bool {
    let text = std::fs::read_to_string(dir.join("config")).unwrap_or_default();
    let said = text.lines().filter_map(|l| {
        let (k, v) = l.split_once('=')?;
        k.trim()
            .eq_ignore_ascii_case("repositoryformatversion")
            .then(|| v.trim())
    });
    said.collect::<Vec<_>>() == ["0"]
}

fn is_sha(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn has_branch_on(remote: &str, branch: &str, dir: &Path) -> Option<bool> {
    let name = format!("{remote}/{branch}");
    if !plain(&name) {
        return None;
    }
    let common = common_dir(dir)?;
    if common.join("reftable").exists() {
        return None;
    }
    let packed = match std::fs::read_to_string(common.join("packed-refs")) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(_) => return None,
    };
    let forms = ["", "refs/", "refs/tags/", "refs/heads/", "refs/remotes/"];
    let mut refs: Vec<String> = forms.iter().map(|f| format!("{f}{name}")).collect();
    refs.push(format!("refs/remotes/{name}/HEAD"));
    for r in refs {
        if let Ok(text) = std::fs::read_to_string(common.join(&r)) {
            return is_sha(text.trim_end()).then_some(true);
        }
        if packed.contains(&format!(" {r}\n")) {
            return Some(true);
        }
    }
    Some(false)
}

fn plain(name: &str) -> bool {
    let known = |b: u8| b.is_ascii_alphanumeric() || b"._-/".contains(&b);
    let parts = |p: &str| !p.is_empty() && !p.starts_with('.') && !p.ends_with('.') && !p.ends_with(".lock");
    let described = name
        .rsplit_once("-g")
        .is_some_and(|(_, h)| h.len() >= 4 && h.bytes().all(|b| b.is_ascii_hexdigit()));
    name.bytes().all(known)
        && !name.starts_with('-')
        && !name.contains("..")
        && name.split('/').all(parts)
        && !described
}

#[cfg(test)]
#[path = "tests/test_git_files.rs"]
mod tests;
