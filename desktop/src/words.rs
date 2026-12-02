//! A task row's words as bullpen web's page says them (web/src/page/sections.js's rowWords
//! and riskWords): the board's, without its keys and without what the mark already says,
//! and a ready one's risk apart. An age as the board says it ("now", "6m"), from the
//! server's times.

use crate::model::Row;

const KEY_DOES: [&str; 7] = [
    "resumes it",
    "starts it",
    "closes it, keeping the branch",
    "closes it",
    "shows its screen",
    "opens it",
    "tells it to continue",
];
const BY_ITSELF: &str = "Started by itself";

pub fn shown(r: &Row) -> bool {
    r.group == "needs" || waits_on(&r.words)
}

fn waits_on(words: &str) -> bool {
    after_itself(words).starts_with("Waits on ")
}

fn itself_len(words: &str) -> usize {
    let Some(rest) = words.strip_prefix(BY_ITSELF) else {
        return 0;
    };
    let rest_at = BY_ITSELF.len();
    let paren = rest
        .strip_prefix(" (")
        .and_then(|r| r.find(')').filter(|&i| !r[..i].contains(')')).map(|i| i + 3))
        .unwrap_or(0);
    if words[rest_at + paren..].starts_with(". ") {
        rest_at + paren + 2
    } else {
        0
    }
}

fn after_itself(words: &str) -> &str {
    &words[itself_len(words)..]
}

pub fn row_words(r: &Row) -> String {
    let mut words = without_keys(&r.words);
    if r.status == "needs" {
        words = needs_you(&words);
    }
    if r.status == "ready" {
        words = without_branch(&words);
    }
    let words = words.trim();
    match words.strip_suffix('.') {
        Some(rest) if !rest.ends_with('.') => rest.to_string(),
        _ => words.to_string(),
    }
}

fn sentence_start(words: &str, at: usize) -> bool {
    at == 0 || (words[..at].ends_with(' ') && words[..at - 1].ends_with(['.', '!', '?']))
}

fn without_keys(words: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    while at < words.len() {
        if sentence_start(words, at)
            && let Some(len) = key_hint(&words[at..])
        {
            at += len;
            continue;
        }
        let c = words[at..].chars().next().unwrap_or(' ');
        out.push(c);
        at += c.len_utf8();
    }
    out
}

fn key_hint(words: &str) -> Option<usize> {
    let key = words.chars().next()?;
    if !(key.is_ascii_lowercase() || key == '⏎') {
        return None;
    }
    let rest = words[key.len_utf8()..].strip_prefix(' ')?;
    let does = KEY_DOES.iter().find(|d| rest.starts_with(&format!("{d}.")))?;
    let len = key.len_utf8() + 1 + does.len() + 1;
    match &words[len..] {
        "" => Some(len),
        more if more.starts_with(' ') => Some(len + 1),
        _ => None,
    }
}

fn needs_you(words: &str) -> String {
    let itself = itself_len(words);
    let Some(rest) = words[itself..].strip_prefix("Needs you (") else {
        return words.to_string();
    };
    let Some(end) = rest.find("):") else {
        return words.to_string();
    };
    let after = &rest[end + 2..];
    let after = after.strip_prefix(' ').unwrap_or(after);
    format!("{}{}: {after}", &words[..itself], upper(&rest[..end]))
}

fn without_branch(words: &str) -> String {
    let mut at = 0;
    while let Some(i) = words[at..].find("Local branch") {
        let start = at + i;
        if sentence_start(words, start)
            && let Some(len) = branch_len(&words[start + "Local branch".len()..])
        {
            let end = start + "Local branch".len() + len;
            return format!("{}{}", &words[..start], upper(&words[end..]));
        }
        at = start + 1;
    }
    words.to_string()
}

fn branch_len(rest: &str) -> Option<usize> {
    let stop = |r: &str| {
        if r.starts_with(", ") {
            Some(2)
        } else if r == "." {
            Some(1)
        } else if r.starts_with(". ") {
            Some(2)
        } else {
            None
        }
    };
    if let Some(n) = stop(rest) {
        return Some(n);
    }
    let name = rest.strip_prefix(' ')?;
    let end = name.find(char::is_whitespace).unwrap_or(name.len());
    (1..=end)
        .filter(|&i| name.is_char_boundary(i))
        .find_map(|i| stop(&name[i..]).map(|n| 1 + i + n))
}

fn upper(words: &str) -> String {
    let mut c = words.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

pub fn risk_words(level: &str, why: &str, words: &str) -> (String, String) {
    let level = format!("{} risk", upper(level));
    let why = why.trim();
    let whole = format!("{level}: {why}");
    for said in [whole.as_str(), level.as_str()] {
        if why.is_empty() && said != level {
            continue;
        }
        let Some(i) = words.find(said) else { continue };
        let end = i + said.len();
        let after = &words[end..];
        let after = after
            .strip_prefix(". ")
            .or_else(|| after.strip_prefix('.'))
            .unwrap_or(after);
        if said == level && after.starts_with(':') {
            return (words[i..].to_string(), tidy(&words[..i]));
        }
        let rest: Vec<String> = [tidy(&words[..i]), tidy(after)]
            .into_iter()
            .filter(|r| !r.is_empty())
            .collect();
        return (said.to_string(), rest.join(". "));
    }
    (level, words.to_string())
}

fn tidy(words: &str) -> String {
    let words = words.trim();
    words.strip_suffix('.').unwrap_or(words).to_string()
}

pub fn ago(since: f64, now: f64) -> String {
    if since <= 0.0 {
        return String::new();
    }
    let secs = (now - since).max(0.0);
    for (unit, n) in [("d", 86400.0), ("h", 3600.0), ("m", 60.0)] {
        if secs >= n {
            return format!("{}{unit}", (secs / n).floor());
        }
    }
    "now".to_string()
}

pub fn seconds_of(time: &str) -> Option<f64> {
    let num = |a: usize, b: usize| time.get(a..b).and_then(|v| v.parse::<i64>().ok());
    let (y, mo, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (h, mi, sec) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    let rest = time.get(19..)?;
    let frac_len = rest
        .strip_prefix('.')
        .map_or(0, |r| 1 + r.chars().take_while(char::is_ascii_digit).count());
    let frac: f64 = format!("0{}", &rest[..frac_len]).parse().unwrap_or(0.0);
    let zone = &rest[frac_len..];
    let offset = match zone {
        "Z" | "z" | "" => 0,
        z if z.len() == 6 => {
            let sign = if z.starts_with('-') { -1 } else { 1 };
            sign * (z.get(1..3)?.parse::<i64>().ok()? * 3600 + z.get(4..6)?.parse::<i64>().ok()? * 60)
        }
        _ => return None,
    };
    let days = days_from_civil(y, mo, d);
    Some((days * 86400 + h * 3600 + mi * 60 + sec - offset) as f64 + frac)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

#[cfg(test)]
#[path = "tests/test_words.rs"]
mod tests;
