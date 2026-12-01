//! What Claude Code took as a paste, in the text of a message: it puts each in
//! `<pasted_content id="d536">` and `</pasted_content id="d536">` (the closing tag had no
//! ID before), words typed before and after it outside.

/// A part of a message: words, or what was pasted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part<'a> {
    Words(&'a str),
    Pasted(&'a str),
}

const OPEN: &str = "<pasted_content";
const PLAIN: &str = "</pasted_content>";

/// A message in parts, as written. A tag that isn't whole, or is never closed, is words.
pub fn split(text: &str) -> Vec<Part<'_>> {
    let mut out = vec![];
    let (mut rest, mut from) = (text, 0);
    while let Some(p) = rest[from..].find(OPEN).map(|p| p + from) {
        let Some((body, end)) = pasted(&rest[p..]) else {
            from = p + OPEN.len();
            continue;
        };
        out.push(Part::Words(&rest[..p]));
        out.push(Part::Pasted(body));
        (rest, from) = (&rest[p + end..], 0);
    }
    out.push(Part::Words(rest));
    out.retain(|p| !matches!(p, Part::Words("")));
    out
}

/// A message without the tags.
pub fn untagged(text: &str) -> String {
    let words = split(text).into_iter().map(|p| match p {
        Part::Words(t) | Part::Pasted(t) => t,
    });
    words.collect()
}

/// The paste that text starts with (at its opening tag): what's in it, and where its
/// closing tag ends. With an ID, the closing tag that has it too is the one.
fn pasted(text: &str) -> Option<(&str, usize)> {
    let body_at = text.find('>')? + 1;
    let id = text[OPEN.len()..body_at - 1].trim();
    if !(id.is_empty() || id.starts_with("id=\"") && id.ends_with('"')) {
        return None;
    }
    let body = &text[body_at..];
    let own = format!("</pasted_content {id}>");
    let find = |tag: &str| body.find(tag).map(|e| (&body[..e], body_at + e + tag.len()));
    find(&own).or_else(|| find(PLAIN))
}

#[cfg(test)]
#[path = "tests/test_pastes.rs"]
mod tests;
