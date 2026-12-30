use std::collections::HashMap;
use std::ops::Range;

use crate::ast::{Expression, Statement, StatementKind};

/// Original source text used to explain a statement in an editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorExpression {
    pub text: Option<String>,
    pub target: Option<String>,
    /// UTF-8 byte range of the first integer literal in `text`, excluding its sign.
    pub integer_range: Option<Range<usize>>,
}

/// Returns expression and target text for the statement starting at a one-based position.
/// An invalid program or an unrecognized position produces no result.
pub fn editor_expression(source: &str, line: usize, column: usize) -> Option<EditorExpression> {
    let (program, ranges) = crate::syntax::parser::parse_with_expression_ranges(source)?;
    let locate = |statements: &[Statement]| find(statements, line, column, source, &ranges);
    let mut parts = locate(&program.main).or_else(|| {
        program
            .routines
            .iter()
            .find_map(|routine| locate(&routine.body))
    })?;
    parts.integer_range = parts.text.as_deref().and_then(|text| {
        use crate::syntax::lexer::{TokenKind, lex_for_editor};
        lex_for_editor(text)
            .into_iter()
            .find(|token| matches!(token.kind, TokenKind::Integer(_)))
            .map(|token| token.range)
    });
    Some(parts)
}

type Ranges = HashMap<(usize, usize), Range<usize>>;

fn text(expression: &Expression, source: &str, ranges: &Ranges) -> Option<String> {
    let range = ranges.get(&(expression.line, expression.column))?;
    source.get(range.clone()).map(str::to_owned)
}

fn list(expressions: &[Expression], source: &str, ranges: &Ranges) -> Option<String> {
    let values = expressions
        .iter()
        .map(|value| text(value, source, ranges))
        .collect::<Option<Vec<_>>>()?;
    (!values.is_empty()).then(|| values.join(", "))
}

fn find(
    statements: &[Statement],
    line: usize,
    column: usize,
    source: &str,
    ranges: &Ranges,
) -> Option<EditorExpression> {
    for statement in statements {
        if (statement.line, statement.column) == (line, column) {
            let (expression, target) = match &statement.kind {
                StatementKind::Assign { target, value } => {
                    (text(value, source, ranges), text(target, source, ranges))
                }
                StatementKind::Write { values, .. } => (list(values, source, ranges), None),
                StatementKind::Read { targets, .. } => (None, list(targets, source, ranges)),
                StatementKind::If { branches, .. } => (
                    branches
                        .first()
                        .and_then(|(condition, _)| text(condition, source, ranges)),
                    None,
                ),
                StatementKind::While { condition, .. }
                | StatementKind::DoWhile { condition, .. } => {
                    (text(condition, source, ranges), None)
                }
                StatementKind::Choose { value, .. } => (text(value, source, ranges), None),
                StatementKind::Return(Some(value)) => (text(value, source, ranges), None),
                _ => return None,
            };
            return Some(EditorExpression {
                text: expression,
                target,
                integer_range: None,
            });
        }
        let nested = match &statement.kind {
            StatementKind::If {
                branches,
                otherwise,
            } => branches
                .iter()
                .find_map(|(_, body)| find(body, line, column, source, ranges))
                .or_else(|| find(otherwise, line, column, source, ranges)),
            StatementKind::While { body, .. }
            | StatementKind::DoWhile { body, .. }
            | StatementKind::For { body, .. } => find(body, line, column, source, ranges),
            StatementKind::Choose {
                cases, otherwise, ..
            } => cases
                .iter()
                .find_map(|(_, body)| find(body, line, column, source, ranges))
                .or_else(|| find(otherwise, line, column, source, ranges)),
            _ => None,
        };
        if nested.is_some() {
            return nested;
        }
    }
    None
}
