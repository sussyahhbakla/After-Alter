//! Tokens of ExtendScript source: ECMAScript 3 plus the preprocessor lines
//! (`#include "x"`, `//@include "x"` …), which are collected as directives.
//! A `/` is a regular expression only where the parser expects an operand,
//! so the parser asks for one ([`Lexer::regexp`]).

use crate::ast::{Directive, JsStr, Name};

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(Name),
    /// A reserved word (`var`, `function`, `true` …).
    Keyword(&'static str),
    Punct(&'static str),
    Number(f64),
    String(JsStr),
    Eof,
}

/// A token with its line and whether a line break comes before it
/// (automatic semicolons, `return`/`throw` arguments, postfix `++`).
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub tok: Tok,
    pub line: u32,
    pub newline_before: bool,
    /// Byte offset of the token's start.
    pub start: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LexError {
    pub message: String,
    pub line: u32,
}

const KEYWORDS: &[&str] = &[
    "break",
    "case",
    "catch",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "in",
    "instanceof",
    "new",
    "null",
    "return",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
];

/// Longest first, so `>>>=` wins over `>>`.
const PUNCTUATORS: &[&str] = &[
    ">>>=", "===", "!==", ">>>", "<<=", ">>=", "==", "!=", "<=", ">=", "&&", "||", "++", "--",
    "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<", ">>", "..", "::", "@", "{", "}", "(",
    ")", "[", "]", ";", ",", "<", ">", "+", "-", "*", "/", "%", "&", "|", "^", "!", "~", "?", ":",
    "=", ".",
];

/// Directive names AE's preprocessor knows.
const DIRECTIVES: &[&str] = &[
    "include",
    "includepath",
    "target",
    "targetengine",
    "script",
    "strict",
    "engine",
];

/// A piece of an XML literal ([`Lexer::xml`]).
#[derive(Debug, PartialEq)]
pub enum XmlPiece {
    Text(String),
    /// `{…}`: where its text is; `in_tag`: as an attribute's value, else between tags.
    Value {
        text: std::ops::Range<usize>,
        attribute: bool,
        in_tag: bool,
    },
}

pub struct Lexer<'s> {
    src: &'s str,
    pos: usize,
    line: u32,
    /// At the start of a line (only whitespace since the last break).
    line_start: bool,
    pub directives: Vec<Directive>,
}

/// Where the `}` is that ends what `text` begins in.
fn brace(text: &str) -> Option<usize> {
    let (mut deep, mut quote) = (0, None);
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        match (quote, c) {
            (_, '\\') => drop(chars.next()),
            (Some(q), c) if q == c => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '{') => deep += 1,
            (None, '}') if deep == 0 => return Some(i),
            (None, '}') => deep -= 1,
            _ => {}
        }
    }
    None
}

fn is_line_break(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\u{b}' | '\u{c}' | '\u{a0}' | '\u{feff}')
        || (c > '\u{7f}' && c.is_whitespace() && !is_line_break(c))
}

fn is_id_start(c: char) -> bool {
    c == '$' || c == '_' || c.is_alphabetic()
}

fn is_id_part(c: char) -> bool {
    is_id_start(c) || c.is_alphanumeric() || c == '\u{200c}' || c == '\u{200d}'
}

impl<'s> Lexer<'s> {
    pub fn new(src: &'s str) -> Self {
        Self {
            src,
            pos: 0,
            line: 1,
            line_start: true,
            directives: Vec::new(),
        }
    }

    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn peek_at(&self, n: usize) -> Option<char> {
        self.src[self.pos..].chars().nth(n)
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        if is_line_break(c) {
            // \r\n is one break.
            if !(c == '\r' && self.peek() == Some('\n')) {
                self.line += 1;
            }
            self.line_start = true;
        }
        Some(c)
    }

    fn error(&self, message: impl Into<String>) -> LexError {
        LexError {
            message: message.into(),
            line: self.line,
        }
    }

    /// Skips whitespace, comments and directive lines; whether a line break
    /// was among them.
    fn skip(&mut self) -> Result<bool, LexError> {
        let mut newline = false;
        loop {
            let Some(c) = self.peek() else {
                return Ok(newline);
            };
            if is_line_break(c) {
                self.bump();
                newline = true;
            } else if is_space(c) {
                self.bump();
            } else if c == '#' && self.line_start {
                self.directive(1);
            } else if c == '/' && self.peek_at(1) == Some('/') {
                if self.peek_at(2) == Some('@') && self.directive_follows(3) {
                    self.directive(3);
                } else {
                    while self.peek().is_some_and(|c| !is_line_break(c)) {
                        self.bump();
                    }
                }
            } else if c == '/' && self.peek_at(1) == Some('*') {
                let line = self.line;
                self.pos += 2;
                loop {
                    match self.bump() {
                        None => {
                            return Err(LexError {
                                message: "Unterminated comment".into(),
                                line,
                            });
                        }
                        Some(c) if is_line_break(c) => newline = true,
                        Some('*') if self.peek() == Some('/') => {
                            self.pos += 1;
                            break;
                        }
                        Some(_) => {}
                    }
                }
            } else {
                return Ok(newline);
            }
        }
    }

    /// Whether a known directive name starts `skip` bytes ahead.
    fn directive_follows(&self, skip: usize) -> bool {
        let rest = &self.src[self.pos + skip..];
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphabetic())
            .collect();
        DIRECTIVES.contains(&name.to_ascii_lowercase().as_str())
    }

    /// Reads a directive line whose name starts `skip` bytes ahead.
    fn directive(&mut self, skip: usize) {
        let line = self.line;
        self.pos += skip;
        let start = self.pos;
        while self.peek().is_some_and(|c| !is_line_break(c)) {
            self.bump();
        }
        let text = self.src[start..self.pos].trim();
        let (name, argument) = text
            .split_once(|c: char| c.is_whitespace())
            .unwrap_or((text, ""));
        let argument = argument.trim().trim_end_matches(';').trim();
        let argument = argument
            .strip_prefix('"')
            .and_then(|a| a.strip_suffix('"'))
            .or_else(|| {
                argument
                    .strip_prefix('\'')
                    .and_then(|a| a.strip_suffix('\''))
            })
            .unwrap_or(argument);
        self.directives.push(Directive {
            name: name.to_ascii_lowercase(),
            argument: argument.to_owned(),
            line,
        });
    }

    /// The next token.
    pub fn next(&mut self) -> Result<Token, LexError> {
        let newline_before = self.skip()?;
        self.line_start = false;
        let start = self.pos;
        let line = self.line;
        let tok = self.token()?;
        Ok(Token {
            tok,
            line,
            newline_before,
            start,
        })
    }

    fn token(&mut self) -> Result<Tok, LexError> {
        let Some(c) = self.peek() else {
            return Ok(Tok::Eof);
        };
        if is_id_start(c) || c == '\\' {
            let name = self.identifier()?;
            return Ok(match KEYWORDS.iter().find(|k| **k == name.as_str()) {
                Some(k) => Tok::Keyword(k),
                None => Tok::Ident(name.into()),
            });
        }
        if c.is_ascii_digit() || (c == '.' && self.peek_at(1).is_some_and(|d| d.is_ascii_digit())) {
            return self.number().map(Tok::Number);
        }
        if c == '"' || c == '\'' {
            return self.string(c).map(Tok::String);
        }
        let rest = &self.src[self.pos..];
        match PUNCTUATORS.iter().find(|p| rest.starts_with(**p)) {
            Some(p) => {
                self.pos += p.len();
                Ok(Tok::Punct(p))
            }
            None => Err(self.error(format!("Illegal character: {c}"))),
        }
    }

    fn identifier(&mut self) -> Result<String, LexError> {
        let mut out = String::new();
        loop {
            match self.peek() {
                Some('\\') => {
                    self.bump();
                    if self.bump() != Some('u') {
                        return Err(self.error("Illegal character: \\"));
                    }
                    let c = self.hex(4).and_then(char::from_u32);
                    out.push(c.ok_or_else(|| self.error("Illegal character: \\"))?);
                }
                Some(c)
                    if (out.is_empty() && is_id_start(c)) || (!out.is_empty() && is_id_part(c)) =>
                {
                    out.push(c);
                    self.bump();
                }
                _ => return Ok(out),
            }
        }
    }

    /// `n` hex digits as a number.
    fn hex(&mut self, n: usize) -> Option<u32> {
        let mut v = 0;
        for _ in 0..n {
            let d = self.peek()?.to_digit(16)?;
            self.bump();
            v = v * 16 + d;
        }
        Some(v)
    }

    fn number(&mut self) -> Result<f64, LexError> {
        let start = self.pos;
        let rest = &self.src[start..];
        if rest.starts_with("0x") || rest.starts_with("0X") {
            self.pos += 2;
            let digits = self.take_while(|c| c.is_ascii_hexdigit());
            if digits.is_empty() {
                return Err(self.error("Bad number"));
            }
            let v = digits
                .chars()
                .fold(0.0, |v, d| v * 16.0 + f64::from(d.to_digit(16).unwrap()));
            return self.end_number(v);
        }
        // Legacy octal (`0777`), unless a digit 8 or 9 makes it decimal.
        let int = rest
            .bytes()
            .take_while(u8::is_ascii_digit)
            .collect::<Vec<_>>();
        if int.len() > 1 && int[0] == b'0' && int.iter().all(|d| (b'0'..=b'7').contains(d)) {
            self.pos += int.len();
            let v = int[1..]
                .iter()
                .fold(0.0, |v, d| v * 8.0 + f64::from(d - b'0'));
            return self.end_number(v);
        }
        self.take_while(|c| c.is_ascii_digit());
        if self.peek() == Some('.') {
            self.bump();
            self.take_while(|c| c.is_ascii_digit());
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            let mark = self.pos;
            self.bump();
            if matches!(self.peek(), Some('+' | '-')) {
                self.bump();
            }
            if self.take_while(|c| c.is_ascii_digit()).is_empty() {
                self.pos = mark;
                return Err(self.error("Bad number"));
            }
        }
        let text = &self.src[start..self.pos];
        let v = text.parse::<f64>().map_err(|_| self.error("Bad number"))?;
        self.end_number(v)
    }

    /// A number may not run straight into a name (`3in`).
    fn end_number(&self, v: f64) -> Result<f64, LexError> {
        match self.peek() {
            Some(c) if is_id_start(c) || c.is_ascii_digit() => Err(self.error("Bad number")),
            _ => Ok(v),
        }
    }

    fn take_while(&mut self, f: impl Fn(char) -> bool) -> &'s str {
        let start = self.pos;
        while self.peek().is_some_and(&f) {
            self.bump();
        }
        &self.src[start..self.pos]
    }

    /// Also ExtendScript's `"""…"""` and `'''…'''`, which go on over lines and can have quotes in
    /// them.
    fn string(&mut self, quote: char) -> Result<JsStr, LexError> {
        let line = self.line;
        let quotes = |s: &Self| (0..3).all(|n| s.peek_at(n) == Some(quote));
        let three = quotes(self);
        for _ in 0..if three { 3 } else { 1 } {
            self.bump();
        }
        let mut out: Vec<u16> = Vec::new();
        let unterminated = || LexError {
            message: "Unterminated string constant".into(),
            line,
        };
        loop {
            let c = self.peek().ok_or_else(unterminated)?;
            if three {
                // (Of more quotes the last three end it.)
                if c == quote && quotes(self) && self.peek_at(3) != Some(quote) {
                    self.pos += 3 * quote.len_utf8();
                    return Ok(out.into());
                }
                self.bump();
                if is_line_break(c) {
                    if c == '\r' && self.peek() == Some('\n') {
                        self.bump();
                    }
                    out.push(10);
                    continue;
                }
            } else {
                if is_line_break(c) {
                    return Err(unterminated());
                }
                self.bump();
                if c == quote {
                    return Ok(out.into());
                }
            }
            if c != '\\' {
                let mut buf = [0u16; 2];
                out.extend_from_slice(c.encode_utf16(&mut buf));
                continue;
            }
            let e = self.bump().ok_or_else(unterminated)?;
            let unit = match e {
                'b' => 8,
                't' => 9,
                'n' => 10,
                'v' => 11,
                'f' => 12,
                'r' => 13,
                // (Without its digits it is the letter, and what follows stays.)
                'x' | 'u' => {
                    let at = self.pos;
                    match self.hex(if e == 'x' { 2 } else { 4 }) {
                        Some(unit) => unit as u16,
                        None => {
                            self.pos = at;
                            e as u16
                        }
                    }
                }
                // A string that goes on in the next line has the line's end in it.
                c if is_line_break(c) => {
                    if c == '\r' && self.peek() == Some('\n') {
                        self.bump();
                    }
                    10
                }
                // Legacy octal escapes (`\0`, `\101`).
                '0'..='7' => {
                    let mut v = e.to_digit(8).unwrap();
                    let max = if e <= '3' { 2 } else { 1 };
                    for _ in 0..max {
                        match self.peek().and_then(|d| d.to_digit(8)) {
                            Some(d) => {
                                self.bump();
                                v = v * 8 + d;
                            }
                            None => break,
                        }
                    }
                    v as u16
                }
                other => {
                    let mut buf = [0u16; 2];
                    out.extend_from_slice(other.encode_utf16(&mut buf));
                    continue;
                }
            };
            out.push(unit);
        }
    }

    pub fn source(&self) -> &'s str {
        self.src
    }

    /// The rest of an XML literal; the lexer stands right after its `<`. Of a list (`<>…</>`)
    /// what is in it.
    pub fn xml(&mut self) -> Result<Vec<XmlPiece>, LexError> {
        let line = self.line;
        let src = self.src;
        let unended = || LexError {
            message: "Unterminated XML literal".into(),
            line,
        };
        let list = src[self.pos..].starts_with('>');
        let mut at = self.pos + usize::from(list);
        let mut pieces: Vec<XmlPiece> = Vec::new();
        let mut text = if list { String::new() } else { "<".to_owned() };
        let mut depth = 1usize;
        let mut in_tag = !list;
        // (The tag begun is an end tag; its last character.)
        let (mut ends, mut last) = (false, '<');
        while depth > 0 {
            let rest = &src[at..];
            let c = rest.chars().next().ok_or_else(unended)?;
            let whole = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")];
            let whole = whole
                .iter()
                .find(|(open, _)| !in_tag && rest.starts_with(open));
            if let Some((_, close)) = whole {
                let end = rest.find(close).ok_or_else(unended)? + close.len();
                text.push_str(&rest[..end]);
                at += end;
                continue;
            }
            match c {
                '{' => {
                    let end = at + 1 + brace(&rest[1..]).ok_or_else(unended)?;
                    pieces.push(XmlPiece::Text(std::mem::take(&mut text)));
                    pieces.push(XmlPiece::Value {
                        text: at + 1..end,
                        attribute: in_tag && last == '=',
                        in_tag,
                    });
                    at = end + 1;
                    last = '}';
                    continue;
                }
                '"' | '\'' if in_tag => {
                    let end = 1 + rest[1..].find(c).ok_or_else(unended)? + 1;
                    text.push_str(&rest[..end]);
                    at += end;
                    last = c;
                    continue;
                }
                '<' if !in_tag => {
                    in_tag = true;
                    ends = rest.starts_with("</");
                    depth += usize::from(!ends);
                }
                '>' if in_tag => {
                    in_tag = false;
                    if ends || last == '/' {
                        depth -= 1;
                    }
                    if depth == 0 && list {
                        // (Its `</` stays out.)
                        let from = text.rfind("</").unwrap_or(text.len());
                        text.truncate(from);
                        at += 1;
                        break;
                    }
                }
                _ => {}
            }
            text.push(c);
            if !c.is_whitespace() {
                last = c;
            }
            at += c.len_utf8();
        }
        pieces.push(XmlPiece::Text(text));
        self.line += src[self.pos..at].matches('\n').count() as u32;
        self.pos = at;
        Ok(pieces)
    }

    /// Reads a regular expression literal; the parser already took its `/`
    /// (or `/=`, whose `=` starts the pattern).
    pub fn regexp(&mut self, started_with_eq: bool) -> Result<(JsStr, String), LexError> {
        let line = self.line;
        let mut pattern = String::new();
        if started_with_eq {
            pattern.push('=');
        }
        let mut class = false;
        loop {
            let c = self.bump().filter(|c| !is_line_break(*c)).ok_or(LexError {
                message: "Unterminated regular expression".into(),
                line,
            })?;
            match c {
                '\\' => {
                    pattern.push(c);
                    let e = self.bump().filter(|c| !is_line_break(*c)).ok_or(LexError {
                        message: "Unterminated regular expression".into(),
                        line,
                    })?;
                    pattern.push(e);
                }
                '[' => {
                    class = true;
                    pattern.push(c);
                }
                ']' => {
                    class = false;
                    pattern.push(c);
                }
                '/' if !class => break,
                _ => pattern.push(c),
            }
        }
        let flags = self.take_while(is_id_part).to_owned();
        Ok((pattern.encode_utf16().collect(), flags))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(src: &str) -> Vec<Tok> {
        let mut lx = Lexer::new(src);
        let mut out = Vec::new();
        loop {
            let t = lx.next().unwrap();
            if t.tok == Tok::Eof {
                return out;
            }
            out.push(t.tok);
        }
    }

    #[test]
    fn numbers_strings_and_punctuators() {
        assert_eq!(
            toks("0x1F 017 019 .5 1e3 'a\\x41\\101' >>>="),
            [
                Tok::Number(31.0),
                Tok::Number(15.0),
                Tok::Number(19.0),
                Tok::Number(0.5),
                Tok::Number(1000.0),
                Tok::String(crate::ast::js_str("aAA")),
                Tok::Punct(">>>="),
            ]
        );
    }

    #[test]
    fn directives_are_collected_not_tokens() {
        let mut lx =
            Lexer::new("#target aftereffects\n//@include \"lib.jsx\"\n#targetengine 'panel';\nx");
        assert_eq!(lx.next().unwrap().tok, Tok::Ident("x".into()));
        let d: Vec<_> = lx
            .directives
            .iter()
            .map(|d| (d.name.as_str(), d.argument.as_str(), d.line))
            .collect();
        assert_eq!(
            d,
            [
                ("target", "aftereffects", 1),
                ("include", "lib.jsx", 2),
                ("targetengine", "panel", 3)
            ]
        );
    }

    #[test]
    fn lines_and_breaks() {
        let mut lx = Lexer::new("a /* x\n y */ b\r\nc");
        let a = lx.next().unwrap();
        let b = lx.next().unwrap();
        let c = lx.next().unwrap();
        assert_eq!((a.line, b.line, c.line), (1, 2, 3));
        assert!(!a.newline_before && b.newline_before && c.newline_before);
    }

    #[test]
    fn unterminated_strings_name_their_line() {
        let mut lx = Lexer::new("\n'abc");
        assert_eq!(lx.next().unwrap_err().line, 2);
    }
}
