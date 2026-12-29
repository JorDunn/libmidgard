//! Changing one item of a list: an array, or a list of tables.

use std::ops::Range;

use toml_edit::{Item, Value};

use super::{
    blanks, checked, comma_after, cut_line, first_on_line, insert, insert_line, item_at, line_end,
    parse, same, set_at, splice, steps, table, Step,
};

/// Where an array and its items stand, or how many tables a list has.
enum List {
    Array {
        whole: Range<usize>,
        items: Vec<Range<usize>>,
    },
    Tables(usize),
}

impl List {
    fn len(&self) -> usize {
        match self {
            List::Array { items, .. } => items.len(),
            List::Tables(len) => *len,
        }
    }
}

/// The list at `path`; `None` if there is no such key.
fn list(text: &str, path: &[Step]) -> Result<Option<List>, String> {
    let document = parse(text)?;
    Ok(match item_at(&document, path) {
        None => None,
        Some(Item::Value(Value::Array(array))) => {
            let place = |value: &Value| value.span().ok_or("a value has no place");
            Some(List::Array {
                whole: array.span().ok_or("a value has no place")?,
                items: array.iter().map(place).collect::<Result<_, _>>()?,
            })
        }
        Some(Item::ArrayOfTables(tables)) => Some(List::Tables(tables.len())),
        Some(_) => return Err("it is not a list".into()),
    })
}

fn existing(text: &str, path: &[Step], index: usize) -> Result<List, String> {
    let list = list(text, path)?.ok_or("there is no such list")?;
    if index >= list.len() {
        return Err(no_item(index, list.len()));
    }
    Ok(list)
}

fn no_item(index: usize, len: usize) -> String {
    format!("there is no item {index} in a list of {len}")
}

const NOT_A_TABLE: &str = "it is a list of tables, and the value is not a table";

/// Give the item at `index` of the list at `path` this value.
pub(in super::super) fn set_item(
    text: &str,
    path: &[&str],
    index: usize,
    value: &str,
) -> Result<String, String> {
    let path = steps(path);
    match existing(text, &path, index)? {
        List::Array { items, .. } => {
            let old = items[index].clone();
            if same(&text[old.clone()], value) {
                return Ok(text.into());
            }
            checked(splice(text, old, value))
        }
        List::Tables(_) => {
            let pairs = table::pairs(value).ok_or(NOT_A_TABLE)?;
            let path = [path.as_slice(), &[Step::Item(index)]].concat();
            table::merge(text, &path, &pairs)
        }
    }
}

/// Put a new item before the one at `index`, or after the last one.
pub(in super::super) fn insert_item(
    text: &str,
    path: &[&str],
    index: usize,
    value: &str,
) -> Result<String, String> {
    let path = steps(path);
    let Some(list) = list(text, &path)? else {
        if index > 0 {
            return Err(no_item(index, 0));
        }
        return set_at(text, &path, &format!("[{value}]"));
    };
    if index > list.len() {
        return Err(no_item(index, list.len()));
    }
    match list {
        List::Array { whole, items } => checked(into_array(text, whole, &items, index, value)),
        List::Tables(_) => {
            let pairs = table::pairs(value).ok_or(NOT_A_TABLE)?;
            table::insert_element(text, &path, index, &pairs)
        }
    }
}

/// A new item gets a line of its own where its neighbour has one.
fn into_array(
    text: &str,
    whole: Range<usize>,
    items: &[Range<usize>],
    index: usize,
    value: &str,
) -> String {
    let (open, close) = (whole.start + 1, whole.end - 1);
    let indent_of = |at: usize| {
        let start = text[..at].rfind('\n').map_or(0, |n| n + 1);
        &text[start..start + blanks(&text[start..])]
    };
    if let Some(next) = items.get(index) {
        if first_on_line(text, next.start) != next.start {
            return insert(text, next.start, &format!("{value}, "));
        }
        // Above the comments of the item that it goes before.
        let after = match index.checked_sub(1) {
            Some(before) => {
                let end = items[before].end;
                comma_after(text, end).map_or(end, |comma| comma + 1)
            }
            None => open,
        };
        let line = format!("{}{value},", indent_of(next.start));
        return insert_line(text, line_end(text, after), &line);
    }
    let Some(last) = items.last() else {
        return if text[open..close].trim().is_empty() {
            splice(text, open..close, value)
        } else {
            insert_line(text, line_end(text, open), &format!("  {value},"))
        };
    };
    let comma = comma_after(text, last.end);
    // With `]` on the line of the last item or its comma, stay on that line.
    let from = comma.map_or(last.end, |comma| comma + 1);
    if !text[from..close].contains('\n') {
        return match comma {
            Some(comma) => insert(text, comma + 1, &format!(" {value},")),
            None => insert(text, last.end, &format!(", {value}")),
        };
    }
    let line = format!("{}{value}", indent_of(last.start));
    match comma {
        Some(comma) => insert_line(text, line_end(text, comma + 1), &format!("{line},")),
        None => {
            let text = insert(text, last.end, ",");
            insert_line(&text, line_end(&text, last.end), &line)
        }
    }
}

/// Remove the item at `index`. The comments around it stay.
pub(in super::super) fn remove_item(
    text: &str,
    path: &[&str],
    index: usize,
) -> Result<String, String> {
    let path = steps(path);
    let items = match existing(text, &path, index)? {
        List::Array { items, .. } => items,
        List::Tables(_) => return table::remove_element(text, &path, index),
    };
    let Range { start, end } = items[index];
    let comma = comma_after(text, end);
    let tail = comma.map_or(end, |comma| comma + 1);
    let rest = text[tail..line_end(text, tail)].trim();
    // A comment between the item and a comma on a later line must stay.
    let alone = first_on_line(text, start) == start
        && !text[end..tail].contains('\n')
        && (rest.is_empty() || rest.starts_with('#'));
    // The comma of the item before stands before `start`, so its place is the
    // same in the new text.
    let without_comma_before = |new: String| {
        let before = index.checked_sub(1).map(|i| items[i].end);
        match before.and_then(|end| comma_after(text, end)) {
            Some(comma) => splice(&new, comma..comma + 1, ""),
            None => new,
        }
    };
    let new = match comma {
        _ if alone => {
            let new = cut_line(text, start, tail);
            if comma.is_some() {
                new
            } else {
                without_comma_before(new)
            }
        }
        // Leading commas, or a comment in front of the comma: the lines of the
        // item and of the comma each go, and what is between them stays.
        Some(comma) if first_on_line(text, start) == start && text[end..comma].contains('\n') => {
            let after = text[comma + 1..line_end(text, comma)].trim();
            let new = if first_on_line(text, comma) == comma
                && (after.is_empty() || after.starts_with('#'))
            {
                cut_line(text, comma, comma + 1)
            } else {
                splice(text, comma..comma + 1 + blanks(&text[comma + 1..]), "")
            };
            cut_line(&new, start, end)
        }
        Some(comma) => {
            let gap = &text[end..comma];
            let gap = if gap.contains('#') { gap } else { "" };
            splice(text, start..comma + 1 + blanks(&text[comma + 1..]), gap)
        }
        None => {
            let start = text[..start].trim_end_matches([' ', '\t']).len();
            without_comma_before(splice(text, start..end, ""))
        }
    };
    checked(new)
}
