//! Hand-written forms: tables of their own, dotted keys, single list items
//! and key names.

use std::collections::BTreeMap;
use std::fs;

use serde::Serialize;

use crate::testing::Tmp;
use crate::{Config, ConfigError, Edit};

const USER: &str = "home/.config/midgard/config.toml";

/// Save the changes of `edit` to a file that holds `before`.
fn save(before: &str, edit: impl FnOnce(Edit) -> Edit) -> (Result<(), ConfigError>, String) {
    let tmp = Tmp::new();
    tmp.write(USER, before);
    let config = Config::from_env(&tmp.env());
    let result = edit(config.edit("keys")).save().map(drop);
    (result, fs::read_to_string(tmp.path(USER)).unwrap())
}

#[track_caller]
fn check(before: &str, edit: impl FnOnce(Edit) -> Edit, after: &str) {
    let (result, text) = save(before, edit);
    result.unwrap();
    assert_eq!(text, after);
}

#[track_caller]
fn refused(before: &str, edit: impl FnOnce(Edit) -> Edit) {
    let (result, text) = save(before, edit);
    assert!(
        matches!(result, Err(ConfigError::Change { .. })),
        "{result:?}"
    );
    assert_eq!(text, before);
}

#[derive(Serialize)]
struct Binding {
    action: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    args: Vec<&'static str>,
}

fn spawn(args: &[&'static str]) -> Binding {
    Binding {
        action: "spawn",
        args: args.to_vec(),
    }
}

/// A table of its own, before another one.
const HEADER: &str = "\
# mine
[keys.\"Mod+Q\"] # quit
# what it does
action = \"close\" # or kill
args = [
  \"a\", # first
]

[keys.\"Mod+T\"]
action = \"spawn\"
";

const DOTTED: &str = "\
[keys]
# quit
\"Mod+Q\".action = \"close\" # or kill
\"Mod+Q\".repeat = false
\"Mod+T\".action = \"spawn\"
";

#[test]
fn a_table_of_its_own_is_changed_key_by_key() {
    check(
        HEADER,
        |e| e.set("\"Mod+Q\"", spawn(&["a"])),
        &HEADER.replace("\"close\"", "\"spawn\""),
    );
}

#[test]
fn a_key_that_the_new_value_of_a_table_lacks_is_removed() {
    check(
        HEADER,
        |e| {
            e.set(
                "\"Mod+Q\"",
                BTreeMap::from([("action", "close"), ("title", "Quit")]),
            )
        },
        &HEADER.replace("args = [\n  \"a\", # first\n]\n", "title = \"Quit\"\n"),
    );
}

#[test]
fn a_table_of_dotted_keys_is_changed_key_by_key() {
    check(
        DOTTED,
        |e| e.set("\"Mod+Q\"", spawn(&[])),
        &DOTTED
            .replace("\"close\"", "\"spawn\"")
            .replace("\"Mod+Q\".repeat = false\n", ""),
    );
}

#[test]
fn a_table_of_its_own_is_removed_and_its_comments_stay() {
    check(
        HEADER,
        |e| e.remove("\"Mod+Q\""),
        "# mine\n# quit\n# what it does\n# or kill\n\n[keys.\"Mod+T\"]\naction = \"spawn\"\n",
    );
    check(
        HEADER,
        |e| e.remove("\"Mod+T\""),
        &HEADER.replace("\n[keys.\"Mod+T\"]\naction = \"spawn\"\n", ""),
    );
}

#[test]
fn a_table_is_removed_with_the_tables_inside_it() {
    check(
        "[keys.a]\nx = 1\n\n[keys.b]\ny = 2\n\n[keys.a.more]\nz = 3\n[[keys.a.list]]\nw = 4\n",
        |e| e.remove("a"),
        "[keys.b]\ny = 2\n",
    );
}

#[test]
fn a_table_of_dotted_keys_is_removed() {
    check(
        DOTTED,
        |e| e.remove("\"Mod+Q\""),
        "[keys]\n# quit\n# or kill\n\"Mod+T\".action = \"spawn\"\n",
    );
    check(
        "keys = { a.x = 1, b = 2, a.y = 3 }\n",
        |e| e.remove("a"),
        "keys = { b = 2 }\n",
    );
}

#[test]
fn a_table_is_still_not_replaced_by_a_plain_value() {
    refused(HEADER, |e| e.set("\"Mod+Q\"", "close"));
    refused(DOTTED, |e| e.set("\"Mod+Q\"", "close"));
    // Unless the same save removes it first.
    check(
        DOTTED,
        |e| e.remove("\"Mod+T\"").set("\"Mod+T\"", "close"),
        &DOTTED.replace("\"Mod+T\".action = \"spawn\"", "\"Mod+T\" = \"close\""),
    );
}

const LIST: &str = "\
[keys]
args = [ # what to run
  # the program
  \"foot\", # a terminal
  \"-e\",   # run
  # the command
  \"top\",
  # \"htop\",
] # done
";

#[test]
fn one_item_of_a_list_is_changed() {
    check(
        LIST,
        |e| e.set_item("args", 1, "-x"),
        &LIST.replace("\"-e\"", "\"-x\""),
    );
}

#[test]
fn an_item_is_added_to_a_list() {
    check(
        LIST,
        |e| e.insert_item("args", 3, "-d"),
        &LIST.replace("\"top\",\n", "\"top\",\n  \"-d\",\n"),
    );
    check(
        LIST,
        |e| e.insert_item("args", 0, "env"),
        &LIST.replace("# what to run\n", "# what to run\n  \"env\",\n"),
    );
    // Above the comment of the item that it goes before.
    check(
        LIST,
        |e| e.insert_item("args", 2, "-d"),
        &LIST.replace("# run\n", "# run\n  \"-d\",\n"),
    );
}

#[test]
fn an_item_is_removed_from_a_list_and_no_comment_is_lost() {
    check(
        LIST,
        |e| e.remove_item("args", 1),
        &LIST.replace("\"-e\",   # run", "# run"),
    );
    check(
        LIST,
        |e| e.remove_item("args", 2),
        &LIST.replace("  \"top\",\n", ""),
    );
}

#[test]
fn a_list_on_one_line_keeps_its_commas_right() {
    let list = |items: &str| format!("[keys]\nargs = {items} # mine\n");
    for (before, index, item, after) in [
        ("[]", 0, Some("x"), "[\"x\"]"),
        ("[ ]", 0, Some("x"), "[\"x\"]"),
        ("['a']", 0, Some("x"), "[\"x\", 'a']"),
        ("['a']", 1, Some("x"), "['a', \"x\"]"),
        ("['a', 'b',]", 2, Some("x"), "['a', 'b', \"x\",]"),
        ("['a', 'b']", 0, None, "['b']"),
        ("['a', 'b']", 1, None, "['a']"),
        ("['a']", 0, None, "[]"),
        ("['a',]", 0, None, "[]"),
    ] {
        check(
            &list(before),
            |e| match item {
                Some(item) => e.insert_item("args", index, item),
                None => e.remove_item("args", index),
            },
            &list(after),
        );
    }
}

#[test]
fn a_list_over_lines_without_a_last_comma_stays_so() {
    let list = |items: &str| format!("[keys]\nargs = [{items}]\n");
    let two = list("\n    1, # one\n    2 # two\n");
    check(
        &two,
        |e| e.insert_item("args", 2, 3),
        &list("\n    1, # one\n    2, # two\n    3\n"),
    );
    check(
        &two,
        |e| e.remove_item("args", 1),
        &list("\n    1 # one\n    # two\n"),
    );
}

#[test]
fn a_list_that_is_not_there_starts_with_its_first_item() {
    check(
        "[keys]\n",
        |e| e.insert_item("args", 0, "a"),
        "[keys]\nargs = [\"a\"]\n",
    );
}

#[test]
fn an_item_that_is_not_there_is_refused() {
    refused(LIST, |e| e.set_item("args", 3, "x"));
    refused(LIST, |e| e.remove_item("args", 3));
    refused(LIST, |e| e.insert_item("args", 4, "x"));
    refused(LIST, |e| e.remove_item("none", 0));
    refused(LIST, |e| e.insert_item("none", 1, "x"));
    refused("[keys]\nargs = 1\n", |e| e.set_item("args", 0, "x"));
    refused(HEADER, |e| e.remove_item("\"Mod+Q\"", 0));
}

const TABLES: &str = "\
# widths
[[keys.widths]]
proportion = 0.3 # narrow

# wide
[[keys.widths]]
proportion = 0.6

[other]
a = 1
";

#[derive(Serialize)]
struct Width {
    proportion: f64,
}

#[test]
fn one_table_of_a_list_is_changed_added_and_removed() {
    check(
        TABLES,
        |e| e.set_item("widths", 0, Width { proportion: 0.5 }),
        &TABLES.replace("0.3", "0.5"),
    );
    check(
        TABLES,
        |e| e.insert_item("widths", 2, Width { proportion: 0.9 }),
        &TABLES.replace("0.6\n", "0.6\n\n[[keys.widths]]\nproportion = 0.9\n"),
    );
    check(
        TABLES,
        |e| e.insert_item("widths", 1, Width { proportion: 0.5 }),
        &TABLES.replace("# wide\n", "[[keys.widths]]\nproportion = 0.5\n\n# wide\n"),
    );
    check(
        TABLES,
        |e| e.remove_item("widths", 0),
        &TABLES.replace("[[keys.widths]]\nproportion = 0.3 # narrow\n", "# narrow\n"),
    );
}

#[test]
fn a_list_of_tables_is_changed_and_removed_as_a_whole() {
    check(
        TABLES,
        |e| {
            e.set(
                "widths",
                [Width { proportion: 0.3 }, Width { proportion: 0.7 }],
            )
        },
        &TABLES.replace("0.6", "0.7"),
    );
    check(
        TABLES,
        |e| e.remove("widths"),
        "# widths\n# narrow\n\n# wide\n\n[other]\na = 1\n",
    );
}

#[test]
fn a_renamed_key_keeps_its_value_place_and_comments() {
    check(
        HEADER,
        |e| e.rename("\"Mod+Q\"", "\"Mod+W\""),
        &HEADER.replace("Mod+Q", "Mod+W"),
    );
    check(
        DOTTED,
        |e| e.rename("\"Mod+Q\"", "\"Mod+W\""),
        &DOTTED.replace("Mod+Q", "Mod+W"),
    );
    let inline =
        "[keys]\n'Mod+Q' = { action = \"spawn\", args = [\n  \"a\", # first\n] } # mine\nb = 1\n";
    check(
        inline,
        |e| e.rename("\"Mod+Q\"", "quit"),
        &inline.replace("'Mod+Q'", "quit"),
    );
    check(
        LIST,
        |e| e.rename("args", "argv"),
        &LIST.replace("args =", "argv ="),
    );
    check(
        TABLES,
        |e| e.rename("widths", "sizes"),
        &TABLES.replace("keys.widths", "keys.sizes"),
    );
}

#[test]
fn every_place_that_names_a_table_is_renamed() {
    // Strings and comments that look like the name are left alone.
    let before = "\
keys.z = \"\"\"
[keys.a]
keys.a.x = 1 \\\"\"\"\"\"
keys.a.y = { a.x = 'a', \"a\" . b = 2 }

[ keys . \"a\" . more ] # keys.a
a = [ { a = 1 }, '''a''' ]

[keys.b]
a = 1979-05-27 07:32:00
";
    let after = before
        .replace("keys.a.y", "keys.c.y")
        .replace("\"a\" . more", "c . more");
    check(before, |e| e.rename("a", "c"), &after);
    check(
        "panel = 1\nkeys = { \"a\".x = 1, a.y = 2 }\n",
        |e| e.rename("a", "c"),
        "panel = 1\nkeys = { c.x = 1, c.y = 2 }\n",
    );
}

#[test]
fn a_name_that_is_taken_is_refused() {
    for text in [HEADER, DOTTED] {
        refused(text, |e| e.rename("\"Mod+Q\"", "\"Mod+T\""));
    }
    refused("[keys]\na = 1\n[keys.b]\n", |e| e.rename("a", "b"));
    // Also with other changes in the same save.
    refused(DOTTED, |e| e.set("x", 1).rename("\"Mod+Q\"", "\"Mod+T\""));
}

#[test]
fn a_rename_needs_a_key_that_is_there_and_one_name() {
    refused(DOTTED, |e| e.rename("none", "a"));
    refused(DOTTED, |e| e.rename("\"Mod+Q\"", "a.b"));
    refused(DOTTED, |e| e.rename("\"Mod+Q\"", "Mod+W"));
    check(DOTTED, |e| e.rename("\"Mod+Q\"", "\"Mod+Q\""), DOTTED);
}

#[test]
fn a_table_inside_a_table_can_become_a_plain_value() {
    check(
        "[keys.a]\nx = 1\n\n[keys.a.width]\nfixed = 3\n",
        |e| e.set("a", BTreeMap::from([("x", 1), ("width", 2)])),
        "[keys.a]\nx = 1\nwidth = 2\n",
    );
}

#[test]
fn a_comment_before_a_comma_on_a_later_line_stays() {
    check(
        "[keys]\nargs = [\n  1\n  # about two\n  ,\n  2,\n]\n",
        |e| e.remove_item("args", 0),
        "[keys]\nargs = [\n  # about two\n  2,\n]\n",
    );
}

#[test]
fn an_indented_table_leaves_one_blank_line() {
    check(
        "[keys.a]\nx = 1\n\n    [keys.b]\n    y = 2\n\n[keys.c]\nz = 3\n",
        |e| e.remove("b"),
        "[keys.a]\nx = 1\n\n[keys.c]\nz = 3\n",
    );
}

#[test]
fn a_list_of_tables_inside_a_table_of_a_list_can_grow() {
    #[derive(Serialize)]
    struct Outer {
        inner: [Width; 2],
    }
    check(
        "[[keys.a]]\n[[keys.a.inner]]\nproportion = 0.1\n\n[[keys.a]]\nx = 1\n",
        |e| {
            let inner = [Width { proportion: 0.1 }, Width { proportion: 0.2 }];
            e.set_item("a", 0, Outer { inner })
        },
        "[[keys.a]]\n[[keys.a.inner]]\nproportion = 0.1\n\n[[keys.a.inner]]\nproportion = 0.2\n\n[[keys.a]]\nx = 1\n",
    );
}

/// The last lines of a multi-line string can look like comments.
#[test]
fn a_new_table_of_a_list_never_goes_into_a_string() {
    for quotes in ["\"\"\"", "'''"] {
        let string = format!("{quotes}\n\n# x{quotes}");
        // Before the first table, between two, and after a comment.
        for (head, tail) in [
            (format!("[keys]\ns = {string}\n"), "[[keys.l]]\nn = 1\n"),
            (
                format!("[[keys.l]]\nn = 0\ncmd = {string}\n"),
                "[[keys.l]]\nn = 1\n",
            ),
            (
                format!("[keys]\ns = [ 1, {string} ] # s\n\n"),
                "# about\n[[keys.l]]\nn = 1\n",
            ),
        ] {
            let index = usize::from(head.starts_with("[["));
            for end in ["\n", "\r\n"] {
                let before = format!("{head}{tail}").replace('\n', end);
                let new = "[[keys.l]]\nn = 9\n\n";
                let after = format!("{head}{new}{tail}").replace('\n', end);
                check(
                    &before,
                    |e| e.insert_item("l", index, BTreeMap::from([("n", 9)])),
                    &after,
                );
            }
        }
    }
}

/// The table of the list is the first thing in the file.
#[test]
fn a_new_table_of_a_list_can_go_to_the_start_of_the_file() {
    for bom in ["", "\u{feff}"] {
        let tmp = Tmp::new();
        tmp.write(USER, format!("{bom}[[keys.l]]\nn = 1\n"));
        let config = Config::from_env(&tmp.env());
        let item = BTreeMap::from([("n", 9)]);
        config
            .edit("keys")
            .insert_item("l", 0, item)
            .save()
            .unwrap();
        assert_eq!(
            fs::read_to_string(tmp.path(USER)).unwrap(),
            format!("{bom}[[keys.l]]\nn = 9\n\n[[keys.l]]\nn = 1\n")
        );
    }
}
