//! The tokens of Rust code for the rule tests, so that what they look for
//! is read in code only: never in a comment, a string or a character
//! literal.
//!
//! The rules are textual on purpose: they must see the sources of the
//! cross-compiled crates, which the host cannot build. Reading a line at a
//! time, cut at the first `//`, was not enough: the character literal `'"'`
//! opened a string that hid the rest of the line, and a raw string or a
//! nested block comment fooled it the same way (issue #95). The tokens come
//! from `proc-macro2`'s lexer, used outside any procedural macro: it knows
//! every literal the language has and nested block comments, as `syn`
//! does, and it was already in the dependency graph through the derives
//! (journal/D-017). This module flattens its tree into a list of tokens
//! with their lines, literals emptied. It is not a parser: a macro's input
//! is tokens like any other code, and what a macro expands to is not seen.

#![allow(
    dead_code,
    unreachable_pub,
    reason = "each test file uses part of this module: an expectation would fail in some of them"
)]

use std::path::Path;

use proc_macro2::{Delimiter, Spacing, TokenStream, TokenTree};

/// What a token is, as far as the rules need to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// An identifier or a keyword; a raw identifier keeps its `r#`, so that
    /// `r#unsafe` is not the keyword.
    Ident,
    /// A lifetime or a label, `'a`, its text with the quote.
    Lifetime,
    /// A number, its text as written (`0x401B_C000`, `3u32`).
    Number,
    /// A string, character or byte literal; its text is empty, so that no
    /// rule ever reads inside one.
    Literal,
    /// One character of punctuation: `::` is two `:` tokens, a group's
    /// delimiters are `(`, `)`, `[`, `]`, `{` and `}`.
    Punct,
}

/// One token of code and the line it starts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// What it is.
    pub kind: Kind,
    /// Its text, empty for a literal.
    pub text: String,
    /// Its line, from 1.
    pub line: usize,
}

impl Token {
    /// Whether this token is the identifier or keyword `name`.
    pub fn is_ident(&self, name: &str) -> bool {
        self.kind == Kind::Ident && self.text == name
    }

    /// Whether this token is the punctuation `character`.
    pub fn is_punct(&self, character: char) -> bool {
        self.kind == Kind::Punct && self.text.len() == 1 && self.text.starts_with(character)
    }
}

/// The tokens of `source`, or why it does not lex: the place and that
/// line's text.
fn lex(source: &str) -> Result<Vec<Token>, String> {
    let stream: TokenStream = source.parse().map_err(|error: proc_macro2::LexError| {
        let start = error.span().start();
        let text = source
            .lines()
            .nth(start.line.saturating_sub(1))
            .unwrap_or("");
        format!(
            "line {}, column {} (`{}`): {error}",
            start.line,
            start.column + 1,
            text.trim()
        )
    })?;
    let mut tokens = Vec::new();
    flatten(stream, &mut tokens);
    Ok(tokens)
}

/// The tokens of `source`, comments dropped and literals emptied.
///
/// A doc comment comes out as the attribute it stands for, `#[doc = "…"]`,
/// its text a literal. Code that does not lex (an unclosed delimiter or
/// literal) is a failure of the rule reading it; a rule reading files
/// checks each with [`assert_lexes`] first, so that the failure names it.
pub fn tokens(source: &str) -> Vec<Token> {
    lex(source).unwrap_or_else(|why| panic!("the rule tests cannot lex this code, {why}"))
}

/// Fails, naming `path`, if `source`, its text, does not lex: a rule cannot
/// read it, so it cannot say the file keeps it.
pub fn assert_lexes(path: &Path, source: &str) {
    if let Err(why) = lex(source) {
        panic!(
            "{}: the rule tests cannot lex this file, {why}",
            path.display()
        );
    }
}

/// The tokens of `source` as [`tokens`] reads them, raw identifiers by
/// their name: `r#p13` is the identifier `p13`. For the rules that compare
/// names; `unsafe_rule.rs` keeps [`tokens`], where `r#unsafe` is not the
/// keyword.
pub fn names(source: &str) -> Vec<Token> {
    let mut tokens = tokens(source);
    for token in &mut tokens {
        if token.kind == Kind::Ident && token.text.starts_with("r#") {
            token.text.drain(..2);
        }
    }
    tokens
}

/// Appends the tokens of `stream` to `tokens`, each group's contents
/// between its delimiters, and a lifetime (a `'` joined to an identifier)
/// as one token.
fn flatten(stream: TokenStream, tokens: &mut Vec<Token>) {
    let mut trees = stream.into_iter().peekable();
    while let Some(tree) = trees.next() {
        let line = tree.span().start().line;
        let mut push = |kind, text: String| tokens.push(Token { kind, text, line });
        match tree {
            TokenTree::Ident(ident) => push(Kind::Ident, ident.to_string()),
            TokenTree::Punct(punct)
                if punct.as_char() == '\'' && punct.spacing() == Spacing::Joint =>
            {
                let name = match trees.peek() {
                    Some(TokenTree::Ident(ident)) => ident.to_string(),
                    _ => String::new(),
                };
                if name.is_empty() {
                    push(Kind::Punct, "'".to_owned());
                } else {
                    trees.next();
                    push(Kind::Lifetime, format!("'{name}"));
                }
            }
            TokenTree::Punct(punct) => push(Kind::Punct, punct.as_char().to_string()),
            TokenTree::Literal(literal) => {
                let text = literal.to_string();
                if text.starts_with(|c: char| c.is_ascii_digit()) {
                    push(Kind::Number, text);
                } else {
                    push(Kind::Literal, String::new());
                }
            }
            TokenTree::Group(group) => {
                let (open, close) = match group.delimiter() {
                    Delimiter::Parenthesis => ("(", ")"),
                    Delimiter::Bracket => ("[", "]"),
                    Delimiter::Brace => ("{", "}"),
                    Delimiter::None => ("", ""),
                };
                if !open.is_empty() {
                    push(Kind::Punct, open.to_owned());
                }
                flatten(group.stream(), tokens);
                if !close.is_empty() {
                    tokens.push(Token {
                        kind: Kind::Punct,
                        text: close.to_owned(),
                        line: group.span_close().start().line,
                    });
                }
            }
        }
    }
}
