//! The order the sidebar's sections are in, as bullpen web's page keeps it
//! (web/src/page/order.js): the server's, until the person moves one; then the order kept,
//! with a section not in it after the others and Quiet's last. A repository's only section
//! has the place of one of its own that went, and of those that went the latest 50 keep
//! theirs. It's kept in settings.rs's file, and the server's order keeps nothing.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::sections::Section;
use crate::settings;

const MISSED: usize = 50;
const KEY: &str = "order";

#[derive(Debug, Default)]
pub struct Order {
    places: Vec<(String, f64)>,
    file: Option<PathBuf>,
}

fn repo_of(key: &str) -> &str {
    key.rfind('/').map_or("", |at| &key[..at])
}

fn live(all: &[Section]) -> impl Iterator<Item = &Section> {
    all.iter().filter(|s| !s.quiet)
}

impl Order {
    pub fn kept_in(file: Option<PathBuf>) -> Order {
        let kept = file.as_deref().map(settings::read).and_then(|mut s| s.remove(KEY));
        let mut seen = HashSet::new();
        let places = kept
            .as_ref()
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|p| Some((p.get(0)?.as_str()?.to_string(), p.get(1)?.as_f64()?)))
            .filter(|(k, _)| seen.insert(k.clone()))
            .collect();
        Order { places, file }
    }

    fn places_now(&self, all: &[Section]) -> Vec<(String, f64)> {
        let mut out = self.places.clone();
        let has: HashSet<&str> = self.places.iter().map(|(k, _)| k.as_str()).collect();
        for s in all {
            let mine = repo_of(&s.key);
            if has.contains(s.key.as_str()) || all.iter().any(|x| x.key != s.key && repo_of(&x.key) == mine) {
                continue;
            }
            if let Some(place) = out.iter_mut().find(|(k, _)| repo_of(k) == mine) {
                place.0 = s.key.clone();
            }
        }
        out
    }

    pub fn shown(&self, all: &[Section]) -> Vec<usize> {
        let at: HashMap<String, usize> = self
            .places_now(all)
            .into_iter()
            .enumerate()
            .map(|(i, (k, _))| (k, i))
            .collect();
        let mut out: Vec<usize> = (0..all.len()).filter(|&i| !all[i].quiet).collect();
        out.sort_by_key(|&i| at.get(&all[i].key).copied().unwrap_or(at.len()));
        out.extend((0..all.len()).filter(|&i| all[i].quiet));
        out
    }

    pub fn changed(&self, all: &[Section]) -> bool {
        let shown = self.shown(all);
        (0..all.len())
            .filter(|&i| !all[i].quiet)
            .zip(shown)
            .any(|(a, b)| a != b)
    }

    pub fn put(&mut self, all: &[Section], key: &str, by: &str, after: bool, now: f64) {
        let mut list = self.places_now(all);
        let has: HashSet<String> = list.iter().map(|(k, _)| k.clone()).collect();
        list.extend(
            all.iter()
                .filter(|s| !has.contains(&s.key))
                .map(|s| (s.key.clone(), 0.0)),
        );
        let moving: HashSet<&str> = live(all).map(|s| s.key.as_str()).collect();
        let mut moved: Vec<(String, f64)> = list
            .iter()
            .filter(|(k, _)| moving.contains(k.as_str()))
            .cloned()
            .collect();
        let Some(from) = moved.iter().position(|(k, _)| k == key) else {
            return;
        };
        let it = moved.remove(from);
        let Some(to) = moved.iter().position(|(k, _)| k == by) else {
            return;
        };
        moved.insert(to + usize::from(after), it);
        let mut moved = moved.into_iter();
        let list = list
            .into_iter()
            .map(|p| {
                if moving.contains(p.0.as_str()) {
                    moved.next().unwrap_or(p)
                } else {
                    p
                }
            })
            .collect();
        self.keep_places(all, list, now);
    }

    fn keep_places(&mut self, all: &[Section], list: Vec<(String, f64)>, now: f64) {
        let here: HashSet<&str> = all.iter().map(|s| s.key.as_str()).collect();
        let mut gone: Vec<&(String, f64)> = list.iter().filter(|(k, _)| !here.contains(k.as_str())).collect();
        gone.sort_by(|a, b| b.1.total_cmp(&a.1));
        let over: HashSet<&str> = gone.iter().skip(MISSED).map(|(k, _)| k.as_str()).collect();
        let same = gone.is_empty() && list.len() == all.len() && list.iter().zip(all).all(|((k, _), s)| *k == s.key);
        self.places = if same {
            vec![]
        } else {
            list.iter()
                .filter(|(k, _)| !over.contains(k.as_str()))
                .map(|(k, at)| (k.clone(), if here.contains(k.as_str()) { now } else { *at }))
                .collect()
        };
        self.keep();
    }

    pub fn step(&mut self, all: &[Section], key: &str, down: bool, now: f64) -> bool {
        let shown: Vec<&str> = self
            .shown(all)
            .into_iter()
            .filter(|&i| !all[i].quiet)
            .map(|i| all[i].key.as_str())
            .collect();
        let Some(at) = shown.iter().position(|k| *k == key) else {
            return false;
        };
        let by = if down {
            shown.get(at + 1)
        } else {
            at.checked_sub(1).and_then(|i| shown.get(i))
        };
        let Some(by) = by.map(|b| b.to_string()) else {
            return false;
        };
        self.put(all, key, &by, down, now);
        true
    }

    pub fn reset(&mut self) {
        self.places.clear();
        self.keep();
    }

    fn keep(&self) {
        if let Some(file) = &self.file {
            let places: Vec<Value> = self.places.iter().map(|(k, at)| json!([k, at])).collect();
            let _ = settings::keep(file, KEY, Value::Array(places));
        }
    }
}

pub fn place_words(all: &[Section], shown: &[usize], key: &str) -> Option<String> {
    let live: Vec<&Section> = shown.iter().map(|&i| &all[i]).filter(|s| !s.quiet).collect();
    let at = live.iter().position(|s| s.key == key)?;
    let s = live[at];
    let name = s
        .coord
        .as_ref()
        .map_or(s.repo.clone(), |c| format!("{} {}", s.repo, c.target.id));
    Some(format!("{name}, {} of {}", at + 1, live.len()))
}

#[cfg(test)]
#[path = "tests/test_order.rs"]
mod tests;
