// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: Copyright (c) 2026 mjun0812
// SPDX-FileCopyrightText: Copyright (c) 2015-2016 azu
// SPDX-FileCopyrightText: Copyright (c) 2026 SARDONYX
//
// From `src/rules/morph/no_dropping_the_ra.rs` of jafix 0.2.0 (https://github.com/mjun0812/jafix), which follows
// textlint-rule-no-dropping-the-ra. Added: the correction.

use kousei_morph::Token;

use super::Sentence;
use crate::{Hit, Rule};

/// `見れる`, `来れる`, and `れる` after a verb like `食べる`, which takes `られる`.
pub(super) fn dropped_ra(sentence: &Sentence<'_>) -> impl Iterator<Item = Hit> {
    let before = std::iter::once(None).chain(sentence.tokens.iter().map(Some));
    before.zip(&sentence.tokens).filter_map(|(previous, token)| {
        // `ら` goes in front of `re`, the bytes from `れ`.
        let re = if token.pos == "動詞" && matches!(token.basic_form, "来れる" | "見れる") {
            let first = token.surface.chars().next()?;
            token.range.start.saturating_add(first.len_utf8())..token.range.end
        } else if is_suffix_reru(token) && previous.is_some_and(is_ichidan_mizen) {
            token.range.clone()
        } else {
            return None;
        };

        let right = format!("ら{}", sentence.text.get(re.clone())?);
        let message = format!("ら抜き言葉です。「{right}」にします");
        Some(Hit { fix: Some(right), ..sentence.hit(Rule::NoDroppingTheRa, &re, message) })
    })
}

fn is_suffix_reru(token: &Token<'_>) -> bool {
    token.pos == "動詞" && token.pos_detail_1 == "接尾" && token.basic_form == "れる"
}

/// e.g. `食べ` of `食べない`
fn is_ichidan_mizen(token: &Token<'_>) -> bool {
    token.pos == "動詞"
        && token.pos_detail_1 == "自立"
        && token.conjugated_type == "一段"
        && token.conjugated_form == "未然形"
}

#[cfg(test)]
mod tests {
    use crate::{Rule, morph::tests::hits};

    #[test]
    fn ra_is_put_back() {
        let corrected = |text: &str| {
            let mut out = text.to_owned();
            for hit in hits(Rule::NoDroppingTheRa, text).into_iter().rev() {
                out.replace_range(hit.range, &hit.fix.unwrap());
            }
            out
        };
        assert_eq!(corrected("映画が見れる。"), "映画が見られる。");
        assert_eq!(corrected("魚を食べれない。"), "魚を食べられない。");
        assert_eq!(corrected("本が読まれる。"), "本が読まれる。");
        assert_eq!(corrected("魚を食べられる。"), "魚を食べられる。");
    }
}
