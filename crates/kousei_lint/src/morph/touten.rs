// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: Copyright (c) 2026 mjun0812
// SPDX-FileCopyrightText: Copyright (c) 2015-2016 azu
// SPDX-FileCopyrightText: Copyright (c) 2026 SARDONYX
//
// From `src/rules/morph/max_ten.rs` of jafix 0.2.0 (https://github.com/mjun0812/jafix), which follows
// textlint-rule-max-ten.

use kousei_morph::Token;

use super::Sentence;
use crate::{Hit, Rule};

/// The first `、` that is more than `max`.
pub(super) fn too_many(sentence: &Sentence<'_>, max: usize) -> Option<Hit> {
    let tokens = &sentence.tokens;
    let counted = tokens.iter().enumerate().filter(|&(at, token)| token.surface == "、" && !is_in_list(tokens, at));
    let (_, over) = counted.into_iter().nth(max)?;
    Some(sentence.hit(Rule::MaxTen, &over.range, format!("1文の読点が{max}個を超えています。文を分けられませんか")))
}

/// Is the `、` at `at` between two nouns, as in `東京、大阪`? Such a list is no reason to split the sentence.
fn is_in_list(tokens: &[Token<'_>], at: usize) -> bool {
    let is_noun = |token: Option<&Token<'_>>| token.is_some_and(|token| token.pos == "名詞");
    let (before, after) = (tokens.get(..at), tokens.get(at.saturating_add(1)..));
    let before = before.into_iter().flatten().rev().find(|token| !is_bracket(token));
    let after = after.into_iter().flatten().find(|token| !is_bracket(token));
    is_noun(before) && is_noun(after)
}

fn is_bracket(token: &Token<'_>) -> bool {
    matches!(token.pos_detail_1, "括弧開" | "括弧閉") || matches!(token.surface, "(" | ")")
}

#[cfg(test)]
mod tests {
    use crate::{Rule, morph::tests::found};

    #[test]
    fn a_fifth_comma_is_found() {
        assert_eq!(found(Rule::MaxTen, "朝は、起きて、食べて、走って、寝て、起きる。"), ["、"]);
        assert!(found(Rule::MaxTen, "朝は、起きて、食べて、走って、寝る。").is_empty());
    }

    #[test]
    fn commas_of_a_list_do_not_count() {
        assert!(found(Rule::MaxTen, "東京、大阪、京都、「奈良」、神戸、福岡に行く。").is_empty());
    }
}
