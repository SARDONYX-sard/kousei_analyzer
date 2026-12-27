/// A place in a text as the Language Server Protocol counts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    /// From 0.
    pub line: u32,
    /// From 0, in UTF-16 code units. e.g. 1 after `日`, 2 after `𠮷`
    pub column: u32,
}

/// Where the lines of a text start.
#[derive(Debug)]
pub(crate) struct LineIndex {
    /// Never empty: the first line starts at 0.
    starts: Vec<usize>,
}

impl LineIndex {
    pub(crate) fn new(text: &str) -> Self {
        let next_lines = text.match_indices('\n').map(|(at, _)| at.saturating_add(1));
        Self { starts: std::iter::once(0).chain(next_lines).collect() }
    }

    /// `byte` past the end is the end.
    pub(crate) fn position(&self, text: &str, byte: usize) -> Position {
        let line = self.starts.partition_point(|&start| start <= byte).saturating_sub(1);
        let start = self.starts.get(line).copied().unwrap_or_default();
        let before = text.get(start..byte.min(text.len())).unwrap_or_default();
        Position { line: to_u32(line), column: to_u32(before.encode_utf16().count()) }
    }

    /// A column past the end of the line is that end.
    pub(crate) fn byte(&self, text: &str, position: Position) -> usize {
        let line = usize::try_from(position.line).unwrap_or(usize::MAX);
        let Some(&start) = self.starts.get(line) else { return text.len() };
        let rest = text.get(start..).unwrap_or_default();
        let line = rest.split('\n').next().unwrap_or_default();

        let mut column = 0_u32;
        for (at, c) in line.char_indices() {
            if column >= position.column {
                return start.saturating_add(at);
            }
            column = column.saturating_add(to_u32(c.len_utf16()));
        }
        start.saturating_add(line.len())
    }
}

/// The protocol has no larger numbers.
fn to_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_count_utf16() {
        let text = "ab\n日𠮷x\n";
        let lines = LineIndex::new(text);
        for (byte, line, column) in [(0, 0, 0), (2, 0, 2), (3, 1, 0), (6, 1, 1), (10, 1, 3), (12, 2, 0)] {
            assert_eq!(lines.position(text, byte), Position { line, column });
            assert_eq!(lines.byte(text, Position { line, column }), byte);
        }
        assert_eq!(lines.byte(text, Position { line: 0, column: 9 }), 2);
        assert_eq!(lines.byte(text, Position { line: 9, column: 0 }), text.len());
    }
}
