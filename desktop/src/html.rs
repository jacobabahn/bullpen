//! What an agent said comes from the server as HTML (web/src/markdown.rs makes it, with a
//! few tags only), and Rune's `Markdown` reads Markdown: this turns the one into the other.
//! Text is escaped so nothing in it becomes markup that the server didn't make.

enum Node {
    Text(String),
    Tag {
        name: String,
        attrs: String,
        children: Vec<Node>,
    },
}

pub fn to_markdown(html: &str) -> String {
    let nodes = parse(html);
    let mut out = String::new();
    blocks(&nodes, &mut out);
    out.trim_end().to_string()
}

fn parse(html: &str) -> Vec<Node> {
    let mut stack: Vec<(String, String, Vec<Node>)> = vec![(String::new(), String::new(), vec![])];
    let mut rest = html;
    while !rest.is_empty() {
        let Some(lt) = rest.find('<') else {
            push(&mut stack, Node::Text(decode(rest)));
            break;
        };
        if lt > 0 {
            push(&mut stack, Node::Text(decode(&rest[..lt])));
        }
        let Some(gt) = rest[lt..].find('>') else {
            push(&mut stack, Node::Text(decode(&rest[lt..])));
            break;
        };
        let tag = &rest[lt + 1..lt + gt];
        rest = &rest[lt + gt + 1..];
        if let Some(name) = tag.strip_prefix('/') {
            close(&mut stack, name.trim());
        } else {
            let (name, attrs) = tag.split_once(' ').unwrap_or((tag, ""));
            stack.push((name.to_string(), attrs.to_string(), vec![]));
        }
    }
    while stack.len() > 1 {
        let name = stack.last().map(|s| s.0.clone()).unwrap_or_default();
        close(&mut stack, &name);
    }
    stack.pop().map(|s| s.2).unwrap_or_default()
}

fn push(stack: &mut [(String, String, Vec<Node>)], node: Node) {
    if let Some(top) = stack.last_mut() {
        top.2.push(node);
    }
}

fn close(stack: &mut Vec<(String, String, Vec<Node>)>, name: &str) {
    if !stack.iter().skip(1).any(|s| s.0 == name) {
        return;
    }
    while stack.len() > 1 {
        let (n, attrs, children) = stack.pop().unwrap_or_default();
        let done = n == name;
        push(
            stack,
            Node::Tag {
                name: n,
                attrs,
                children,
            },
        );
        if done {
            break;
        }
    }
}

fn decode(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

fn attr(attrs: &str, key: &str) -> Option<String> {
    let at = attrs.find(&format!("{key}=\""))? + key.len() + 2;
    let end = attrs[at..].find('"')? + at;
    Some(decode(&attrs[at..end]))
}

fn blocks(nodes: &[Node], out: &mut String) {
    let mut inline_run = String::new();
    for node in nodes {
        match node {
            Node::Tag { name, attrs, children } if is_block(name) => {
                flush(&mut inline_run, out);
                block(name, attrs, children, out);
            }
            other => inline(other, &mut inline_run),
        }
    }
    flush(&mut inline_run, out);
}

fn is_block(name: &str) -> bool {
    matches!(name, "p" | "pre" | "ul" | "ol" | "table")
}

fn flush(run: &mut String, out: &mut String) {
    if !run.trim().is_empty() {
        out.push_str(run.trim());
        out.push_str("\n\n");
    }
    run.clear();
}

fn block(name: &str, attrs: &str, children: &[Node], out: &mut String) {
    match name {
        "p" => {
            let mut text = String::new();
            children.iter().for_each(|c| inline(c, &mut text));
            out.push_str(text.trim());
            out.push_str("\n\n");
        }
        "pre" => {
            let code = plain(children);
            let fence = "`".repeat(longest_run(&code, '`').max(2) + 1);
            out.push_str(&format!("{fence}\n{}\n{fence}\n\n", code.trim_end_matches('\n')));
        }
        "ul" | "ol" => list(name == "ol", attrs, children, out),
        _ => table(children, out),
    }
}

fn list(ordered: bool, attrs: &str, children: &[Node], out: &mut String) {
    let mut n: usize = attr(attrs, "start").and_then(|s| s.parse().ok()).unwrap_or(1);
    for child in children {
        let Node::Tag {
            name, children: body, ..
        } = child
        else {
            continue;
        };
        if name != "li" {
            continue;
        }
        let marker = if ordered { format!("{n}. ") } else { "- ".to_string() };
        n += 1;
        let mut inner = String::new();
        blocks(body, &mut inner);
        let pad = " ".repeat(marker.len());
        for (i, line) in inner.trim_end().lines().enumerate() {
            if i == 0 {
                out.push_str(&marker);
            } else if !line.is_empty() {
                out.push_str(&pad);
            }
            out.push_str(line);
            out.push('\n');
        }
    }
    out.push('\n');
}

fn table(children: &[Node], out: &mut String) {
    let mut rows: Vec<Vec<String>> = vec![];
    collect_rows(children, &mut rows);
    let Some(head) = rows.first() else { return };
    let line = |cells: &[String]| format!("| {} |\n", cells.join(" | "));
    out.push_str(&line(head));
    out.push_str(&line(&vec!["---".to_string(); head.len()]));
    for row in &rows[1..] {
        out.push_str(&line(row));
    }
    out.push('\n');
}

fn collect_rows(nodes: &[Node], rows: &mut Vec<Vec<String>>) {
    for node in nodes {
        let Node::Tag { name, children, .. } = node else {
            continue;
        };
        if name == "tr" {
            let cells = children
                .iter()
                .filter_map(|c| match c {
                    Node::Tag { children, .. } => {
                        let mut text = String::new();
                        children.iter().for_each(|c| inline(c, &mut text));
                        Some(text.trim().replace('\n', " "))
                    }
                    Node::Text(_) => None,
                })
                .collect();
            rows.push(cells);
        } else {
            collect_rows(children, rows);
        }
    }
}

fn inline(node: &Node, out: &mut String) {
    match node {
        Node::Text(text) => out.push_str(&escape(text)),
        Node::Tag { name, attrs, children } => {
            let mut inner = String::new();
            children.iter().for_each(|c| inline(c, &mut inner));
            match name.as_str() {
                "strong" => out.push_str(&format!("**{inner}**")),
                "em" => out.push_str(&format!("*{inner}*")),
                "code" => out.push_str(&code_span(&plain(children))),
                "a" => match attr(attrs, "href") {
                    Some(href) => out.push_str(&format!("[{inner}](<{href}>)")),
                    None => out.push_str(&inner),
                },
                _ => out.push_str(&inner),
            }
        }
    }
}

fn plain(nodes: &[Node]) -> String {
    nodes
        .iter()
        .map(|n| match n {
            Node::Text(t) => t.clone(),
            Node::Tag { children, .. } => plain(children),
        })
        .collect()
}

fn code_span(code: &str) -> String {
    let ticks = "`".repeat(longest_run(code, '`') + 1);
    let pad = if code.starts_with('`') || code.ends_with('`') {
        " "
    } else {
        ""
    };
    format!("{ticks}{pad}{code}{pad}{ticks}")
}

fn longest_run(text: &str, ch: char) -> usize {
    let (mut best, mut now) = (0, 0);
    for c in text.chars() {
        now = if c == ch { now + 1 } else { 0 };
        best = best.max(now);
    }
    best
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut line_start = true;
    let mut digits = false;
    for c in text.chars() {
        let special = matches!(
            c,
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '|' | '~' | '!'
        ) || (line_start && matches!(c, '-' | '+' | '='))
            || (digits && matches!(c, '.' | ')'));
        if special {
            out.push('\\');
        }
        out.push(c);
        digits = (line_start || digits) && c.is_ascii_digit();
        line_start = c == '\n' || (line_start && c == ' ');
    }
    out
}

#[cfg(test)]
#[path = "tests/test_html.rs"]
mod tests;
