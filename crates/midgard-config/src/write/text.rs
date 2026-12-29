//! Changing one key in a TOML text.
//!
//! toml_edit only says where things stand. The change is made in the text
//! itself, so what is not touched stays byte for byte. Writing the text out
//! again with toml_edit would not do: it turns Windows line ends into Unix
//! ones, and it moves dotted keys of one table together.
//!
//! A path is the names that lead to a key: the tables, then the key itself.
//! One name alone is a key at the top of the file.
//!
//! A table is written in one of three ways: in braces, as dotted keys, or
//! under a header of its own. The last two have no value to replace, so they
//! are changed key by key and removed line by line ([`table`]). [`list`]
//! changes single items, and [`rename`] the name of a key.

use std::ops::Range;

use toml::de::DeTable;
use toml_edit::{Document, Item, Key, TableLike, Value};

mod list;
mod rename;
mod table;

pub(super) use list::{insert_item, remove_item, set_item};
pub(super) use rename::rename;

/// One step of a path: the name of a key, or the number of a table in a list
/// of tables.
#[derive(Clone, Copy)]
enum Step<'a> {
    Name(&'a str),
    Item(usize),
}

fn steps<'a>(path: &[&'a str]) -> Vec<Step<'a>> {
    path.iter().map(|name| Step::Name(name)).collect()
}

/// The names on the path, without the numbers.
fn names<'a>(path: &[Step<'a>]) -> Vec<&'a str> {
    let name = |step: &Step<'a>| match *step {
        Step::Name(name) => Some(name),
        Step::Item(_) => None,
    };
    path.iter().filter_map(name).collect()
}

/// What stands at `path`, if anything. A path ends with a name.
fn item_at<'a>(document: &'a Document<&str>, path: &[Step]) -> Option<&'a Item> {
    let mut table: &dyn TableLike = document.as_table();
    let mut steps = path.iter().peekable();
    while let Some(Step::Name(name)) = steps.next() {
        let item = table.get(name).filter(|item| !item.is_none())?;
        match steps.peek() {
            None => return Some(item),
            Some(Step::Item(index)) => {
                table = item.as_array_of_tables()?.get(*index)?;
                steps.next();
            }
            Some(Step::Name(_)) => table = item.as_table_like()?,
        }
    }
    None
}

/// Whether this is a table that has no value to replace.
fn is_open_table(item: &Item) -> bool {
    match item {
        Item::Table(_) => true,
        Item::Value(Value::InlineTable(t)) => t.is_dotted(),
        _ => false,
    }
}

/// Give the key at `path` a value, which is TOML. The error says what is in
/// the way.
///
/// A table that is written as dotted keys or under a header takes a table as
/// its value, key by key, and so does a list of tables with a list of tables.
pub(super) fn set(text: &str, path: &[&str], value: &str) -> Result<String, String> {
    set_at(text, &steps(path), value)
}

fn set_at(text: &str, path: &[Step], value: &str) -> Result<String, String> {
    let document = parse(text)?;
    match item_at(&document, path) {
        Some(item) if is_open_table(item) => {
            let pairs = table::pairs(value).ok_or("it is a table")?;
            return table::merge(text, path, &pairs);
        }
        Some(Item::ArrayOfTables(_)) => {
            let tables = table::list_of_pairs(value).ok_or("it is a list of tables")?;
            return table::merge_list(text, path, &tables);
        }
        _ => {}
    }
    let new = match find(&document, path)? {
        Found::Value { value: old, .. } if same(&text[old.clone()], value) => text.to_string(),
        Found::Value { value: old, .. } => splice(text, old, value),
        // A key at the top of the file, above the tables.
        Found::Missing { body, .. } if path.len() == 1 => {
            let line = format!("{} = {value}", dotted(&names(path)));
            match body.entries(text).last() {
                Some(last) => insert_line(text, line_end(text, last.end), &line),
                None => insert_above_tables(text, &line),
            }
        }
        Found::Missing { body, table, depth } => {
            let line = |path: &[Step]| format!("{} = {value}", dotted(&names(path)));
            // A new line only where the table is written as lines. A nested
            // table that is missing altogether gets a header of its own, as a
            // user would write it.
            let fits = table.is_dotted() || depth + 1 == path.len();
            match body.shape {
                Shape::Braces(ref braces) => {
                    let line = line(&path[body.depth..]);
                    match body.entries(text).last() {
                        Some(last) => insert(text, last.end, &format!(", {line}")),
                        None => {
                            let at = braces.start + 1;
                            let end = if text[at..].starts_with('}') { " " } else { "" };
                            insert(text, at, &format!(" {line}{end}"))
                        }
                    }
                }
                Shape::Lines(ref header) if fits && (header.is_some() || table.is_dotted()) => {
                    // The keys of a dotted table stay together.
                    let group = names(&path[body.depth..depth]);
                    let entries = body.entries(text);
                    let last = entries.iter().rfind(|entry| entry.is_in(&group));
                    let (after, indent) = match (last, header) {
                        (Some(last), _) => (last.end, indent(text, last.start)),
                        (None, Some(header)) => (header.end, ""),
                        (None, None) => (0, ""),
                    };
                    let line = format!("{indent}{}", line(&path[body.depth..]));
                    insert_line(text, line_end(text, after), &line)
                }
                Shape::Lines(_) => {
                    // A new header at the end would belong to the last table
                    // of a list, not to the one that is meant.
                    if path.iter().any(|step| matches!(step, Step::Item(_))) {
                        return Err("a table in this list has no place for the key".into());
                    }
                    let (key, table) = path.split_last().ok_or("the key has no name")?;
                    let mut new = text.to_string();
                    let end = newline(text);
                    if !text.trim_start_matches(BOM).trim().is_empty() {
                        if !new.ends_with('\n') {
                            new.push_str(end);
                        }
                        if !new.ends_with(&format!("\n{end}")) {
                            new.push_str(end);
                        }
                    }
                    let header = format!("[{}]", dotted(&names(table)));
                    new + &header + end + &line(std::slice::from_ref(key)) + end
                }
            }
        }
    };
    checked(new)
}

/// Remove the key at `path`, or the table or list of tables with all that is
/// in it. No such key is no error.
pub(super) fn remove(text: &str, path: &[&str]) -> Result<String, String> {
    remove_at(text, &steps(path))
}

fn remove_at(text: &str, path: &[Step]) -> Result<String, String> {
    let document = parse(text)?;
    match item_at(&document, path) {
        // Dotted keys inside braces: one by one.
        Some(Item::Value(Value::InlineTable(inner))) if inner.is_dotted() => {
            let mut new = text.to_string();
            for (name, _) in inner.iter() {
                new = remove_at(&new, &[path, &[Step::Name(name)]].concat())?;
            }
            return Ok(new);
        }
        Some(item @ (Item::Table(_) | Item::ArrayOfTables(_))) => {
            return checked(table::cut(text, &table::cuts(text, item)));
        }
        _ => {}
    }
    let Found::Value { value, body } = find(&document, path)? else {
        return Ok(text.into());
    };
    let entries = body.entries(text);
    let index = entries
        .iter()
        .position(|entry| entry.end == value.end)
        .ok_or("the key was not found again")?;
    let Entry { start, end, .. } = entries[index];
    let new = match body.shape {
        Shape::Lines(_) => cut_line(text, start, end),
        Shape::Braces(_) => {
            let comma = comma_after(text, end);
            let before = index.checked_sub(1).map(|i| entries[i].end);
            if let Some(comma) = comma {
                let gap = &text[end..comma];
                let gap = if gap.contains('#') { gap } else { "" };
                let spaces = blanks(&text[comma + 1..]);
                splice(text, start..comma + 1 + spaces, gap)
            } else {
                let start = start - indent(text, start).len();
                let without = splice(text, start..end, "");
                // The comma before it stands before `start`, so its place is
                // the same in the new text.
                match before.and_then(|end| comma_after(text, end)) {
                    Some(comma) => splice(&without, comma..comma + 1, ""),
                    None => without,
                }
            }
        }
    };
    checked(new)
}

/// Cut what stands from `start`, the first thing on its line, to `end`. The
/// line goes with it, unless a comment is left on it.
fn cut_line(text: &str, start: usize, end: usize) -> String {
    let line_end = line_end(text, end);
    let comment = text[end..line_end].trim_start_matches([' ', '\t']);
    if comment.starts_with('#') {
        splice(text, start..line_end - comment.len(), "")
    } else {
        splice(text, start - indent(text, start).len()..line_end, "")
    }
}

/// Where the first thing on the line of `at` starts.
fn first_on_line(text: &str, at: usize) -> usize {
    let line = text[..at].rfind('\n').map_or(0, |at| at + 1);
    let line = line + blanks(&text[line..]);
    let bom = text[line..].starts_with(BOM);
    line + if bom { BOM.len_utf8() } else { 0 }
}

const BOM: char = '\u{feff}';

fn parse(text: &str) -> Result<Document<&str>, String> {
    Document::parse(text).map_err(|e| e.message().to_string())
}

/// The apps read the file with another crate than the one that edits it, so
/// ask both: toml_edit, for one, takes no integer above `i64::MAX`, and a
/// file with one could never be saved again.
fn checked(text: String) -> Result<String, String> {
    let read = DeTable::parse(&text).map(drop);
    read.map_err(|e| e.message().to_string())
        .and_then(|()| parse(&text).map(drop))
        .map_err(|e| format!("the file would not be valid: {e}"))?;
    Ok(text)
}

/// Whether two values say the same in different spellings.
fn same(a: &str, b: &str) -> bool {
    let value = |text: &str| toml::from_str::<toml::Table>(&format!("v = {text}"));
    matches!((value(a), value(b)), (Ok(a), Ok(b)) if a == b)
}

/// A place in the text that holds keys: the top of the file, a table with a
/// header, or an inline table. A table made by dotted keys has none of its own.
struct Body<'a> {
    table: &'a dyn TableLike,
    /// How many names of the path lead here.
    depth: usize,
    shape: Shape,
}

enum Shape {
    /// One key on each line, under this header. `None`: the top of the file,
    /// or a table that only the headers of its nested tables name.
    Lines(Option<Range<usize>>),
    /// `{ a = 1, b = 2 }`.
    Braces(Range<usize>),
}

/// One `key = value`.
struct Entry<'a> {
    /// The names, from the body on.
    names: Vec<&'a Key>,
    /// Where the first name starts.
    start: usize,
    /// Where the value ends.
    end: usize,
}

impl Entry<'_> {
    fn is_in(&self, group: &[&str]) -> bool {
        let names = self.names.iter().map(|name| name.get());
        names.take(group.len()).eq(group.iter().copied())
    }
}

impl<'a> Body<'a> {
    /// In the order of the text.
    fn entries(&self, text: &str) -> Vec<Entry<'a>> {
        let mut entries: Vec<_> = self
            .table
            .get_values()
            .into_iter()
            .filter_map(|(names, value)| {
                Some(Entry {
                    // The last name. toml_edit does not say where the first
                    // one is when dotted keys share it.
                    start: names.last()?.span()?.start,
                    end: value.span()?.end,
                    names,
                })
            })
            .collect();
        entries.sort_by_key(|entry| entry.start);
        match &self.shape {
            Shape::Lines(_) => {
                for entry in &mut entries {
                    entry.start = first_on_line(text, entry.start);
                }
            }
            Shape::Braces(braces) => {
                let mut after = braces.start + 1;
                for entry in &mut entries {
                    let comma = comma_after(text, after).map_or(after, |comma| comma + 1);
                    entry.start = skip_space(text, comma);
                    after = entry.end;
                }
            }
        }
        entries
    }
}

enum Found<'a> {
    Value {
        value: Range<usize>,
        body: Body<'a>,
    },
    /// `table` is the last one on the path that exists, after `depth` names.
    Missing {
        body: Body<'a>,
        table: &'a dyn TableLike,
        depth: usize,
    },
}

fn find<'a>(document: &'a Document<&str>, path: &[Step]) -> Result<Found<'a>, String> {
    let mut table: &dyn TableLike = document.as_table();
    let mut body = Body {
        table,
        depth: 0,
        shape: Shape::Lines(None),
    };
    let mut depth = 0;
    while let Some(Step::Name(name)) = path.get(depth) {
        let is_last = depth + 1 == path.len();
        let braces = |value: &Value| value.span().ok_or("a value has no place");
        match table.get(name) {
            None | Some(Item::None) => return Ok(Found::Missing { body, table, depth }),
            Some(Item::Table(_)) if is_last => return Err("it is a table".into()),
            Some(Item::Value(Value::InlineTable(t))) if is_last && t.is_dotted() => {
                return Err("it is a table".into());
            }
            Some(Item::ArrayOfTables(_)) if is_last => {
                return Err("it is a list of tables".into());
            }
            Some(Item::Value(value)) if is_last => {
                let value = braces(value)?;
                return Ok(Found::Value { value, body });
            }
            Some(Item::Table(inner)) => {
                table = inner;
                if !inner.is_dotted() {
                    let header = inner.span().filter(|_| !inner.is_implicit());
                    body = Body {
                        table,
                        depth: depth + 1,
                        shape: Shape::Lines(header),
                    };
                }
            }
            Some(Item::Value(value @ Value::InlineTable(inner))) => {
                table = inner;
                if !inner.is_dotted() {
                    body = Body {
                        table,
                        depth: depth + 1,
                        shape: Shape::Braces(braces(value)?),
                    };
                }
            }
            Some(item @ (Item::Value(_) | Item::ArrayOfTables(_))) => {
                let inner = match (item, path.get(depth + 1)) {
                    (Item::ArrayOfTables(list), Some(Step::Item(index))) => list.get(*index),
                    _ => None,
                };
                let Some(inner) = inner else {
                    let path = dotted(&names(&path[..=depth]));
                    return Err(format!("{path} is not a table"));
                };
                table = inner;
                depth += 1;
                body = Body {
                    table,
                    depth: depth + 1,
                    shape: Shape::Lines(inner.span()),
                };
            }
        }
        depth += 1;
    }
    Err("the key has no name".into())
}

/// The names as one TOML key, with quotes where they need them.
fn dotted(names: &[&str]) -> String {
    let names: Vec<_> = names.iter().map(|n| Key::new(*n).to_string()).collect();
    names.join(".")
}

fn splice(text: &str, range: Range<usize>, new: &str) -> String {
    [&text[..range.start], new, &text[range.end..]].concat()
}

fn insert(text: &str, at: usize, new: &str) -> String {
    splice(text, at..at, new)
}

/// Insert the first key of the top of the file: before the first table and
/// the comments right above it, or at the end of a file without tables.
fn insert_above_tables(text: &str, line: &str) -> String {
    // Without a key above it, every line that starts with `[` is a header.
    let mut at = 0;
    let mut comments = None;
    for each in text.split_inclusive('\n') {
        let start = each.trim_start_matches(BOM).trim_start();
        if start.starts_with('[') {
            let mut at = comments.unwrap_or(at);
            if at == 0 && text.starts_with(BOM) {
                at = BOM.len_utf8();
            }
            let end = newline(text);
            return insert(text, at, &format!("{line}{end}{end}"));
        }
        if start.starts_with('#') {
            comments.get_or_insert(at);
        } else {
            comments = None;
        }
        at += each.len();
    }
    insert_line(text, text.len(), line)
}

/// Insert a line at `at`, which is the end of a line or of the text.
fn insert_line(text: &str, at: usize, line: &str) -> String {
    let end = newline(text);
    let unfinished = at > 0 && !text[..at].ends_with('\n');
    insert(
        text,
        at,
        &format!("{}{line}{end}", if unfinished { end } else { "" }),
    )
}

/// The line end that the text uses.
fn newline(text: &str) -> &'static str {
    match text.find('\n') {
        Some(at) if text[..at].ends_with('\r') => "\r\n",
        _ => "\n",
    }
}

/// The end of the line that holds `at`, after its line end.
fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |n| at + n + 1)
}

/// How many spaces and tabs `text` starts with.
fn blanks(text: &str) -> usize {
    text.len() - text.trim_start_matches([' ', '\t']).len()
}

/// The spaces and tabs before `at`.
fn indent(text: &str, at: usize) -> &str {
    let before = &text[..at];
    &before[before.trim_end_matches([' ', '\t']).len()..]
}

/// Go past spaces, line ends and comments.
fn skip_space(text: &str, mut at: usize) -> usize {
    loop {
        at = text.len() - text[at..].trim_start().len();
        if !text[at..].starts_with('#') {
            return at;
        }
        at = line_end(text, at);
    }
}

/// The comma between `at` and the next key or the closing brace.
fn comma_after(text: &str, at: usize) -> Option<usize> {
    let at = skip_space(text, at);
    text[at..].starts_with(',').then_some(at)
}

#[cfg(test)]
mod tests;
