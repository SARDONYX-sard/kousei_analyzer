// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: Copyright (c) 2026 mjun0812
// SPDX-FileCopyrightText: Copyright (c) 2015-2016 azu
// SPDX-FileCopyrightText: Copyright (c) 2026 SARDONYX
//
// From `no_doubled_conjunction.rs`, `no_doubled_conjunctive_particle_ga.rs` (Copyright (c) 2016 takahashim) and
// `ja_no_successive_word.rs` in `src/rules/morph` of jafix 0.2.0 (https://github.com/mjun0812/jafix), which follow the
// textlint rules of the same names.

use kousei_morph::Token;

use super::Sentence;
use crate::{Hit, Rule};

/// `しかし` at the head of a sentence, when the last conjunction before it was `しかし` too.
pub(super) fn conjunctions(sentences: &[Sentence<'_>]) -> Vec<Hit> {
    let mut hits = Vec::new();
    let mut previous = None;
    for sentence in sentences {
        // The dictionary takes many `が` inside a sentence for a conjunction, e.g. after code.
        let head = sentence.tokens.iter().find(|token| token.pos != "記号");
        let Some(conjunction) = head.filter(|token| token.pos == "接続詞") else { continue };
        if previous == Some(conjunction.surface) {
            let message = format!("接続詞「{}」が続けて使われています", conjunction.surface);
            hits.push(sentence.hit(Rule::NoDoubledConjunction, &conjunction.range, message));
        }
        previous = Some(conjunction.surface);
    }
    hits
}

/// The first `が` of `〜したが、〜だが`.
pub(super) fn ga(sentence: &Sentence<'_>) -> Option<Hit> {
    let mut all = sentence.tokens.iter().filter(|token| token.pos_detail_1 == "接続助詞" && token.surface == "が");
    let first = all.next()?;
    all.next()?;
    Some(sentence.hit(Rule::NoDoubledGa, &first.range, "1文に逆接の「が」が2回以上あります。文を分けられませんか"))
}

/// The second `は` of `これはは`.
pub(super) fn words(sentence: &Sentence<'_>) -> impl Iterator<Item = Hit> {
    sentence.tokens.windows(2).filter_map(|pair| {
        let [previous, token] = pair else { return None };
        let is_doubled = previous.surface == token.surface && !may_be_doubled(token);
        let message = || format!("「{}」が2回続いています", token.surface);
        is_doubled
            .then(|| Hit { fix: Some(String::new()), ..sentence.hit(Rule::NoSuccessiveWord, &token.range, message()) })
    })
}

/// `……`, `11`, `ドンドン`, and code next to code.
fn may_be_doubled(token: &Token<'_>) -> bool {
    let is_symbol = token.pos == "記号" && !matches!(token.pos_detail_1, "句点" | "読点" | "括弧開" | "括弧閉");
    let is_number = token.pos_detail_1 == "数";
    let is_onomatopoeia = token.surface.chars().all(|c| matches!(c, 'ァ'..='ー'));
    let has_no_kana = token.surface.is_ascii() || token.surface.trim().is_empty();
    is_symbol || is_number || is_onomatopoeia || has_no_kana
}

#[cfg(test)]
mod tests {
    use crate::{Rule, morph::tests::found};

    #[test]
    fn repeated_conjunctions_are_found() {
        let found = |text| found(Rule::NoDoubledConjunction, text);
        assert_eq!(found("しかし雨だ。しかし行く。"), ["しかし"]);
        assert!(found("しかし雨だ。だから帰る。しかし行く。").is_empty());
        assert!(found("X がある。Y がある。").is_empty());
    }

    #[test]
    fn two_ga_in_a_sentence_are_found() {
        let found = |text| found(Rule::NoDoubledGa, text);
        assert_eq!(found("行ったが、閉まっていたが、待った。"), ["が"]);
        assert!(found("雨が降ったが、行った。").is_empty());
    }

    #[test]
    fn a_word_twice_is_found() {
        let found = |text| found(Rule::NoSuccessiveWord, text);
        assert_eq!(found("これはは本です。"), ["は"]);
        assert!(found("ドンドン進む……。11個ある。").is_empty());
    }
}
