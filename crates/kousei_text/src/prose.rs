use std::{borrow::Cow, ops::Range};

use crate::PLACEHOLDER;

/// What a piece of prose is in its file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Body,
    Heading,
    ListItem,
}

/// Text that is read in one go, e.g. a paragraph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prose<'a> {
    /// Without markup. A line break in it ends a sentence.
    pub text: Cow<'a, str>,
    pub kind: Kind,
    /// Never empty, in the order of the text.
    pieces: Vec<Piece>,
}

/// A part of the text, and where it comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Piece {
    /// The byte of [`Prose::text`] it starts at.
    start: usize,
    source: Range<usize>,
    /// The text is that of the source. If not (e.g. `\u3042`), the piece can only be located as a whole.
    is_verbatim: bool,
}

impl Prose<'_> {
    fn piece_at(&self, byte: usize) -> Option<&Piece> {
        let after = self.pieces.partition_point(|piece| piece.start <= byte);
        self.pieces.get(after.checked_sub(1)?)
    }

    /// Where `range` of the text is in the source.
    #[must_use]
    pub fn source_range(&self, range: &Range<usize>) -> Range<usize> {
        let start = self.piece_at(range.start).map_or(0, |piece| {
            if piece.is_verbatim {
                piece.source.start.saturating_add(range.start.saturating_sub(piece.start))
            } else {
                piece.source.start
            }
        });

        let last = range.end.saturating_sub(1).max(range.start);
        let end = self.piece_at(last).map_or(start, |piece| {
            if piece.is_verbatim {
                piece.source.start.saturating_add(range.end.saturating_sub(piece.start))
            } else {
                piece.source.end
            }
        });
        start..end.max(start)
    }

    /// Is `range` of the text written the same in the source, without anything in between? Only then can it be
    /// replaced there.
    #[must_use]
    pub fn is_verbatim(&self, range: &Range<usize>) -> bool {
        let last = range.end.saturating_sub(1).max(range.start);
        match (self.piece_at(range.start), self.piece_at(last)) {
            (Some(first), Some(last)) => first.is_verbatim && first == last,
            _ => false,
        }
    }
}

/// Puts a [`Prose`] together from parts of `source`.
pub(crate) struct Builder<'a> {
    source: &'a str,
    text: String,
    pieces: Vec<Piece>,
}

impl<'a> Builder<'a> {
    pub(crate) const fn new(source: &'a str) -> Self {
        Self { source, text: String::new(), pieces: Vec::new() }
    }

    /// `range` of the source as it is, but for the URLs in it.
    pub(crate) fn verbatim(&mut self, range: Range<usize>) {
        let mut start = range.start;
        while let Some(url) = self.source.get(start..range.end).and_then(find_url) {
            let (url_start, url_end) = (start.saturating_add(url.start), start.saturating_add(url.end));
            self.verbatim_piece(start..url_start);
            self.placeholder(url_start..url_end);
            start = url_end;
        }
        self.verbatim_piece(start..range.end);
    }

    fn verbatim_piece(&mut self, range: Range<usize>) {
        let Some(text) = self.source.get(range.clone()).filter(|text| !text.is_empty()) else { return };
        match self.pieces.last_mut() {
            Some(last) if last.is_verbatim && last.source.end == range.start => last.source.end = range.end,
            _ => self.pieces.push(Piece { start: self.text.len(), source: range, is_verbatim: true }),
        }
        self.text.push_str(text);
    }

    /// `text`, for `range` of the source that is written in another way. e.g. `\n` of a JSON string
    pub(crate) fn replaced(&mut self, text: &str, range: Range<usize>) {
        if !text.is_empty() {
            self.pieces.push(Piece { start: self.text.len(), source: range, is_verbatim: false });
            self.text.push_str(text);
        }
    }

    /// `range` of the source is code or a URL.
    pub(crate) fn placeholder(&mut self, range: Range<usize>) {
        self.replaced(PLACEHOLDER, range);
    }

    pub(crate) fn ends_with_ascii(&self) -> bool {
        self.text.ends_with(|c: char| c.is_ascii())
    }

    /// The prose so far, if there is any Japanese in it. Starts a new one.
    pub(crate) fn finish(&mut self, kind: Kind, out: &mut Vec<Prose<'a>>) {
        let text = std::mem::take(&mut self.text);
        let pieces = std::mem::take(&mut self.pieces);
        if !text.contains(is_kana) {
            return;
        }

        let text = match pieces.as_slice() {
            [Piece { source, is_verbatim: true, .. }] => {
                self.source.get(source.clone()).map_or(Cow::Owned(text), Cow::Borrowed)
            }
            _ => Cow::Owned(text),
        };
        out.push(Prose { text, kind, pieces });
    }
}

/// Text without any kana is no Japanese: English or Chinese, or a label like `保存` that has nothing to proofread.
const fn is_kana(c: char) -> bool {
    matches!(c, 'ぁ'..='ゖ' | 'ァ'..='ヺ' | '\u{FF66}'..='\u{FF9F}')
}

/// e.g. `見て https://a.b/c。` -> `https://a.b/c`
fn find_url(text: &str) -> Option<Range<usize>> {
    let start = ["https://", "http://"].iter().filter_map(|scheme| text.find(scheme)).min()?;
    let rest = text.get(start..)?;
    let is_end = |c: char| !c.is_ascii() || c.is_ascii_whitespace() || matches!(c, '"' | '<' | '>' | '`' | ')');
    let len = rest.find(is_end).unwrap_or(rest.len());
    Some(start..start.saturating_add(len))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build<'a>(source: &'a str, fill: impl FnOnce(&mut Builder<'a>)) -> Prose<'a> {
        let (mut builder, mut out) = (Builder::new(source), Vec::new());
        fill(&mut builder);
        builder.finish(Kind::Body, &mut out);
        out.remove(0)
    }

    #[test]
    fn text_of_one_piece_is_borrowed() {
        let prose = build("あいう", |builder| {
            builder.verbatim(0..3);
            builder.verbatim(3..9);
        });
        assert!(matches!(prose.text, Cow::Borrowed("あいう")));
        assert!(prose.is_verbatim(&(0..9)));
    }

    #[test]
    fn places_go_back_to_the_source() {
        // `**` is between the two pieces.
        let prose = build("あ**い", |builder| {
            builder.verbatim(0..3);
            builder.verbatim(5..8);
        });
        assert_eq!(prose.text, "あい");
        assert_eq!(prose.source_range(&(3..6)), 5..8);
        assert_eq!(prose.source_range(&(0..6)), 0..8);
        assert!(prose.is_verbatim(&(3..6)) && !prose.is_verbatim(&(0..6)));
    }

    #[test]
    fn a_url_is_a_placeholder() {
        let source = "見て https://a.b/GitHab。";
        let prose = build(source, |builder| builder.verbatim(0..source.len()));
        assert_eq!(prose.text, "見て X。");
        assert_eq!(&source[prose.source_range(&(7..8))], "https://a.b/GitHab");
        assert_eq!(&source[prose.source_range(&(8..11))], "。");
    }
}
