//! Tables that are written as dotted keys or under headers, alone or in a
//! list: changing one key by key, and cutting it out.

use std::ops::Range;

use toml_edit::{Document, Item, TableLike, Value};

use super::{
    checked, cut_line, first_on_line, is_open_table, item_at, line_end, parse, remove_at, set_at,
    Step, BOM,
};

/// The keys of a table that is written as a value, and their values as TOML.
pub(super) type Pairs = Vec<(String, String)>;

/// `value` as TOML in a file of its own.
fn file(value: &str) -> String {
    format!("v = {value}")
}

fn pairs_of(text: &str, value: &Value) -> Option<Pairs> {
    let table = value.as_inline_table()?;
    let pair = |(name, value): (&str, &Value)| Some((name.into(), text[value.span()?].into()));
    table.iter().map(pair).collect()
}

/// The keys of `value`, if it is a table.
pub(super) fn pairs(value: &str) -> Option<Pairs> {
    let text = file(value);
    let document = Document::parse(text.as_str()).ok()?;
    pairs_of(&text, document.get("v")?.as_value()?)
}

/// The keys of each table in `value`, if it is a list of tables.
pub(super) fn list_of_pairs(value: &str) -> Option<Vec<Pairs>> {
    let text = file(value);
    let document = Document::parse(text.as_str()).ok()?;
    let list = document.get("v")?.as_array()?;
    list.iter().map(|value| pairs_of(&text, value)).collect()
}

/// Make the table at `path` hold `new`. A key that stays keeps its place.
pub(super) fn merge(text: &str, path: &[Step], new: &Pairs) -> Result<String, String> {
    let document = parse(text)?;
    let old: Vec<String> = table_at(&document, path)
        .ok_or("the table was not found again")?
        .iter()
        .map(|(name, _)| name.into())
        .collect();
    let mut result = text.to_string();
    // The new keys first: a table of dotted keys must not be gone when they
    // are added.
    for (name, value) in new {
        let path = [path, &[Step::Name(name)]].concat();
        // A table that is to be something else goes first.
        let in_the_way = match item_at(&parse(&result)?, &path) {
            Some(item) if is_open_table(item) => pairs(value).is_none(),
            Some(Item::ArrayOfTables(_)) => list_of_pairs(value).is_none(),
            _ => false,
        };
        if in_the_way {
            result = remove_at(&result, &path)?;
        }
        result = set_at(&result, &path, value)?;
    }
    for name in &old {
        if !new.iter().any(|(new, _)| new == name) {
            result = remove_at(&result, &[path, &[Step::Name(name)]].concat())?;
        }
    }
    // A table of dotted keys without a key is not in the file at all.
    if new.is_empty() && table_at(&parse(&result)?, path).is_none() {
        result = set_at(&result, path, "{}")?;
    }
    Ok(result)
}

fn table_at<'a>(document: &'a Document<&str>, path: &[Step]) -> Option<&'a dyn TableLike> {
    match path.split_last()? {
        (Step::Item(index), list) => {
            let list = item_at(document, list)?.as_array_of_tables()?;
            Some(list.get(*index)?)
        }
        _ => item_at(document, path)?.as_table_like(),
    }
}

/// Make the list of tables at `path` hold `new`, table by table.
pub(super) fn merge_list(text: &str, path: &[Step], new: &[Pairs]) -> Result<String, String> {
    let count = |text: &str| -> Result<usize, String> {
        let document = parse(text)?;
        let list = item_at(&document, path).and_then(Item::as_array_of_tables);
        Ok(list.map_or(0, |list| list.len()))
    };
    let old = count(text)?;
    let mut result = text.to_string();
    for (index, pairs) in new.iter().enumerate().take(old) {
        result = merge(&result, &[path, &[Step::Item(index)]].concat(), pairs)?;
    }
    for index in (new.len()..old).rev() {
        result = remove_element(&result, path, index)?;
    }
    for (index, pairs) in new.iter().enumerate().skip(old) {
        result = insert_element(&result, path, index, pairs)?;
    }
    // A list without a table is not in the file at all.
    if new.is_empty() {
        result = set_at(&result, path, "[]")?;
    }
    Ok(result)
}

/// Remove one table of the list at `path`.
pub(super) fn remove_element(text: &str, path: &[Step], index: usize) -> Result<String, String> {
    let document = parse(text)?;
    let table = item_at(&document, path)
        .and_then(Item::as_array_of_tables)
        .and_then(|list| list.get(index))
        .ok_or("the table was not found again")?;
    let mut found = Vec::new();
    collect(text, table, &mut found);
    checked(cut(text, &found))
}

/// Add a table to the list at `path`, before the one at `index` and the
/// comments right above it, or after the last one.
pub(super) fn insert_element(
    text: &str,
    path: &[Step],
    index: usize,
    pairs: &Pairs,
) -> Result<String, String> {
    let document = parse(text)?;
    let list = item_at(&document, path)
        .and_then(Item::as_array_of_tables)
        .ok_or("the list was not found again")?;
    let end = super::newline(text);
    let mut section = format!("[[{}]]{end}", super::dotted(&super::names(path)));
    for (name, value) in pairs {
        section += &format!("{} = {value}{end}", super::dotted(&[name]));
    }
    let new = if let Some(next) = list.get(index) {
        let header = next.span().ok_or("a table has no place")?;
        let at = above_comments(text, &document, first_on_line(text, header.start));
        super::insert(text, at, &format!("{section}{end}"))
    } else {
        let mut found = Vec::new();
        if let Some(last) = list.iter().last() {
            collect(text, last, &mut found);
        }
        let last = found.iter().map(|cut| cut.range.end).max();
        let at = line_end(text, last.ok_or("the list has no place")?);
        let unfinished = if text[..at].ends_with('\n') { "" } else { end };
        super::insert(text, at, &format!("{unfinished}{end}{section}"))
    };
    checked(new)
}

/// The start of the comment lines right above the header line at `header`, or
/// `header` itself if there are none.
fn above_comments(text: &str, document: &Document<&str>, header: usize) -> usize {
    // Only below the last header or value before it: a line of a string can
    // look like a comment.
    let mut all = Vec::new();
    // The top of the file has a place too, but no header.
    collect_inside(text, document.as_table(), &mut all);
    let before = all.iter().map(|cut| cut.range.end);
    let floor = before.filter(|end| *end <= header).max();
    let mut at = floor.map_or(0, |end| line_end(text, end));
    let mut comments = None;
    for line in text[at..header].split_inclusive('\n') {
        if line.trim_start_matches(BOM).trim_start().starts_with('#') {
            comments.get_or_insert(at);
        } else {
            comments = None;
        }
        at += line.len();
    }
    let at = comments.unwrap_or(header);
    if at == 0 && text.starts_with(BOM) {
        BOM.len_utf8()
    } else {
        at
    }
}

/// A header, or a key with its value.
pub(super) struct Cut {
    range: Range<usize>,
    is_header: bool,
}

/// Every header and key line of a table or a list of tables, and of the
/// tables inside it. The comments on lines of their own are in none of them.
pub(super) fn cuts(text: &str, item: &Item) -> Vec<Cut> {
    let mut found = Vec::new();
    match item {
        Item::Table(table) => collect(text, table, &mut found),
        Item::ArrayOfTables(list) => {
            for table in list {
                collect(text, table, &mut found);
            }
        }
        _ => {}
    }
    found
}

fn collect(text: &str, table: &toml_edit::Table, found: &mut Vec<Cut>) {
    if let Some(header) = table.span() {
        if !table.is_implicit() && !table.is_dotted() {
            found.push(Cut {
                range: first_on_line(text, header.start)..header.end,
                is_header: true,
            });
        }
    }
    collect_inside(text, table, found);
}

/// As [`collect`], without the header of the table itself.
fn collect_inside(text: &str, table: &toml_edit::Table, found: &mut Vec<Cut>) {
    for (name, item) in table.iter() {
        match item {
            Item::Value(value) => {
                let key = table.key(name).and_then(toml_edit::Key::span);
                if let (Some(key), Some(value)) = (key, value.span()) {
                    found.push(Cut {
                        range: first_on_line(text, key.start)..value.end,
                        is_header: false,
                    });
                }
            }
            Item::Table(inner) => collect(text, inner, found),
            Item::ArrayOfTables(list) => {
                for inner in list {
                    collect(text, inner, found);
                }
            }
            Item::None => {}
        }
    }
}

/// Cut them all out, the last one first, so that the places before stay.
pub(super) fn cut(text: &str, cuts: &[Cut]) -> String {
    let mut order: Vec<_> = cuts.iter().collect();
    order.sort_by_key(|cut| std::cmp::Reverse(cut.range.start));
    let mut new = text.to_string();
    for cut in order {
        let line = new[..cut.range.start].rfind('\n').map_or(0, |at| at + 1);
        new = cut_line(&new, cut.range.start, cut.range.end);
        if cut.is_header {
            new = one_blank_line(new, line);
        }
    }
    new
}

/// Where a header was cut from the line at `at`, do not leave two blank lines,
/// or one at the start or the end of the file.
fn one_blank_line(text: String, at: usize) -> String {
    let before = text[..at].strip_suffix('\n').map(|head| {
        let start = head.rfind('\n').map_or(0, |n| n + 1);
        (start, head[start..].trim().is_empty())
    });
    let after = line_end(&text, at);
    let blank_after = text[at..after].trim().is_empty();
    match before {
        Some((start, true)) if blank_after => super::splice(&text, start..at, ""),
        None if blank_after => super::splice(&text, at..after, ""),
        _ => text,
    }
}
