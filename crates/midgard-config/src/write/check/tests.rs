use super::*;

const OLD: &str = "s = \"a\"\nf = nan\n[t]\nl = [1]\n";

#[test]
fn only_the_requested_change_passes() {
    let set = Op::Set(Ok("2".into()));
    let new = OLD.replace("[1]\n", "[1]\nk = 2\n");
    assert_eq!(check(OLD, &new, &["t", "k"], &set), Ok(()));
    // Valid TOML, but something else changed with it or instead of it.
    for wrong in [
        new.replace("\"a\"", "\"b\""),
        new.replace("[1]", "[1, 2]"),
        OLD.replace("\"a\"", "\"a\\nk = 2\""),
        format!("{new}[more]\nx = 1\n"),
    ] {
        assert!(check(OLD, &wrong, &["t", "k"], &set).is_err(), "{wrong}");
    }
}

#[test]
fn an_empty_table_or_list_is_as_good_as_none() {
    let remove = Op::RemoveItem(0);
    for new in ["[t]\nl = []\n", "[t]\n", ""] {
        assert_eq!(check("[t]\nl = [1]\n", new, &["t", "l"], &remove), Ok(()));
    }
}
