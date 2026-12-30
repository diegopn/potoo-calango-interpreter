use std::ops::Range;

/// A literal or comment in the source, measured in Unicode characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceRegion {
    pub range: Range<usize>,
    pub kind: SourceRegionKind,
    /// Whether the region has an explicit closing delimiter.
    pub closed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceRegionKind {
    Literal,
    Comment,
}

/// Returns source regions for presentation, including unfinished literals.
/// Cancellation returns `None`.
pub fn editor_regions(source: &str, cancelled: &dyn Fn() -> bool) -> Option<Vec<SourceRegion>> {
    let mut regions = Vec::new();
    let (mut previous_byte, mut previous_character) = (0, 0);
    let complete = crate::lexer::visit_regions(source, cancelled, |range, literal, closed| {
        let start = previous_character + source[previous_byte..range.start].chars().count();
        let end = start + source[range.clone()].chars().count();
        previous_byte = range.end;
        previous_character = end;
        regions.push(SourceRegion {
            range: start..end,
            closed,
            kind: if literal {
                SourceRegionKind::Literal
            } else {
                SourceRegionKind::Comment
            },
        });
    });
    complete.then_some(regions)
}

/// The line where the native lexer found an unfinished block comment.
pub fn editor_unclosed_comment_line(source: &str) -> Option<usize> {
    if !source.contains("/*") {
        return None;
    }
    crate::lexer::lex(source)
        .err()?
        .into_iter()
        .find(|diagnostic| diagnostic.message == "comentário de bloco sem fechamento")
        .map(|diagnostic| diagnostic.line)
}
