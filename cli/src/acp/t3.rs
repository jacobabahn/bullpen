//! Which T3 bullpen talks to (docs/acp.md, How it works): the `t3` it runs, `$BULLPEN_T3`
//! if set, else the version T3's service runs (`runtime/service-state.json` in T3's home,
//! `$T3CODE_HOME` or `~/.t3`), as the `t3` on PATH may be an old launcher; and the
//! provider its threads are made on, the instance in T3's settings (`providerInstances`
//! in `userdata/settings.json`) whose local command is a `bullpen` with the argument
//! `acp`. `bullpen acp setup --check` and the mirror both ask `provider`, so they agree:
//! none, one that is turned off, or the one to use.

use bullpen_core::json::{read_obj, s, Obj};
use bullpen_core::paths::user_home;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const T3_TIMEOUT: u64 = 30;

#[derive(Clone, Debug, PartialEq)]
pub enum Provider {
    Missing,
    Disabled(String),
    Ready(String),
}

impl Provider {
    pub fn why(&self) -> String {
        match self {
            Provider::Missing => {
                "T3 has no provider that runs `bullpen acp`. Add one in T3 Code: Settings → Providers → Add → Local ACP command, with bullpen's path (`bullpen acp setup` prints it) as the command and `acp` as its argument.".into()
            }
            Provider::Disabled(id) => {
                format!("T3's provider \"{id}\" runs `bullpen acp` but is turned off. Turn it on in T3 Code: Settings → Providers.")
            }
            Provider::Ready(id) => format!("T3's provider \"{id}\" runs `bullpen acp`."),
        }
    }
}

pub fn t3_home() -> PathBuf {
    match std::env::var_os("T3CODE_HOME") {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => PathBuf::from(user_home()).join(".t3"),
    }
}

pub fn program() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("BULLPEN_T3").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    let runtime = t3_home().join("runtime");
    let st = read_obj(&runtime.join("service-state.json")).ok().flatten()?;
    let version = s(&st, "activeVersion");
    let t3 = runtime.join("versions").join(version).join("t3");
    (!version.is_empty() && t3.is_file()).then_some(t3)
}

pub fn run(args: &[&str]) -> Option<String> {
    ran(args).ok()
}

pub fn ran(args: &[&str]) -> Result<String, String> {
    let done = call(args)?;
    match done.ok() {
        true => Ok(done.stdout),
        false => Err(failure(&done)),
    }
}

pub fn ran_unless(args: &[&str], fine: &[&str]) -> Result<(), String> {
    let done = call(args)?;
    let said = |f: &&str| done.stdout.contains(f) || done.stderr.contains(f);
    match done.ok() || fine.iter().any(said) {
        true => Ok(()),
        false => Err(failure(&done)),
    }
}

fn call(args: &[&str]) -> Result<bullpen_core::proc::Done, String> {
    let mut cmd = Command::new(program().ok_or("no `t3` found")?);
    cmd.args(args);
    bullpen_core::proc::quiet(cmd, T3_TIMEOUT).map_err(|e| e.to_string())
}

fn failure(done: &bullpen_core::proc::Done) -> String {
    let said = [&done.stderr, &done.stdout].into_iter().flat_map(|t| t.lines().rev());
    let last = said.map(str::trim).find(|l| !l.is_empty());
    format!("`t3` failed ({}): {}", done.code, last.unwrap_or("it said nothing"))
}

pub fn provider() -> Provider {
    let settings = read_obj(&t3_home().join("userdata/settings.json")).ok().flatten();
    of(&settings.unwrap_or_default())
}

pub fn of(settings: &Obj) -> Provider {
    let instances = settings.get("providerInstances").and_then(Value::as_object);
    let ours: Vec<(&String, bool)> = instances
        .into_iter()
        .flatten()
        .filter(|(_, p)| runs_bullpen_acp(p))
        .map(|(id, p)| (id, p.get("enabled").and_then(Value::as_bool).unwrap_or(true)))
        .collect();
    if let Some((id, _)) = ours.iter().find(|(_, on)| *on) {
        return Provider::Ready(id.to_string());
    }
    ours.first()
        .map_or(Provider::Missing, |(id, _)| Provider::Disabled(id.to_string()))
}

fn runs_bullpen_acp(instance: &Value) -> bool {
    let config = &instance["config"];
    let command = config["commandPath"].as_str().unwrap_or("");
    let args: Vec<&str> = config["commandArgs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    Path::new(command).file_name().is_some_and(|n| n == "bullpen") && args == ["acp"]
}

#[cfg(test)]
#[path = "tests/test_t3.rs"]
mod tests;
