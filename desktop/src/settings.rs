//! What the app keeps across launches: a small JSON object in the platform's place for an
//! app's settings (`~/Library/Application Support/bullpen-desktop/settings.json` on a Mac,
//! `%APPDATA%` on Windows, `$XDG_CONFIG_HOME` or `~/.config` elsewhere). A file that's missing
//! or can't be read is an empty one.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

const FOLDER: &str = "bullpen-desktop";
const FILE: &str = "settings.json";

pub fn path() -> Option<PathBuf> {
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
    let home = env("HOME");
    let base = if cfg!(target_os = "macos") {
        home.map(|h| h.join("Library/Application Support"))
    } else if cfg!(windows) {
        env("APPDATA")
    } else {
        env("XDG_CONFIG_HOME").or_else(|| home.map(|h| h.join(".config")))
    };
    base.map(|b| b.join(FOLDER).join(FILE))
}

pub fn read(file: &Path) -> Map<String, Value> {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

pub fn keep(file: &Path, key: &str, value: Value) -> std::io::Result<()> {
    let mut all = read(file);
    all.insert(key.to_string(), value);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let part = file.with_extension("json.part");
    std::fs::write(&part, serde_json::to_string_pretty(&Value::Object(all))? + "\n")?;
    std::fs::rename(&part, file)
}

#[cfg(test)]
#[path = "tests/test_settings.rs"]
mod tests;
