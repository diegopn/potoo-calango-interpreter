use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorTokenKind {
    Keyword,
    Number,
    Identifier,
}

/// A token to highlight, measured in Unicode characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorToken {
    pub range: Range<usize>,
    pub kind: EditorTokenKind,
}

/// Returns native lexical tokens for highlighting, or `None` on cancellation.
pub fn editor_tokens(source: &str, cancelled: &dyn Fn() -> bool) -> Option<Vec<EditorToken>> {
    use crate::syntax::lexer::{TokenKind, lex_for_editor_cancelled};
    let tokens = lex_for_editor_cancelled(source, cancelled)?;
    let mut result = Vec::new();
    let (mut previous_byte, mut previous_character) = (0, 0);
    for (index, token) in tokens.into_iter().enumerate() {
        if index % 1024 == 0 && cancelled() {
            return None;
        }
        let kind = match &token.kind {
            TokenKind::Word(word) if crate::LANGUAGE_KEYWORDS.contains(&word.as_str()) => {
                EditorTokenKind::Keyword
            }
            TokenKind::Word(_) => EditorTokenKind::Identifier,
            TokenKind::Integer(_) | TokenKind::Real(_) => EditorTokenKind::Number,
            _ => continue,
        };
        let start = previous_character
            + source
                .get(previous_byte..token.range.start)?
                .chars()
                .count();
        let end = start + source.get(token.range.clone())?.chars().count();
        previous_byte = token.range.end;
        previous_character = end;
        result.push(EditorToken {
            range: start..end,
            kind,
        });
    }
    (!cancelled()).then_some(result)
}
