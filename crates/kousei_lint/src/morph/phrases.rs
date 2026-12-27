// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: Copyright (c) 2026 mjun0812
// SPDX-FileCopyrightText: Copyright (c) 2015-2016 azu
// SPDX-FileCopyrightText: Copyright (c) 2026 SARDONYX
//
// From `DOUBLE_NEGATIVES` and `WEAK_PHRASES` in `src/rules/morph/dict.rs` of jafix 0.2.0
// (https://github.com/mjun0812/jafix), which has them from textlint-rule-no-double-negative-ja and
// textlint-rule-ja-no-weak-phrase. Changed: only the fields that matter are compared.

use super::{
    Sentence,
    pattern::{
        Is::{Basic, De, Pos, Reading, Surface},
        Pattern, find,
    },
};
use crate::{Hit, Rule};

const NAI: &[super::pattern::Is] = &[Basic(&["ない", "無い"])];
const HA: &[super::pattern::Is] = &[Surface("は"), Pos("助詞")];
const MO: &[super::pattern::Is] = &[Surface("も"), Pos("助詞")];
const TO: &[super::pattern::Is] = &[Surface("と"), Pos("助詞")];
const KOTO: &[super::pattern::Is] = &[Reading("コト")];
const MONO: &[super::pattern::Is] = &[Reading("モノ")];
const WAKE: &[super::pattern::Is] = &[Reading("ワケ")];
const II: &[super::pattern::Is] = &[Reading("イイ")];
const KIRE: &[super::pattern::Is] = &[Reading("キレ")];
const KAGIRA: &[super::pattern::Is] = &[Reading("カギラ")];

const DOUBLE_NEGATIVES: [Pattern; 14] = [
    &[NAI, MO, NAI],
    &[NAI, HA, NAI],
    &[NAI, &[De], HA, NAI],
    &[NAI, &[De], MO, NAI],
    &[NAI, MONO, &[De], MO, NAI],
    &[NAI, MONO, &[De], HA, NAI],
    &[NAI, KOTO, HA, NAI],
    &[NAI, KOTO, MO, NAI],
    &[NAI, WAKE, &[De], MO, NAI],
    &[NAI, WAKE, &[De], HA, NAI],
    &[NAI, TO, II, KIRE, NAI],
    &[NAI, TO, HA, II, KIRE, NAI],
    &[NAI, TO, HA, KAGIRA, NAI],
    &[NAI, TO, MO, KAGIRA, NAI],
];

/// `かも。`, `かもしれない`, `と思う`, `と思います`
const WEAK: [Pattern; 4] = [
    &[&[Surface("かも"), Pos("助詞")], &[Surface("。")]],
    &[&[Surface("かも"), Pos("助詞")], &[Basic(&["しれる", "知れる"])]],
    &[&[Surface("思う"), Pos("動詞")]],
    &[&[Surface("思い"), Pos("動詞")], &[Surface("ます")]],
];

pub(super) fn double_negatives(sentence: &Sentence<'_>) -> impl Iterator<Item = Hit> {
    found(sentence, Rule::NoDoubleNegative, &DOUBLE_NEGATIVES, "二重否定です。肯定で書けませんか")
}

pub(super) fn weak(sentence: &Sentence<'_>) -> impl Iterator<Item = Hit> {
    found(sentence, Rule::NoWeakPhrase, &WEAK, "弱い表現です。言い切れませんか")
}

fn found(
    sentence: &Sentence<'_>,
    rule: Rule,
    patterns: &'static [Pattern],
    message: &'static str,
) -> impl Iterator<Item = Hit> {
    let places = patterns.iter().flat_map(|pattern| find(&sentence.tokens, pattern));
    places.map(move |range| {
        let phrase = sentence.text.get(range.clone()).unwrap_or_default();
        sentence.hit(rule, &range, format!("「{phrase}」は{message}"))
    })
}

#[cfg(test)]
mod tests {
    use crate::{Rule, morph::tests::found};

    #[test]
    fn double_negatives_are_found() {
        let found = |text| found(Rule::NoDoubleNegative, text);
        assert_eq!(found("できなくはない。"), ["なくはない"]);
        assert_eq!(found("わからないわけではない。"), ["ないわけではない"]);
        assert_eq!(found("できないことはない。"), ["ないことはない"]);
        assert!(found("できない。問題はない。").is_empty());
    }

    #[test]
    fn weak_phrases_are_found() {
        let found = |text| found(Rule::NoWeakPhrase, text);
        assert_eq!(found("雨かもしれない。"), ["かもしれ"]);
        assert_eq!(found("よいと思います。"), ["思います"]);
        assert!(found("よいです。").is_empty());
    }
}
