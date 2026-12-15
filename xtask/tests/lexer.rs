//! Tests of the rule tests' lexer (`tests/common/mod.rs`, journal/D-017):
//! what it must read as code after a literal or a comment, and what it must
//! never read as code inside one.

mod common;

use std::path::Path;

use common::Kind;

/// The identifiers and keywords of `source`, in order.
fn idents(source: &str) -> Vec<String> {
    common::tokens(source)
        .into_iter()
        .filter(|token| token.kind == Kind::Ident)
        .map(|token| token.text)
        .collect()
}

#[test]
fn what_follows_a_literal_or_a_comment_is_code() {
    let cases = [
        r#"let c = '"'; after"#,
        r##"let s = r#"a " b"#; after"##,
        r###"let s = r##"a "# b"##; after"###,
        "/* a /* b */ c */ after",
        r"let q = '\''; after",
        r"let q = '\\'; after",
        r"let q = '\u{22}'; after",
        "let q = '\u{1F980}'; after",
        r#"let q = b'"'; after"#,
        r#"let s = b"\""; after"#,
        r##"let s = br#"""#; after"##,
        r#"let s = c"a\"b"; after"#,
        r##"let s = cr#"""#; after"##,
    ];
    for case in cases {
        assert_eq!(
            idents(case).last().map(String::as_str),
            Some("after"),
            "{case}"
        );
    }
}

#[test]
fn nothing_inside_a_literal_or_a_comment_is_code() {
    let cases = [
        "/* a /* b */ inside */ let x = 1;",
        "let s = \"one\ninside two\";",
        r###"let s = r##"a "# inside"##;"###,
        r#"let s = r"inside";"#,
        "// inside\nlet x = 1;",
        "/// inside\n//! inside\n/** inside */ fn f() {}",
    ];
    for case in cases {
        assert!(!idents(case).iter().any(|name| name == "inside"), "{case}");
    }
}

#[test]
fn lifetimes_and_labels_are_not_characters() {
    let tokens = common::tokens("fn f<'a>(x: &'a str) { 'outer: loop { break 'outer; } }");
    let lifetimes: Vec<&str> = tokens
        .iter()
        .filter(|token| token.kind == Kind::Lifetime)
        .map(|token| token.text.as_str())
        .collect();
    assert_eq!(lifetimes, ["'a", "'a", "'outer", "'outer"]);
    assert!(tokens.iter().all(|token| token.kind != Kind::Literal));
}

#[test]
fn a_raw_identifier_keeps_its_prefix() {
    assert_eq!(idents("let r#unsafe = 1;"), ["let", "r#unsafe"]);
    assert_eq!(idents("let r = 1;"), ["let", "r"]);
}

#[test]
fn numbers_keep_their_text() {
    let numbers: Vec<String> = common::tokens("let a = 0x401B_C004usize + 3u32; let b = 1.5;")
        .into_iter()
        .filter(|token| token.kind == Kind::Number)
        .map(|token| token.text)
        .collect();
    assert_eq!(numbers, ["0x401B_C004usize", "3u32", "1.5"]);
}

#[test]
fn tokens_keep_their_lines_and_literals_are_emptied() {
    let seen: Vec<(Kind, String, usize)> =
        common::tokens("a /* one\n two */ b \"x\ny\" c\n'z' 'life d")
            .into_iter()
            .map(|token| (token.kind, token.text, token.line))
            .collect();
    let expected = [
        (Kind::Ident, "a", 1),
        (Kind::Ident, "b", 2),
        (Kind::Literal, "", 2),
        (Kind::Ident, "c", 3),
        (Kind::Literal, "", 4),
        (Kind::Lifetime, "'life", 4),
        (Kind::Ident, "d", 4),
    ]
    .map(|(kind, text, line)| (kind, text.to_owned(), line));
    assert_eq!(seen, expected);
}

#[test]
#[should_panic(expected = "zz.rs: the rule tests cannot lex this file, line 2, column 9")]
fn a_file_that_does_not_lex_is_named() {
    common::assert_lexes(Path::new("zz.rs"), "fn f() {}\nlet s = \"open;");
}

#[test]
fn names_read_a_raw_identifier_by_its_name() {
    let names: Vec<String> = common::names("let r#p13 = r#unsafe;")
        .into_iter()
        .filter(|token| token.kind == Kind::Ident)
        .map(|token| token.text)
        .collect();
    assert_eq!(names, ["let", "p13", "unsafe"]);
}
