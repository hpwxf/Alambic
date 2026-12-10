//! A small Rust lexer shared by the rule tests (`unsafe_rule.rs`,
//! `pin_rule.rs`, `applet_guides.rs`), so that what they look for is read in
//! code only: never in a comment, a string or a character literal.
//!
//! The rules are textual on purpose: they must see the sources of the
//! cross-compiled crates, which the host cannot build, and they hold no
//! dependency (journal/D-065). Reading a line at a time, cut at the first
//! `//`, was not enough: the character literal `'"'` opened a string that
//! hid the rest of the line, and a raw string or a nested block comment
//! fooled it the same way (issue #95). This lexer reads a whole file and
//! knows every literal the language has: strings, byte and C strings, raw
//! strings with any number of `#`, characters and bytes with their escapes,
//! lifetimes and labels (which start with `'` too), raw identifiers, and
//! block comments nested to any depth. It is not a parser: a macro's input
//! is tokens like any other code.

#![allow(
    dead_code,
    unreachable_pub,
    reason = "each test file uses part of this module: an expectation would fail in some of them"
)]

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
    /// One character of punctuation: `::` is two `:` tokens.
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

/// The source being read, a character at a time, and the current line.
struct Reader {
    chars: Vec<char>,
    at: usize,
    line: usize,
}

impl Reader {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    /// Moves past one character, counting lines.
    fn bump(&mut self) -> Option<char> {
        let character = self.peek(0)?;
        self.at += 1;
        if character == '\n' {
            self.line += 1;
        }
        Some(character)
    }

    /// Moves past an identifier's characters, and returns them.
    fn ident_tail(&mut self) -> String {
        let mut text = String::new();
        while let Some(character) = self.peek(0).filter(|&c| is_ident_continue(c)) {
            text.push(character);
            self.bump();
        }
        text
    }

    /// Moves past a quoted literal whose opening `quote` was read, its
    /// escapes included.
    fn quoted(&mut self, quote: char) {
        while let Some(character) = self.bump() {
            if character == '\\' {
                self.bump();
            } else if character == quote {
                return;
            }
        }
    }

    /// Moves past a raw string's body, from after its opening `"`, up to a
    /// `"` followed by `hashes` times `#`.
    fn raw(&mut self, hashes: usize) {
        while let Some(character) = self.bump() {
            if character == '"' && (0..hashes).all(|offset| self.peek(offset) == Some('#')) {
                for _ in 0..hashes {
                    self.bump();
                }
                return;
            }
        }
    }

    /// Moves past a block comment, from after its opening `/*`, nested
    /// ones included.
    fn block_comment(&mut self) {
        let mut depth = 1_usize;
        while depth > 0 {
            match (self.bump(), self.peek(0)) {
                (None, _) => return,
                (Some('/'), Some('*')) => {
                    self.bump();
                    depth += 1;
                }
                (Some('*'), Some('/')) => {
                    self.bump();
                    depth -= 1;
                }
                _ => {}
            }
        }
    }

    /// If a raw string starts here, after a prefix of `skip` characters
    /// (`r`, `br` or `cr`), the number of its `#`.
    fn raw_string_at(&self, skip: usize) -> Option<usize> {
        let mut hashes = 0;
        while self.peek(skip + hashes) == Some('#') {
            hashes += 1;
        }
        (self.peek(skip + hashes) == Some('"')).then_some(hashes)
    }
}

fn is_ident_start(character: char) -> bool {
    character == '_' || character.is_alphabetic()
}

fn is_ident_continue(character: char) -> bool {
    character == '_' || character.is_alphanumeric()
}

/// The tokens of `source`, comments dropped and literals emptied.
pub fn tokens(source: &str) -> Vec<Token> {
    let mut reader = Reader {
        chars: source.chars().collect(),
        at: 0,
        line: 1,
    };
    let mut tokens = Vec::new();
    while let Some(character) = reader.peek(0) {
        let line = reader.line;
        let mut push = |kind, text: String| tokens.push(Token { kind, text, line });
        let next = reader.peek(1);
        if character.is_whitespace() {
            reader.bump();
        } else if character == '/' && next == Some('/') {
            while reader.peek(0).is_some_and(|c| c != '\n') {
                reader.bump();
            }
        } else if character == '/' && next == Some('*') {
            reader.at += 2;
            reader.block_comment();
        } else if let Some((skip, hashes)) = raw_string_prefix(&reader) {
            reader.at += skip + hashes + 1;
            reader.raw(hashes);
            push(Kind::Literal, String::new());
        } else if matches!(
            (character, next),
            ('b' | 'c', Some('"')) | ('b', Some('\''))
        ) {
            reader.bump();
            let quote = reader.bump().expect("the quote just peeked");
            reader.quoted(quote);
            push(Kind::Literal, String::new());
        } else if character == 'r'
            && next == Some('#')
            && reader.peek(2).is_some_and(is_ident_start)
        {
            reader.at += 2;
            let name = reader.ident_tail();
            push(Kind::Ident, format!("r#{name}"));
        } else if is_ident_start(character) {
            let name = reader.ident_tail();
            push(Kind::Ident, name);
        } else if character.is_ascii_digit() {
            let mut number = reader.ident_tail();
            if reader.peek(0) == Some('.') && reader.peek(1).is_some_and(|c| c.is_ascii_digit()) {
                reader.bump();
                number.push('.');
                number.push_str(&reader.ident_tail());
            }
            push(Kind::Number, number);
        } else if character == '"' {
            reader.bump();
            reader.quoted('"');
            push(Kind::Literal, String::new());
        } else if character == '\'' {
            // A character literal is `'\…'` or one character then `'`;
            // anything else after a quote is a lifetime or a label.
            if next == Some('\\') || reader.peek(2) == Some('\'') {
                reader.bump();
                reader.quoted('\'');
                push(Kind::Literal, String::new());
            } else {
                reader.bump();
                let name = reader.ident_tail();
                push(Kind::Lifetime, format!("'{name}"));
            }
        } else {
            reader.bump();
            push(Kind::Punct, character.to_string());
        }
    }
    tokens
}

/// If a raw string starts at the reader (`r"`, `r#"`, `br##"`, `cr"`…),
/// the length of its prefix and its number of `#`.
fn raw_string_prefix(reader: &Reader) -> Option<(usize, usize)> {
    let skip = match (reader.peek(0)?, reader.peek(1)) {
        ('r', _) => 1,
        ('b' | 'c', Some('r')) => 2,
        _ => return None,
    };
    reader.raw_string_at(skip).map(|hashes| (skip, hashes))
}
