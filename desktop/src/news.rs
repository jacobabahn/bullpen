//! bullpen's news in a chat, read as bullpen web's page reads it (web/src/page/news.js): the
//! shapes of the lines news writes (cli/src/news/), a digest's heading and a row a line with
//! its repository, each line's kind, its words and the details taken from its end, a
//! coordinator's message to the chief as a quote, and the words cut into task IDs, `code` and
//! paths. news_view.rs draws them.

#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub head: Option<Head>,
    pub entries: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    pub raw: String,
    pub n: u64,
    pub since: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub repo: Option<String>,
    pub line: String,
    pub more: Vec<String>,
    pub raw: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Needs,
    Ready,
    Done,
    Started,
    Plain,
}

impl Kind {
    pub fn mark(self) -> &'static str {
        match self {
            Kind::Needs => "needs",
            Kind::Ready => "ready",
            Kind::Done => "finished",
            Kind::Started => "working",
            Kind::Plain => "done",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Quote {
        who: String,
        said: String,
    },
    Row {
        kind: Kind,
        words: String,
        details: Vec<String>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Bit {
    Text(String),
    Id(String),
    Code(String),
    Path(String),
}

pub fn shape(text: &str) -> Shape {
    let mut lines = text.split('\n');
    let first = lines.next().unwrap_or_default();
    let rest: Vec<&str> = lines.collect();
    let Some(head) = heading(first) else {
        let more = rest
            .iter()
            .map(|l| l.strip_prefix("  ").unwrap_or(l).to_string())
            .collect();
        let raw = std::iter::once(first)
            .chain(rest.iter().copied())
            .map(String::from)
            .collect();
        return Shape {
            head: None,
            entries: vec![Entry {
                repo: None,
                line: first.into(),
                more,
                raw,
            }],
        };
    };
    let mut entries: Vec<Entry> = vec![];
    for l in rest {
        if let Some(last) = entries.last_mut().filter(|_| l.starts_with("  ") || l.is_empty()) {
            if !l.is_empty() {
                last.more.push(l[2..].into());
            }
            last.raw.push(l.into());
            continue;
        }
        let (repo, line) = match l.split_once(": ") {
            Some((repo, line)) if !repo.is_empty() => (Some(repo.to_string()), line.to_string()),
            _ => (None, l.to_string()),
        };
        entries.push(Entry {
            repo,
            line,
            more: vec![],
            raw: vec![l.into()],
        });
    }
    Shape {
        head: Some(head),
        entries,
    }
}

fn heading(line: &str) -> Option<Head> {
    let rest = line.strip_prefix("news from ")?;
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    let n = rest[..digits].parse().ok()?;
    let rest = &rest[digits..];
    let rest = rest
        .strip_prefix(" repository since ")
        .or_else(|| rest.strip_prefix(" repositories since "))?;
    let since = rest.strip_suffix(':').filter(|s| !s.is_empty())?;
    Some(Head {
        raw: line.into(),
        n,
        since: since.into(),
    })
}

pub fn line(line: &str) -> Line {
    if let Some(q) = quote(line) {
        return q;
    }
    if !leads(line) {
        return Line::Row {
            kind: Kind::Plain,
            words: line.into(),
            details: vec![],
        };
    }
    let mut words = line.to_string();
    let mut details = vec![];
    if let Some((at, risk)) = risk(&words) {
        details.push(risk);
        words.truncate(at);
    }
    if let Some((at, path)) = findings(&words) {
        details.insert(0, format!("findings in {path}"));
        words.truncate(at);
    }
    if let Some((range, facts)) = facts(&words) {
        details.insert(0, facts);
        words.replace_range(range, "");
    }
    Line::Row {
        kind: kind(line),
        words,
        details,
    }
}

fn quote(line: &str) -> Option<Line> {
    let n = coordinator_at(line, 0)?;
    let rest = line[n..].strip_prefix(' ')?;
    let said = rest
        .strip_prefix("sent the chief: ")
        .or_else(|| rest.strip_prefix("answered the chief: "))?;
    Some(Line::Quote {
        who: line[..n].into(),
        said: said.into(),
    })
}

pub fn is_quote_note(line: &str) -> bool {
    let Some(inner) = line.strip_prefix('(').and_then(|l| l.strip_suffix("`)")) else {
        return false;
    };
    let Some(at) = inner.rfind("`bullpen chief replies R") else {
        return false;
    };
    let n = &inner[at + "`bullpen chief replies R".len()..];
    !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())
}

fn coordinator_at(line: &str, at: usize) -> Option<usize> {
    let rest = line[at..].strip_prefix('c')?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    (digits > 0).then_some(at + 1 + digits)
}

fn leads(line: &str) -> bool {
    if coordinator_at(line, 0).is_some_and(|n| line[n..].starts_with(' ')) {
        return true;
    }
    let mut at = 0;
    if line.starts_with("For the coordinator: ") {
        at = "For the coordinator: ".len();
    } else if let Some(rest) = line.strip_prefix("After ")
        && let Some(n) = id_at(rest, 0)
        && rest[n..].starts_with(": ")
    {
        at = "After ".len() + n + 2;
    }
    id_at(line, at).is_some_and(|n| ends_word(line, n))
}

fn id_at(text: &str, at: usize) -> Option<usize> {
    let b = text.as_bytes();
    let mut i = at;
    while i < b.len() && b[i].is_ascii_uppercase() {
        i += 1;
    }
    if i == at || b.get(i) != Some(&b'-') {
        return None;
    }
    let digits = b[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
    (digits > 0).then_some(i + 1 + digits)
}

fn word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

fn ends_word(text: &str, at: usize) -> bool {
    text.as_bytes().get(at).is_none_or(|&c| !word(c))
}

fn starts_word(text: &str, at: usize) -> bool {
    at == 0 || !word(text.as_bytes()[at - 1])
}

fn risk(words: &str) -> Option<(usize, String)> {
    let at = words.rfind(';')?;
    let risk = words[at..].strip_prefix("; ")?;
    risk.starts_with("risk: ").then(|| (at, risk.to_string()))
}

fn findings(words: &str) -> Option<(usize, String)> {
    let start = words
        .char_indices()
        .rfind(|(_, c)| c.is_whitespace())
        .map_or(0, |(i, c)| i + c.len_utf8());
    let path = &words[start..];
    let lead = &words[..start];
    (!path.is_empty() && lead.ends_with(": findings in ")).then(|| (start - ": findings in ".len(), path.to_string()))
}

fn facts(words: &str) -> Option<(std::ops::Range<usize>, String)> {
    let mut from = 0;
    while let Some(i) = words[from..].find(" (").map(|i| i + from) {
        from = i + 1;
        let inner = i + 2;
        let Some(close) = words[inner..].find(['(', ')']).map(|j| j + inner) else {
            continue;
        };
        if words.as_bytes()[close] != b')' {
            continue;
        }
        let after = &words[close + 1..];
        if after.is_empty() || after == "." || after.starts_with(", but ") {
            return Some((i..close + 1, words[inner..close].to_string()));
        }
    }
    None
}

fn kind(line: &str) -> Kind {
    if needs(line) {
        return Kind::Needs;
    }
    let Some(n) = id_at(line, 0) else {
        return Kind::Plain;
    };
    let rest = &line[n..];
    let word_after = |phrase: &str| rest.strip_prefix(phrase).is_some_and(|r| ends_word(r, 0));
    if word_after(" is ready") {
        Kind::Ready
    } else if ["accepted", "finished", "closed"]
        .iter()
        .any(|w| word_after(&format!(" {w}")))
        || auto_accepted(rest)
    {
        Kind::Done
    } else if word_after(" started") || word_after(" is working again") {
        Kind::Started
    } else {
        Kind::Plain
    }
}

fn needs(line: &str) -> bool {
    if ["needs the person", "asks for changes", "is blocked at a prompt"]
        .iter()
        .any(|w| line.contains(w))
        || line.starts_with("For the coordinator:")
    {
        return true;
    }
    line.match_indices("is at a ").any(|(i, m)| {
        let rest = &line[i + m.len()..];
        let run = rest.bytes().take_while(|&c| word(c) || c == b' ').count();
        rest[..run].contains("prompt")
    })
}

fn auto_accepted(rest: &str) -> bool {
    let Some(after) = rest.strip_prefix(" approved by review") else {
        return false;
    };
    ends_word(after, 0)
        && after
            .match_indices("auto-accepted")
            .any(|(i, m)| starts_word(after, i) && ends_word(after, i + m.len()))
}

pub fn is_diff(line: &str) -> bool {
    ["--- ", "+++ ", "@@ "].iter().any(|p| line.starts_with(p))
}

pub fn bits(text: &str) -> Vec<Bit> {
    let mut out = vec![];
    let mut plain = 0;
    let mut at = 0;
    while at < text.len() {
        let found = code_at(text, at)
            .map(|end| (end, Bit::Code(text[at + 1..end - 1].into())))
            .or_else(|| path_at(text, at).map(|end| (end, Bit::Path(text[at..end].into()))));
        match found {
            Some((end, bit)) => {
                ids(&text[plain..at], &mut out);
                out.push(bit);
                at = end;
                plain = end;
            }
            None => at += text[at..].chars().next().map_or(1, char::len_utf8),
        }
    }
    ids(&text[plain..], &mut out);
    out
}

fn code_at(text: &str, at: usize) -> Option<usize> {
    let rest = text[at..].strip_prefix('`')?;
    let len = rest.find(['`', '\n'])?;
    (len > 0 && rest[len..].starts_with('`')).then_some(at + 1 + len + 1)
}

fn path_char(c: u8) -> bool {
    word(c) || matches!(c, b'.' | b'@' | b'+' | b'~' | b'-')
}

fn path_at(text: &str, at: usize) -> Option<usize> {
    let b = text.as_bytes();
    if !matches!(b[at], b'~' | b'/') {
        return None;
    }
    if at > 0 && (word(b[at - 1]) || matches!(b[at - 1], b'.' | b'~' | b':' | b'/' | b'-')) {
        return None;
    }
    let run = |from: usize| from + b[from..].iter().take_while(|&&c| path_char(c)).count();
    let mut end = run(at + 1);
    let mut segments = 0;
    while b.get(end) == Some(&b'/') && b.get(end + 1).is_some_and(|&c| path_char(c)) {
        end = run(end + 1);
        segments += 1;
    }
    (segments > 0).then_some(end)
}

fn ids(text: &str, out: &mut Vec<Bit>) {
    let mut plain = 0;
    let mut at = 0;
    while at < text.len() {
        if starts_word(text, at)
            && let Some(end) = id_at(text, at).filter(|&end| ends_word(text, end))
        {
            if plain < at {
                out.push(Bit::Text(text[plain..at].into()));
            }
            out.push(Bit::Id(text[at..end].into()));
            at = end;
            plain = end;
            continue;
        }
        at += text[at..].chars().next().map_or(1, char::len_utf8);
    }
    if plain < text.len() {
        out.push(Bit::Text(text[plain..].into()));
    }
}

pub fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

#[cfg(test)]
#[path = "tests/test_news.rs"]
mod tests;
