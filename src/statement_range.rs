use std::ops::Range;

fn position(source: &str, line: usize, column: usize) -> Option<usize> {
    if line == 0 || column == 0 {
        return None;
    }
    let (mut current_line, mut current_column) = (1, 1);
    let characters = source.char_indices();
    for (byte, character) in characters {
        if (current_line, current_column) == (line, column) {
            return Some(byte);
        }
        if character == '\n' {
            current_line += 1;
            current_column = 1;
        } else {
            current_column += 1;
        }
    }
    ((current_line, current_column) == (line, column)).then_some(source.len())
}

fn select(source: &str, ranges: Vec<Range<usize>>, target: usize) -> Option<Range<usize>> {
    if let Some(range) = ranges.iter().find(|range| range.contains(&target)) {
        return Some(range.clone());
    }
    if let Some(range) = ranges.iter().find(|range| range.end == target) {
        return Some(range.clone());
    }
    if let Some(range) = ranges
        .iter()
        .find(|range| range.start > target && !source[target..range.start].contains('\n'))
    {
        return Some(range.clone());
    }
    ranges
        .iter()
        .rev()
        .find(|range| range.end < target && !source[range.end..target].contains('\n'))
        .cloned()
}

/// Returns the byte range of the statement at a one-based source position.
/// Uses the native lexer, including its recovery tokens for invalid source.
/// Unbalanced grouping makes the range ambiguous and returns `None`.
pub fn statement_range(source: &str, line: usize, column: usize) -> Option<Range<usize>> {
    use crate::lexer::{TokenKind, lex_for_editor};
    let target = position(source, line, column)?;
    let tokens = lex_for_editor(source);
    let mut ranges = Vec::new();
    let mut start = None;
    let mut end = 0;
    let (mut parentheses, mut brackets) = (0usize, 0usize);
    for token in tokens {
        if matches!(token.kind, TokenKind::End) {
            break;
        }
        if start.is_some()
            && parentheses == 0
            && brackets == 0
            && source.get(end..token.range.start)?.contains('\n')
        {
            ranges.push(start.take()?..end);
        }
        start.get_or_insert(token.range.start);
        end = token.range.end;
        if let TokenKind::Symbol(symbol) = &token.kind {
            match symbol.as_str() {
                "(" => parentheses += 1,
                ")" => parentheses = parentheses.saturating_sub(1),
                "[" => brackets += 1,
                "]" => brackets = brackets.saturating_sub(1),
                ";" if parentheses == 0 && brackets == 0 => {
                    ranges.push(start.take()?..end);
                }
                _ => {}
            }
        }
    }
    if parentheses != 0 || brackets != 0 {
        return None;
    }
    if let Some(start) = start {
        ranges.push(start..end);
    }
    select(source, ranges, target)
}
