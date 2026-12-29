//! Changing the name of a key, wherever the text writes it.
//!
//! One table can be named in many places: in its header, in the headers of
//! the tables inside it and in each dotted key. toml_edit remembers only one
//! of them, so the text is gone through here. It was parsed before, so it is
//! known to be valid TOML.

use std::ops::Range;

use toml_edit::Key;

use super::{checked, item_at, parse, splice, steps};

/// Give the key at `path` the name `new`. The error says why not.
pub(in super::super) fn rename(text: &str, path: &[&str], new: &str) -> Result<String, String> {
    let document = parse(text)?;
    let all = steps(path);
    if item_at(&document, &all).is_none() {
        return Err("there is no such key".into());
    }
    let (old, parent) = path.split_last().ok_or("the key has no name")?;
    if *old == new {
        return Ok(text.into());
    }
    let mut taken = path.to_vec();
    taken[parent.len()] = new;
    if item_at(&document, &steps(&taken)).is_some() {
        return Err(format!("`{}` is there already", Key::new(new)));
    }
    let mut scan = Scan {
        text,
        at: 0,
        path,
        found: Vec::new(),
    };
    scan.file();
    let name = Key::new(new).to_string();
    let mut result = text.to_string();
    for place in scan.found.into_iter().rev() {
        result = splice(&result, place, &name);
    }
    let result = checked(result)?;
    // A guard against a place that was missed or one too many.
    let value = |text: &str| {
        let text = text.trim_start_matches(super::BOM);
        toml::from_str::<toml::Table>(text).map_err(|e| e.message().to_string())
    };
    if format!("{:?}", renamed(value(text)?, path, new)) != format!("{:?}", value(&result)?) {
        return Err("the file is written in a way that cannot be renamed".into());
    }
    Ok(result)
}

/// `table` with the key at `path` under its new name, in the same order.
fn renamed(table: toml::Table, path: &[&str], new: &str) -> toml::Table {
    let entry = |(name, value): (String, toml::Value)| match path {
        [last] if name == *last => (new.into(), value),
        [first, rest @ ..] if name == *first => match value {
            toml::Value::Table(inner) => (name, renamed(inner, rest, new).into()),
            value => (name, value),
        },
        _ => (name, value),
    };
    table.into_iter().map(entry).collect()
}

struct Scan<'a> {
    text: &'a str,
    at: usize,
    path: &'a [&'a str],
    /// Where the last name of `path` is written.
    found: Vec<Range<usize>>,
}

impl Scan<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn starts_with(&self, what: &[u8]) -> bool {
        let rest = self.text.as_bytes().get(self.at..);
        rest.is_some_and(|rest| rest.starts_with(what))
    }

    /// Go past spaces, line ends, comments and a byte order mark.
    fn space(&mut self) {
        loop {
            match self.peek() {
                Some(b' ' | b'\t' | b'\r' | b'\n' | 0xEF | 0xBB | 0xBF) => self.at += 1,
                Some(b'#') => {
                    while self.peek().is_some_and(|c| c != b'\n') {
                        self.at += 1;
                    }
                }
                _ => return,
            }
        }
    }

    /// Take `what` if it is next, after any space.
    fn take(&mut self, what: u8) -> bool {
        self.space();
        let next = self.peek() == Some(what);
        self.at += usize::from(next);
        next
    }

    fn file(&mut self) {
        let mut table = Vec::new();
        loop {
            self.space();
            if self.peek().is_none() {
                return;
            }
            if self.take(b'[') {
                self.take(b'[');
                table = self.key(&[]);
                self.take(b']');
                self.take(b']');
            } else {
                let key = self.key(&table);
                self.take(b'=');
                self.value(&key);
            }
        }
    }

    /// Read a key in the table `prefix`, and give its whole path.
    fn key(&mut self, prefix: &[String]) -> Vec<String> {
        let mut path = prefix.to_vec();
        loop {
            self.space();
            let start = self.at;
            if matches!(self.peek(), Some(b'"' | b'\'')) {
                self.string();
            } else {
                while self
                    .peek()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
                {
                    self.at += 1;
                }
            }
            let written = self.text.get(start..self.at).unwrap_or_default();
            let name = Key::parse(written).ok().and_then(|key| {
                let first = key.first()?;
                Some(first.get().to_string())
            });
            path.push(name.unwrap_or_default());
            if path.len() == self.path.len() && path.iter().eq(self.path.iter()) {
                self.found.push(start..self.at);
            }
            if !self.take(b'.') {
                return path;
            }
        }
    }

    /// Go past the value of the key `path`.
    fn value(&mut self, path: &[String]) {
        self.space();
        match self.peek() {
            Some(b'{') => {
                self.at += 1;
                while !self.take(b'}') && self.peek().is_some() {
                    if !self.take(b',') {
                        let key = self.key(path);
                        self.take(b'=');
                        self.value(&key);
                    }
                }
            }
            Some(b'[') => {
                self.at += 1;
                // No path leads into a list: a key in one is longer than any
                // that is looked for.
                let inside = vec![String::new(); self.path.len()];
                while !self.take(b']') && self.peek().is_some() {
                    if !self.take(b',') {
                        self.value(&inside);
                    }
                }
            }
            Some(b'"' | b'\'') => self.string(),
            _ => {
                while self
                    .peek()
                    .is_some_and(|c| !matches!(c, b',' | b']' | b'}' | b'#' | b'\r' | b'\n'))
                {
                    self.at += 1;
                }
            }
        }
    }

    /// Go past a string of any of the four kinds.
    fn string(&mut self) {
        let Some(quote) = self.peek() else { return };
        let three = [quote; 3];
        let is_long = self.starts_with(&three);
        self.at += if is_long { 3 } else { 1 };
        while let Some(c) = self.peek() {
            if c == b'\\' && quote == b'"' {
                self.at += 2;
            } else if is_long && self.starts_with(&three) {
                // Up to two more quotes belong to the string.
                while self.peek() == Some(quote) {
                    self.at += 1;
                }
                return;
            } else {
                self.at += 1;
                if !is_long && c == quote {
                    return;
                }
            }
        }
    }
}
