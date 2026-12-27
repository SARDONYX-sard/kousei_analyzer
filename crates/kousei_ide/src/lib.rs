//! What an editor needs of a proofread document, without the protocol to talk to one.

mod line_index;

use std::ops::Range;

use kousei_lint::{Config, Finding, lint};
use kousei_text::Format;

use self::line_index::LineIndex;
pub use self::line_index::Position;

/// A text with its findings.
#[derive(Debug)]
pub struct Document {
    text: String,
    lines: LineIndex,
    /// In the order of the text.
    findings: Vec<Finding>,
}

impl Document {
    #[must_use]
    pub fn new(text: String, format: Format, config: &Config) -> Self {
        let findings = lint(&text, format, config);
        Self { lines: LineIndex::new(&text), findings, text }
    }

    /// A document without findings, of a text that is not proofread.
    #[must_use]
    pub fn unchecked(text: String) -> Self {
        Self { lines: LineIndex::new(&text), findings: Vec::new(), text }
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    /// The text that `finding` is about.
    #[must_use]
    pub fn text_of(&self, finding: &Finding) -> &str {
        self.text.get(finding.range.clone()).unwrap_or_default()
    }

    #[must_use]
    pub fn position(&self, byte: usize) -> Position {
        self.lines.position(&self.text, byte)
    }

    #[must_use]
    pub fn byte(&self, position: Position) -> usize {
        self.lines.byte(&self.text, position)
    }

    /// The findings that `range` touches: with an empty range, those at the cursor.
    pub fn findings_at(&self, range: Range<usize>) -> impl Iterator<Item = &Finding> {
        self.findings.iter().filter(move |finding| finding.range.start <= range.end && range.start <= finding.range.end)
    }

    /// All corrections that can be made together. Of two that overlap, the first.
    #[must_use]
    pub fn corrections(&self) -> Vec<(Range<usize>, &str)> {
        let mut end = 0;
        let fixes = self.findings.iter().filter_map(|finding| Some((finding.range.clone(), finding.fix.as_deref()?)));
        fixes
            .filter(|(range, _)| {
                let is_free = end <= range.start;
                if is_free {
                    end = range.end;
                }
                is_free
            })
            .collect()
    }

    /// The text with all of [`Self::corrections`].
    #[must_use]
    pub fn corrected(&self) -> String {
        let mut out = String::with_capacity(self.text.len());
        let mut at = 0;
        for (range, fix) in self.corrections() {
            out.push_str(self.text.get(at..range.start).unwrap_or_default());
            out.push_str(fix);
            at = range.end;
        }
        out.push_str(self.text.get(at..).unwrap_or_default());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(text: &str) -> Document {
        Document::new(text.to_owned(), Format::Plain, &Config::default())
    }

    #[test]
    fn everything_with_a_fix_is_corrected() {
        let document = document("アボガドを予め貰う。\nよいと思います。");
        assert_eq!(document.findings().len(), 4);
        assert_eq!(document.corrected(), "アボカドをあらかじめもらう。\nよいと思います。");
    }

    #[test]
    fn corrections_do_not_overlap() {
        for text in ["ｱﾎﾞｶﾞﾄﾞとアボガドとＪａｖａscript", "後で後悔する、後でする"] {
            let document = document(text);
            let ranges: Vec<_> = document.corrections().into_iter().map(|(range, _)| range).collect();
            assert!(ranges.windows(2).all(|pair| pair[0].end <= pair[1].start), "{ranges:?}");
        }
    }

    #[test]
    fn findings_are_found_at_the_cursor() {
        let document = document("これは予め書く。");
        let at = |byte: usize| document.findings_at(byte..byte).count();
        assert_eq!([at(0), at(9), at(12), at(15), at(18)], [0, 1, 1, 1, 0]);
    }
}
