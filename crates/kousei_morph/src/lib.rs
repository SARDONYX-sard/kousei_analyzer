// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: Copyright (c) 2026 mjun0812
// SPDX-FileCopyrightText: Copyright (c) 2026 SARDONYX
//
// From `src/morph.rs` of jafix 0.2.0 (https://github.com/mjun0812/jafix), without its panics.

//! Splits Japanese into words with lindera and IPADIC, which is in the binary.

use std::{cell::RefCell, ops::Range, sync::LazyLock};

use lindera::{
    dictionary::{DictionaryKind, load_embedded_dictionary},
    mode::Mode,
    segmenter::Segmenter,
    worker::SegmentWorker,
};

/// A word. The fields are as IPADIC writes them, `*` for none.
///
/// e.g. `食べ` of `食べる`: `動詞`, `自立`, `一段`, `未然形`, `食べる`, `タベ`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token<'a> {
    /// Bytes of the text.
    pub range: Range<usize>,
    pub surface: &'a str,
    /// Part of speech. e.g. `動詞`
    pub pos: &'static str,
    /// e.g. `自立`
    pub pos_detail_1: &'static str,
    pub pos_detail_2: &'static str,
    pub pos_detail_3: &'static str,
    /// e.g. `一段`, `特殊・ダ`
    pub conjugated_type: &'static str,
    /// e.g. `未然形`, `基本形`
    pub conjugated_form: &'static str,
    /// e.g. `食べる`
    pub basic_form: &'static str,
    /// e.g. `タベ`
    pub reading: &'static str,
}

/// `None` if the dictionary of the binary is broken.
static SEGMENTER: LazyLock<Option<Segmenter>> = LazyLock::new(|| {
    let dictionary = load_embedded_dictionary(DictionaryKind::IPADIC).ok()?;
    // Spaces stay: they tell that two words are not next to each other.
    Some(Segmenter::new(Mode::Normal, dictionary, None).keep_whitespace(true))
});

thread_local! {
    /// The buffers of lindera, used again for every sentence.
    static WORKER: RefCell<Option<SegmentWorker>> =
        RefCell::new(SEGMENTER.as_ref().map(Segmenter::new_worker));
}

/// Splits `text` into words. Empty if it cannot be analyzed.
#[must_use]
pub fn tokenize(text: &str) -> Vec<Token<'_>> {
    let Some(segmenter) = SEGMENTER.as_ref() else { return Vec::new() };
    let dictionary = &segmenter.dictionary;

    WORKER.with_borrow_mut(|worker| {
        let Some(Ok(words)) = worker.as_mut().map(|worker| worker.segment(text)) else { return Vec::new() };
        words
            .into_iter()
            .filter_map(|word| {
                let id = usize::try_from(word.word_id.id()).ok()?;
                let mut details = if word.word_id.is_unknown() {
                    dictionary.unknown_word_details_iter(id)
                } else {
                    dictionary.word_details_iter(id)
                };
                let mut detail = || details.next().unwrap_or("*");

                let range = word.byte_start..word.byte_end;
                Some(Token {
                    surface: text.get(range.clone())?,
                    range,
                    pos: detail(),
                    pos_detail_1: detail(),
                    pos_detail_2: detail(),
                    pos_detail_3: detail(),
                    conjugated_type: detail(),
                    conjugated_form: detail(),
                    basic_form: detail(),
                    reading: detail(),
                })
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_have_their_fields() {
        let tokens = tokenize("魚を食べる。");
        let surfaces: Vec<_> = tokens.iter().map(|token| token.surface).collect();
        assert_eq!(surfaces, ["魚", "を", "食べる", "。"]);

        let verb = &tokens[2];
        assert_eq!((verb.pos, verb.conjugated_type, verb.reading), ("動詞", "一段", "タベル"));
        assert_eq!(verb.range, 6..15);
    }
}
