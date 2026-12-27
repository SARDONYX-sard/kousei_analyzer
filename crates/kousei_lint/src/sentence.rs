use std::ops::Range;

/// The sentences of `text`, with the character that ends them.
///
/// A line break ends one too, and a `。` in brackets does not:
/// `「はい。」と言う。次。` -> `「はい。」と言う。`, `次。`
pub(crate) fn sentences(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut depth = 0_usize;

    for (at, c) in text.char_indices() {
        let end = at.saturating_add(c.len_utf8());
        match c {
            '「' | '『' | '（' | '(' | '【' => depth = depth.saturating_add(1),
            '」' | '』' | '）' | ')' | '】' => depth = depth.saturating_sub(1),
            '。' | '！' | '？' | '!' | '?' if depth == 0 => push(text, start..end, &mut start, &mut out),
            '\n' => {
                // A bracket that is never closed is no reason to take the rest for one sentence.
                depth = 0;
                push(text, start..at, &mut start, &mut out);
            }
            _ => {}
        }
    }
    push(text, start..text.len(), &mut start, &mut out);
    out
}

fn push(text: &str, range: Range<usize>, start: &mut usize, out: &mut Vec<Range<usize>>) {
    *start = range.end;
    if text.get(range.clone()).is_some_and(|sentence| !sentence.trim().is_empty()) {
        out.push(range);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentences_end_outside_of_brackets() {
        let text = "「はい。」と言う。次！\nあ（い\nう";
        let texts: Vec<_> = sentences(text).into_iter().map(|range| text[range].trim()).collect();
        assert_eq!(texts, ["「はい。」と言う。", "次！", "あ（い", "う"]);
    }
}
