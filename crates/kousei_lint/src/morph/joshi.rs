// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: Copyright (c) 2026 mjun0812
// SPDX-FileCopyrightText: Copyright (c) 2015-2016 azu
// SPDX-FileCopyrightText: Copyright (c) 2026 SARDONYX
//
// From `src/rules/morph/no_doubled_joshi.rs` of jafix 0.2.0 (https://github.com/mjun0812/jafix), which follows
// textlint-rule-no-doubled-joshi.

use kousei_morph::Token;

use super::Sentence;
use crate::{Hit, Rule};

/// A particle, or several in a row as one. e.g. `に` + `は` -> `には`
struct Joshi<'t, 'a> {
    first: &'t Token<'a>,
    end: usize,
    /// How many particles, commas and brackets come before it.
    place: usize,
    is_single: bool,
}

/// The second `で` of `材料不足で代替素材で作る`, with nothing between them that parts the two.
pub(super) fn doubled(sentence: &Sentence<'_>) -> Vec<Hit> {
    let all = joshi(&sentence.tokens);
    let surface = |joshi: &Joshi<'_, '_>| sentence.text.get(joshi.first.range.start..joshi.end).unwrap_or_default();

    let mut hits = Vec::new();
    for (at, second) in all.iter().enumerate() {
        let is_same = |first: &&Joshi<'_, '_>| {
            surface(first) == surface(second) && first.first.pos_detail_1 == second.first.pos_detail_1
        };
        let Some(first) = all.get(..at).and_then(|before| before.iter().rev().find(is_same)) else { continue };
        let is_next = second.place.saturating_sub(first.place) <= 1;
        if is_next && !may_be_doubled(second) {
            let range = second.first.range.start..second.end;
            let message = format!("助詞「{}」が近くで繰り返されています", surface(second));
            hits.push(sentence.hit(Rule::NoDoubledJoshi, &range, message));
        }
    }
    hits
}

fn joshi<'t, 'a>(tokens: &'t [Token<'a>]) -> Vec<Joshi<'t, 'a>> {
    let mut all: Vec<Joshi<'t, 'a>> = Vec::new();
    let mut place = 0_usize;
    for token in tokens {
        let is_separator = token.surface == "、" || matches!(token.pos_detail_1, "括弧開" | "括弧閉");
        if is_separator {
            place = place.saturating_add(1);
        }
        if token.pos != "助詞" {
            continue;
        }
        match all.last_mut() {
            Some(last) if last.end == token.range.start => {
                last.end = token.range.end;
                last.is_single = false;
            }
            _ => {
                all.push(Joshi { first: token, end: token.range.end, place, is_single: true });
                place = place.saturating_add(1);
            }
        }
    }
    all
}

/// `私の本の表紙`, `本を読み絵を見る`, `走って食べて`, `犬や猫や`, `行くか行かないか`
fn may_be_doubled(joshi: &Joshi<'_, '_>) -> bool {
    joshi.is_single
        && matches!(
            (joshi.first.pos_detail_1, joshi.first.surface),
            ("連体化" | "並立助詞", _) | ("格助詞", "を") | ("接続助詞", "て") | (_, "か")
        )
}

#[cfg(test)]
mod tests {
    use crate::{Rule, morph::tests::found};

    #[test]
    fn near_particles_are_found() {
        let found = |text| found(Rule::NoDoubledJoshi, text);
        assert_eq!(found("材料不足で代替素材で作った。"), ["で"]);
        assert!(found("材料不足で、代替素材で作った。").is_empty());
        assert!(found("私の本の表紙を見て書いて寝る。").is_empty());
    }
}
