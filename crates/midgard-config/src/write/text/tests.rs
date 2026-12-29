use super::*;

#[track_caller]
fn check_set(before: &str, path: &[&str], value: &str, after: &str) {
    assert_eq!(set(before, path, value).as_deref(), Ok(after));
}

#[track_caller]
fn check_remove(before: &str, path: &[&str], after: &str) {
    assert_eq!(remove(before, path).as_deref(), Ok(after));
}

const POSITION: [&str; 2] = ["panel", "position"];
const NESTED: [&str; 3] = ["panel", "title", "max"];

/// Everything that writing the text out anew would change.
const ODD: &str = "\u{feff}# top\r\n\r\n  [ 'launcher' ]\t# apps\r\ncolumns=0x05   # five\r\nb.x = 1\r\nc = 2\r\nb.y = [ 1,2,\r\n  3 ] \r\n\r\n[panel]\r\n\"position\"   =\t'top'  # here\r\nheight = 32\r\n[[rule]]\r\na = 1\r\n# end";

#[test]
fn a_new_value_replaces_only_the_old_one() {
    let after = ODD.replace("'top'", "\"left\"");
    check_set(ODD, &POSITION, "\"left\"", &after);
}

#[test]
fn a_value_that_says_the_same_keeps_its_spelling() {
    check_set(ODD, &POSITION, "\"top\"", ODD);
    check_set(ODD, &["launcher", "columns"], "5", ODD);
    check_set(ODD, &["launcher", "b", "y"], "[1, 2, 3]", ODD);
}

#[test]
fn a_new_key_goes_after_the_last_one_of_its_table() {
    let after = ODD.replace("height = 32\r\n", "height = 32\r\nclock = true\r\n");
    check_set(ODD, &["panel", "clock"], "true", &after);
    // Also after a value of several lines, and with the same indent.
    check_set(
        "[panel]\n  a = [\n  1,\n  ] # one\n\n# next\n[x]\n",
        &["panel", "b"],
        "2",
        "[panel]\n  a = [\n  1,\n  ] # one\n  b = 2\n\n# next\n[x]\n",
    );
}

#[test]
fn a_new_key_in_an_empty_table_goes_under_the_header() {
    check_set(
        "[panel] # mine\n# position = \"top\"\n\n[x]\n",
        &POSITION,
        "\"left\"",
        "[panel] # mine\nposition = \"left\"\n# position = \"top\"\n\n[x]\n",
    );
    check_set("[panel]", &POSITION, "1", "[panel]\nposition = 1\n");
}

#[test]
fn a_new_key_after_a_last_line_without_an_end() {
    check_set(
        "[panel]\na = 1",
        &["panel", "b"],
        "2",
        "[panel]\na = 1\nb = 2\n",
    );
}

#[test]
fn a_new_key_at_the_top_of_the_file_stays_above_the_tables() {
    let mode = ["mode"];
    let new = "\"dark\"";
    for (before, after) in [
        ("", "mode = \"dark\"\n"),
        ("# mine", "# mine\nmode = \"dark\"\n"),
        ("a = 1\n\n[x]\n", "a = 1\nmode = \"dark\"\n\n[x]\n"),
        ("[x]\na = 1\n", "mode = \"dark\"\n\n[x]\na = 1\n"),
        (
            "# mine\n\n# about x\n[[x]]\n",
            "# mine\n\nmode = \"dark\"\n\n# about x\n[[x]]\n",
        ),
        ("\u{feff}[x]\r\n", "\u{feff}mode = \"dark\"\r\n\r\n[x]\r\n"),
    ] {
        check_set(before, &mode, new, after);
    }
}

#[test]
fn a_new_table_goes_to_the_end() {
    check_set("", &POSITION, "1", "[panel]\nposition = 1\n");
    check_set(
        "[x]\na = 1",
        &POSITION,
        "1",
        "[x]\na = 1\n\n[panel]\nposition = 1\n",
    );
    check_set(
        "# mine\r\n",
        &POSITION,
        "1",
        "# mine\r\n\r\n[panel]\r\nposition = 1\r\n",
    );
    check_set("[x]\n\n", &POSITION, "1", "[x]\n\n[panel]\nposition = 1\n");
}

#[test]
fn a_new_nested_table_goes_to_the_end() {
    check_set("", &NESTED, "3", "[panel.title]\nmax = 3\n");
    check_set(
        "[panel]\na = 1\n\n[x]\nb = 2\n",
        &NESTED,
        "3",
        "[panel]\na = 1\n\n[x]\nb = 2\n\n[panel.title]\nmax = 3\n",
    );
}

#[test]
fn a_table_that_only_its_nested_tables_name_gets_a_header() {
    check_set(
        "[panel.title]\nmax = 3\n",
        &POSITION,
        "1",
        "[panel.title]\nmax = 3\n\n[panel]\nposition = 1\n",
    );
}

#[test]
fn a_nested_table_is_found_in_each_way_to_write_it() {
    for (before, after) in [
        (
            "[panel.title]\nmin = 1\n",
            "[panel.title]\nmin = 1\nmax = 3\n",
        ),
        (
            "[panel]\ntitle.min = 1\nz = 1\n",
            "[panel]\ntitle.min = 1\ntitle.max = 3\nz = 1\n",
        ),
        (
            "panel.title.min = 1\n[x]\n",
            "panel.title.min = 1\npanel.title.max = 3\n[x]\n",
        ),
        ("panel.z = 1\n", "panel.z = 1\npanel.title.max = 3\n"),
        (
            "[panel]\ntitle = { min = 1 }\n",
            "[panel]\ntitle = { min = 1, max = 3 }\n",
        ),
        ("[panel]\ntitle = {}\n", "[panel]\ntitle = { max = 3 }\n"),
        ("[panel]\ntitle = { }\n", "[panel]\ntitle = { max = 3 }\n"),
        (
            "panel = { title.min = 1 }\n",
            "panel = { title.min = 1, title.max = 3 }\n",
        ),
        (
            "panel = { title = { min = 1, }, z = 1 }\n",
            "panel = { title = { min = 1, max = 3, }, z = 1 }\n",
        ),
        ("panel = { z = 1 }\n", "panel = { z = 1, title.max = 3 }\n"),
    ] {
        check_set(before, &NESTED, "3", after);
        // And the way back.
        let there = set(before, &NESTED, "4").unwrap();
        check_set(&there, &NESTED, "3", after);
        let gone = remove(after, &NESTED).unwrap();
        assert_eq!(gone.replace(' ', ""), before.replace(' ', ""), "{after}");
    }
}

#[test]
fn a_removed_key_takes_its_line_and_no_other() {
    let after = ODD.replace("height = 32\r\n", "");
    check_remove(ODD, &["panel", "height"], &after);
    let after = ODD.replace("b.y = [ 1,2,\r\n  3 ] \r\n", "");
    check_remove(ODD, &["launcher", "b", "y"], &after);
    check_remove(
        "[panel]\na = 1\nposition = 1",
        &POSITION,
        "[panel]\na = 1\n",
    );
    check_remove("\u{feff}panel.position = 1\n", &POSITION, "\u{feff}");
}

#[test]
fn a_removed_key_leaves_the_comments_around_it() {
    let after = ODD.replace("\"position\"   =\t'top'  # here", "# here");
    check_remove(ODD, &POSITION, &after);
    check_remove(
        "[panel]\n# where\n  position = 1 # below\nb = 2\n",
        &POSITION,
        "[panel]\n# where\n  # below\nb = 2\n",
    );
}

#[test]
fn a_key_that_is_not_there_is_not_removed() {
    for text in ["", "[panel]\n", ODD, "[panel.title]\nmin = 1\n"] {
        check_remove(text, &["panel", "title", "none"], text);
        check_remove(text, &["none", "none"], text);
    }
}

#[test]
fn a_key_is_removed_from_an_inline_table_with_its_comma() {
    for (before, after) in [
        ("{ position = 1, b = 2 }", "{ b = 2 }"),
        ("{ a = 1, position = 1, b = 2 }", "{ a = 1, b = 2 }"),
        ("{ a = 1, position = 1 }", "{ a = 1 }"),
        ("{ a = 1, position = 1, }", "{ a = 1, }"),
        ("{ position = 1 }", "{ }"),
        ("{position=1}", "{}"),
        ("{ \"position\" = \"a,b\", b = 2 }", "{ b = 2 }"),
        (
            "{ a = 1, # one, two\n position = 1, # three\n b = 2 }",
            "{ a = 1, # one, two\n # three\n b = 2 }",
        ),
        (
            "{ a = 1 # one, two\n , position = 1 }",
            "{ a = 1 # one, two\n  }",
        ),
    ] {
        let text = |table: &str| format!("panel = {table} # mine\n");
        check_remove(&text(before), &POSITION, &text(after));
    }
}

#[test]
fn names_that_are_not_plain_get_quotes() {
    let path = ["my panel", "a.b", "é"];
    let text = set("", &path, "1").unwrap();
    assert_eq!(text, "[\"my panel\".\"a.b\"]\n\"é\" = 1\n");
    check_remove(&text, &path, "[\"my panel\".\"a.b\"]\n");
}

#[test]
fn a_table_is_not_replaced_by_a_plain_value_but_is_removed() {
    for text in [
        "[panel.title]\nmax = 3\n",
        "[panel]\ntitle.max = 3\n",
        "panel = { title.max = 3 }\n",
        "[[panel.title]]\nmax = 3\n",
    ] {
        assert!(set(text, &["panel", "title"], "1").is_err(), "{text}");
        let gone = remove(text, &["panel", "title"]).unwrap();
        assert!(!gone.contains("max"), "{text}: {gone}");
    }
    // An inline table is a value.
    check_remove(
        "[panel]\ntitle = { max = 3 }\n",
        &["panel", "title"],
        "[panel]\n",
    );
}

#[test]
fn a_path_through_something_else_than_a_table_is_refused() {
    for text in [
        "panel = 1\n",
        "[[panel]]\ntitle.max = 3\n",
        "[panel]\ntitle = 1\n",
        "[panel]\ntitle = [{ max = 3 }]\n",
        "[[panel.title]]\nmax = 3\n",
    ] {
        assert!(set(text, &NESTED, "1").is_err(), "{text}");
        assert!(remove(text, &NESTED).is_err(), "{text}");
    }
}

#[test]
fn a_table_in_several_parts_is_found_as_one() {
    // Dotted keys, and a header for a table inside them.
    let text = "[panel]\ntitle.min = 1\n\n[panel.title.font]\nsize = 9\n";
    check_set(
        text,
        &NESTED,
        "3",
        &text.replace("min = 1\n", "min = 1\ntitle.max = 3\n"),
    );
    check_set(
        text,
        &["panel", "title", "font", "bold"],
        "true",
        &format!("{text}bold = true\n"),
    );
    // The nested table stands before its parent.
    let text = "[panel.title]\nmin = 1\n\n[panel]\na = 1\n";
    check_set(text, &["panel", "b"], "2", &format!("{text}b = 2\n"));
    check_set(
        text,
        &NESTED,
        "3",
        &text.replace("min = 1\n", "min = 1\nmax = 3\n"),
    );
}
