//! `bullpen prompt` on a terminal: the prompt an agent is at, read as `show` reads a task
//! (its question, its options and how to answer), from the JSON it prints when piped. A
//! `Target` is whose pane it is and how `answer` and `peek` name it: `BP-1`,
//! `--coordinator c1` or `--chief`, with `--repo` as it was given.

use bullpen_core::text::{rjust, shell_join, wrap};
use serde_json::Value;

pub struct Target {
    pub whose: String,
    pub named: Vec<String>,
}

pub fn lines(printed: &Value, target: &Target, cols: Option<i64>) -> Vec<String> {
    let mut out = vec![field("who", &target.whose)];
    let peek = peek(printed, target);
    let next = match printed["question"].as_str() {
        Some(question) => {
            out.push(field("question", question));
            let options = options(printed);
            let several = printed["several"].as_bool() == Some(true);
            let checked: Vec<&str> = printed["checked"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let mark = |k: &str| match (several, checked.contains(&k)) {
                (false, _) => "",
                (true, true) => "[x] ",
                (true, false) => "[ ] ",
            };
            out.extend(
                options
                    .iter()
                    .map(|(k, l)| format!("{}{k}. {}{l}", " ".repeat(11), mark(k))),
            );
            let keys: Vec<&str> = options.iter().map(|(k, _)| k.as_str()).collect();
            let answer = command("answer", &target.named);
            let id = printed["id"].as_str().unwrap_or("");
            let which = match several {
                true => format!("KEYS {}, as many as are chosen, joined by commas (1,3)", either(&keys)),
                false => format!("KEY {}", either(&keys)),
            };
            let key = if several { "KEYS" } else { "KEY" };
            format!("bullpen {answer} {key} --prompt {id}, with {which}; bullpen {peek} shows what it asks about")
        }
        None => {
            let typed = match printed["draft"].as_bool() {
                Some(true) => ", and something is typed in its input box",
                _ => "",
            };
            out.push(field("question", &format!("none on its screen now{typed}")));
            format!("bullpen {peek} shows its screen")
        }
    };
    let wrapped = match cols {
        Some(w) if w > 12 => wrap(&next, w - 12, 99),
        _ => vec![next],
    };
    out.push(field("next", &wrapped.join(&format!("\n{}", " ".repeat(11)))));
    out
}

fn either(keys: &[&str]) -> String {
    match keys.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
        _ => keys.join(""),
    }
}

fn field(name: &str, text: &str) -> String {
    format!("{}: {text}", rjust(name, 9))
}

fn options(printed: &Value) -> Vec<(String, String)> {
    let pair = |o: &Value| {
        let text = |v: &Value| v.as_str().unwrap_or("").to_string();
        (text(&o[0]), text(&o[1]))
    };
    printed["options"].as_array().into_iter().flatten().map(pair).collect()
}

fn peek(printed: &Value, target: &Target) -> String {
    let mut named = target.named.clone();
    if printed["who"] == "reviewer" {
        named.push("--review".into());
    }
    command("peek", &named)
}

fn command(name: &str, named: &[String]) -> String {
    let words: Vec<&str> = std::iter::once(name).chain(named.iter().map(String::as_str)).collect();
    shell_join(&words)
}

#[cfg(test)]
#[path = "tests/test_prompt_view.rs"]
mod tests;
