use crate::{Diagnostic, DiagnosticKind};
use std::cell::Cell;
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TokenKind {
    Word(String),
    Integer(String),
    Real(String),
    Text(String),
    Character(u16),
    Symbol(String),
    End,
}

#[derive(Clone, Debug)]
pub(crate) struct Token {
    pub(crate) kind: TokenKind,
    pub(crate) line: usize,
    pub(crate) column: usize,
    pub(crate) range: Range<usize>,
}

impl Token {
    pub(crate) fn is_word(&self, expected: &str) -> bool {
        matches!(&self.kind, TokenKind::Word(word) if word == expected)
    }

    pub(crate) fn is_symbol(&self, expected: &str) -> bool {
        matches!(&self.kind, TokenKind::Symbol(symbol) if symbol == expected)
    }
}

pub(crate) fn lex(source: &str) -> Result<Vec<Token>, Vec<Diagnostic>> {
    let (tokens, errors) = Lexer::new(source).scan();
    if errors.is_empty() {
        Ok(tokens)
    } else {
        Err(errors)
    }
}

/// Tokenizes for editor recovery, retaining invalid characters as tokens.
pub(crate) fn lex_for_editor(source: &str) -> Vec<Token> {
    Lexer::new(source).scan().0
}

/// Returns the first native token without scanning the rest of the document.
pub(crate) fn first_for_editor(source: &str) -> Option<Token> {
    let mut lexer = Lexer::new(source);
    while let Some(character) = lexer.peek(0) {
        lexer.scan_token(character);
        if let Some(token) = lexer.tokens.pop() {
            return Some(token);
        }
    }
    None
}

struct Lexer<'a> {
    source: &'a str,
    index: usize,
    line: usize,
    column: usize,
    errors: Vec<Diagnostic>,
    tokens: Vec<Token>,
    token_start: usize,
    cancelled: Option<&'a dyn Fn() -> bool>,
    next_check: Cell<usize>,
    stopped: Cell<bool>,
}

impl<'a> Lexer<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            index: 0,
            line: 1,
            column: 1,
            errors: Vec::new(),
            tokens: Vec::new(),
            token_start: 0,
            cancelled: None,
            next_check: Cell::new(0),
            stopped: Cell::new(false),
        }
    }

    fn scan(mut self) -> (Vec<Token>, Vec<Diagnostic>) {
        while let Some(character) = self.peek(0) {
            self.scan_token(character);
        }
        self.tokens.push(Token {
            kind: TokenKind::End,
            line: self.line,
            column: self.column,
            range: self.index..self.index,
        });
        (self.tokens, self.errors)
    }

    fn scan_token(&mut self, character: char) {
        self.token_start = self.index;
        let tokens_before = self.tokens.len();
        if matches!(character, ' ' | '\t') {
            self.skip_horizontal_whitespace();
        } else if character.is_whitespace() {
            self.advance();
        } else if character == '/' && self.peek(1) == Some('/') {
            self.line_comment();
        } else if character == '/' && self.peek(1) == Some('*') {
            self.block_comment();
        } else if character == '"' {
            self.quoted_text(true);
        } else if character == '\'' {
            self.quoted_character();
        } else if character.is_ascii_digit() {
            self.number();
        } else if character.is_alphabetic() || character == '_' {
            self.word();
        } else {
            self.symbol();
        }
        if matches!(character, '"' | '\'')
            && self.tokens.len() == tokens_before
            && self.index > self.token_start
        {
            self.push(TokenKind::Symbol(String::new()), self.line, self.column);
        }
    }

    fn skip_horizontal_whitespace(&mut self) {
        let remaining = &self.source[self.index..];
        let skipped = remaining
            .bytes()
            .take_while(|byte| matches!(byte, b' ' | b'\t'))
            .count();
        self.index += skipped;
        self.column += skipped;
    }

    fn peek(&self, offset: usize) -> Option<char> {
        if self.stopped.get() {
            return None;
        }
        if let Some(cancelled) = self.cancelled
            && self.index >= self.next_check.get()
        {
            if cancelled() {
                self.stopped.set(true);
                return None;
            }
            self.next_check.set(self.index.saturating_add(4096));
        }
        self.source.get(self.index..)?.chars().nth(offset)
    }

    fn advance(&mut self) -> Option<char> {
        let character = self.peek(0)?;
        self.index += character.len_utf8();
        if character == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(character)
    }

    fn push(&mut self, kind: TokenKind, line: usize, column: usize) {
        self.tokens.push(Token {
            kind,
            line,
            column,
            range: self.token_start..self.index,
        });
    }

    fn error(&mut self, message: impl Into<String>, line: usize, column: usize) {
        self.errors.push(Diagnostic::new(
            DiagnosticKind::Lexical,
            message,
            line,
            column,
        ));
    }

    fn line_comment(&mut self) {
        while self.peek(0).is_some_and(|character| character != '\n') {
            self.advance();
        }
    }

    fn block_comment(&mut self) {
        let line = self.line;
        let column = self.column;
        self.advance();
        self.advance();
        while self.peek(0).is_some() {
            if self.peek(0) == Some('*') && self.peek(1) == Some('/') {
                self.advance();
                self.advance();
                return;
            }
            self.advance();
        }
        self.error("comentário de bloco sem fechamento", line, column);
    }

    fn quoted_text(&mut self, capture: bool) -> bool {
        let line = self.line;
        let column = self.column;
        self.advance();
        let mut value = String::new();
        let mut closed = false;
        while let Some(character) = self.advance() {
            let decoded = match character {
                '"' => {
                    closed = true;
                    break;
                }
                '\\' => match self.advance() {
                    Some('n') => Some('\n'),
                    Some('r') => Some('\r'),
                    Some('t') => Some('\t'),
                    Some('0') => Some('\0'),
                    escaped => escaped,
                },
                '\n' => {
                    self.error("texto literal não pode atravessar uma linha", line, column);
                    break;
                }
                character => Some(character),
            };
            if capture && let Some(character) = decoded {
                value.push(character);
            }
        }
        if closed && capture {
            self.push(TokenKind::Text(value), line, column);
        } else if !closed
            && !self
                .errors
                .iter()
                .any(|error| error.line == line && error.column == column)
        {
            self.error("texto literal sem fechamento", line, column);
        }
        closed
    }

    fn quoted_character(&mut self) {
        let line = self.line;
        let column = self.column;
        self.advance();
        let value = match self.advance() {
            Some('\\') => match self.advance() {
                Some('n') => Some('\n'),
                Some('r') => Some('\r'),
                Some('t') => Some('\t'),
                Some(escaped) => Some(escaped),
                None => None,
            },
            Some('\'') | Some('\n') | None => None,
            Some(character) => Some(character),
        };
        if self.peek(0) != Some('\'') {
            self.error(
                "literal de caractere deve conter exatamente um caractere",
                line,
                column,
            );
            while self
                .peek(0)
                .is_some_and(|character| character != '\'' && character != '\n')
            {
                self.advance();
            }
        }
        if self.peek(0) == Some('\'') {
            self.advance();
        }
        if let Some(character) = value {
            let mut units = [0; 2];
            let encoded = character.encode_utf16(&mut units);
            if encoded.len() != 1 {
                self.error(
                    "literal de caractere deve caber em uma unidade UTF-16",
                    line,
                    column,
                );
            } else {
                self.push(TokenKind::Character(encoded[0]), line, column);
            }
        }
    }

    fn number(&mut self) {
        let line = self.line;
        let column = self.column;
        let mut value = String::new();
        while self
            .peek(0)
            .is_some_and(|character| character.is_ascii_digit())
        {
            value.push(self.advance().unwrap_or_default());
        }
        let mut is_real = false;
        if self.peek(0) == Some('.') && self.peek(1).is_some_and(|c| c.is_ascii_digit()) {
            is_real = true;
            value.push(self.advance().unwrap_or_default());
            while self
                .peek(0)
                .is_some_and(|character| character.is_ascii_digit())
            {
                value.push(self.advance().unwrap_or_default());
            }
        }
        if matches!(self.peek(0), Some('e' | 'E')) {
            let exponent_offset =
                usize::from(self.peek(1) == Some('+') || self.peek(1) == Some('-'));
            if self
                .peek(1 + exponent_offset)
                .is_some_and(|character| character.is_ascii_digit())
            {
                is_real = true;
                value.push(self.advance().unwrap_or_default());
                if matches!(self.peek(0), Some('+' | '-')) {
                    value.push(self.advance().unwrap_or_default());
                }
                while self
                    .peek(0)
                    .is_some_and(|character| character.is_ascii_digit())
                {
                    value.push(self.advance().unwrap_or_default());
                }
            }
        }
        self.push(
            if is_real {
                TokenKind::Real(value)
            } else {
                TokenKind::Integer(value)
            },
            line,
            column,
        );
    }

    fn word(&mut self) {
        let line = self.line;
        let column = self.column;
        let mut word = String::new();
        while self
            .peek(0)
            .is_some_and(|character| character.is_alphanumeric() || character == '_')
        {
            word.push(self.advance().unwrap_or_default());
        }
        self.push(TokenKind::Word(word), line, column);
    }

    fn symbol(&mut self) {
        let line = self.line;
        let column = self.column;
        let character = self.advance().unwrap_or_default();
        if matches!(character, '=' | '!' | '<' | '>') && self.peek(0) == Some('=') {
            let mut symbol = String::from(character);
            symbol.push(self.advance().unwrap_or_default());
            self.push(TokenKind::Symbol(symbol), line, column);
        } else if matches!(
            character,
            '(' | ')'
                | '['
                | ']'
                | ','
                | ';'
                | ':'
                | '='
                | '<'
                | '>'
                | '+'
                | '-'
                | '*'
                | '/'
                | '\\'
                | '%'
                | '!'
        ) {
            self.push(TokenKind::Symbol(character.to_string()), line, column);
        } else {
            self.error(format!("caractere inesperado '{character}'"), line, column);
            self.push(TokenKind::Symbol(character.to_string()), line, column);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{TokenKind, lex};

    #[test]
    fn unicode_source_keeps_scalar_columns() {
        let tokens = lex("\"ação\"").expect("the source should tokenize");

        assert!(matches!(&tokens[0].kind, TokenKind::Text(text) if text == "ação"));
        assert_eq!(tokens.last().expect("EOF token should exist").column, 7);
    }
}

/// Visits the same quoted and comment forms used by the lexer, even if incomplete.
pub(crate) fn visit_regions(
    source: &str,
    cancelled: &dyn Fn() -> bool,
    mut visit: impl FnMut(Range<usize>, bool, bool),
) -> bool {
    let mut lexer = Lexer::new(source);
    lexer.cancelled = Some(cancelled);
    while let Some(character) = lexer.peek(0) {
        let start = lexer.index;
        let literal_closed = match character {
            '"' => Some(lexer.quoted_text(false)),
            '\'' => {
                lexer.quoted_character();
                Some(lexer.errors.is_empty() && !lexer.tokens.is_empty())
            }
            '/' if lexer.peek(1) == Some('/') => {
                lexer.line_comment();
                None
            }
            '/' if lexer.peek(1) == Some('*') => {
                lexer.block_comment();
                None
            }
            _ => {
                lexer.advance();
                continue;
            }
        };
        let literal = literal_closed.is_some();
        let mut end = lexer.index;
        if literal
            && source
                .get(start..end)
                .is_some_and(|text| text.ends_with('\n'))
        {
            end -= 1;
        }
        let closed = literal_closed.unwrap_or_else(|| {
            source[start..end].starts_with("/*")
                && source[start..end].ends_with("*/")
                && end.saturating_sub(start) >= 4
        });
        if end > start {
            visit(start..end, literal, closed);
        }
        lexer.tokens.clear();
        lexer.errors.clear();
    }
    !lexer.stopped.get() && !cancelled()
}

pub(crate) fn lex_for_editor_cancelled(
    source: &str,
    cancelled: &dyn Fn() -> bool,
) -> Option<Vec<Token>> {
    let mut lexer = Lexer::new(source);
    lexer.cancelled = Some(cancelled);
    let (tokens, _) = lexer.scan();
    (!cancelled()
        && tokens
            .last()
            .is_some_and(|token| token.range.start == source.len()))
    .then_some(tokens)
}
