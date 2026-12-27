use crate::prose::{Builder, Kind, Prose};

/// Paragraphs: the lines between blank ones.
pub(crate) fn prose(source: &str) -> Vec<Prose<'_>> {
    let mut out = Vec::new();
    let mut builder = Builder::new(source);

    let mut start = 0_usize;
    for line in source.split_inclusive('\n') {
        let end = start.saturating_add(line.len());
        if line.trim().is_empty() {
            builder.finish(Kind::Body, &mut out);
        } else {
            builder.verbatim(start..end);
        }
        start = end;
    }
    builder.finish(Kind::Body, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_line_ends_a_paragraph() {
        let texts: Vec<_> = prose("あ\nい\n\n  \nEnglish\n\nう").into_iter().map(|prose| prose.text).collect();
        assert_eq!(texts, ["あ\nい\n", "う"]);
    }
}
