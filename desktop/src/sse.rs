//! Server-sent events, as `/events` sends them: lines of `event:`, `data:` and `id:`, an
//! event ending at a blank line. Fed one line at a time, it gives back each whole event.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub name: String,
    pub data: String,
    pub id: String,
}

#[derive(Default)]
pub struct Parser {
    name: String,
    data: Vec<String>,
    id: String,
}

impl Parser {
    pub fn line(&mut self, line: &str) -> Option<Event> {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() {
            return self.dispatch();
        }
        if line.starts_with(':') {
            return None;
        }
        let (field, value) = match line.split_once(':') {
            Some((f, v)) => (f, v.strip_prefix(' ').unwrap_or(v)),
            None => (line, ""),
        };
        match field {
            "event" => self.name = value.to_string(),
            "data" => self.data.push(value.to_string()),
            "id" => self.id = value.to_string(),
            _ => {}
        }
        None
    }

    fn dispatch(&mut self) -> Option<Event> {
        if self.data.is_empty() && self.name.is_empty() {
            return None;
        }
        let name = std::mem::take(&mut self.name);
        let data = std::mem::take(&mut self.data).join("\n");
        Some(Event {
            name: if name.is_empty() { "message".into() } else { name },
            data,
            id: self.id.clone(),
        })
    }
}

#[cfg(test)]
#[path = "tests/test_sse.rs"]
mod tests;
