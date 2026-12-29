//! The last look at a change before it is saved: the values of the new text
//! must be those of the old one with just this change made to them.
//!
//! The text is edited by hand, so a mistake there can leave a file that is
//! valid TOML and says something else. This reads both texts as an app would.

use toml::{Table, Value};

use super::Op;

/// Refuse `new` unless it holds what `old` holds with `op` done at `path`.
pub(super) fn check(old: &str, new: &str, path: &[&str], op: &Op) -> Result<(), String> {
    if old == new {
        return Ok(());
    }
    let read = |text: &str| {
        let text = text.trim_start_matches('\u{feff}');
        toml::from_str::<Table>(text).map_err(|e| e.message().to_string())
    };
    let mut expected = read(old)?;
    let done = apply(&mut expected, path, op);
    let mut found = read(new)?;
    // A table or a list with nothing in it may be written, or not at all.
    prune(&mut expected);
    prune(&mut found);
    if done.is_some() && same_table(&expected, &found) {
        Ok(())
    } else {
        Err("the file cannot be changed like this without changing something else".into())
    }
}

/// Do `op` to the values. `None` if it cannot be done.
fn apply(table: &mut Table, path: &[&str], op: &Op) -> Option<()> {
    let (first, rest) = path.split_first()?;
    let name = (*first).to_string();
    if !rest.is_empty() {
        let inner = table
            .entry(name)
            .or_insert_with(|| Value::Table(Table::new()));
        return apply(inner.as_table_mut()?, rest, op);
    }
    let value = |toml: &Result<String, String>| {
        let text = format!("v = {}", toml.as_ref().ok()?);
        toml::from_str::<Table>(&text).ok()?.remove("v")
    };
    match op {
        Op::Set(new) => {
            table.insert(name, value(new)?);
        }
        Op::Remove => {
            table.remove(&name);
        }
        Op::Rename(new) => {
            let new = super::key_names(new).ok()?.pop()?.to_string();
            let value = table.remove(&name)?;
            table.insert(new, value);
        }
        Op::SetItem(index, new) => {
            let list = table.get_mut(&name)?.as_array_mut()?;
            *list.get_mut(*index)? = value(new)?;
        }
        Op::InsertItem(index, new) => {
            let list = table
                .entry(name)
                .or_insert_with(|| Value::Array(Vec::new()));
            let list = list.as_array_mut()?;
            if *index > list.len() {
                return None;
            }
            list.insert(*index, value(new)?);
        }
        Op::RemoveItem(index) => {
            let list = table.get_mut(&name)?.as_array_mut()?;
            if *index >= list.len() {
                return None;
            }
            list.remove(*index);
        }
    }
    Some(())
}

/// Take out every key whose value is an empty table or list.
fn prune(table: &mut Table) {
    let names: Vec<_> = table.keys().cloned().collect();
    for name in names {
        let empty = match table.get_mut(&name) {
            Some(Value::Table(inner)) => {
                prune(inner);
                inner.is_empty()
            }
            Some(Value::Array(list)) => list.is_empty(),
            _ => false,
        };
        if empty {
            table.remove(&name);
        }
    }
}

fn same_table(a: &Table, b: &Table) -> bool {
    a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w)))
}

/// Equality, but `nan` is what `nan` was.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Table(a), Value::Table(b)) => same_table(a, b),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Float(a), Value::Float(b)) => a == b || (a.is_nan() && b.is_nan()),
        _ => a == b,
    }
}

#[cfg(test)]
mod tests;
