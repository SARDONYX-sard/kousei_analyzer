// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: Copyright (c) 2026 mjun0812
// SPDX-FileCopyrightText: Copyright (c) 2015-2016 azu
// SPDX-FileCopyrightText: Copyright (c) 2026 SARDONYX
//
// From `src/rules/morph/no_mix_dearu_desumasu.rs` of jafix 0.2.0 (https://github.com/mjun0812/jafix), which follows
// textlint-rule-no-mix-dearu-desumasu and analyze-desumasu-dearu.

use std::ops::Range;

use kousei_morph::Token;
use kousei_text::{Kind, Prose};

use super::Sentence;
use crate::{Hit, Rule};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Dearu,
    Desumasu,
}

/// The ends of all sentences of a file: which style is the wrong one is only known after the last of them.
#[derive(Default)]
pub(crate) struct Styles(Vec<End>);

struct End {
    kind: Kind,
    style: Style,
    /// The index of the prose, and the bytes in its text.
    place: (usize, Range<usize>),
}

impl Styles {
    /// `at`: the index of `prose` in the file.
    pub(crate) fn count(&mut self, at: usize, prose: &Prose<'_>) {
        for sentence in Sentence::all_of(&prose.text) {
            if let Some((style, range)) = style_of(&sentence.tokens) {
                let hit = sentence.start.saturating_add(range.start)..sentence.start.saturating_add(range.end);
                self.0.push(End { kind: prose.kind, style, place: (at, hit) });
            }
        }
    }

    /// The sentences in the rarer style. Headings and lists may have another one than the body.
    pub(crate) fn into_hits(self) -> impl Iterator<Item = (usize, Hit)> {
        let count =
            |kind: Kind, style: Style| self.0.iter().filter(|end| (end.kind, end.style) == (kind, style)).count();
        let rarer = [Kind::Body, Kind::Heading, Kind::ListItem].map(|kind| {
            let (dearu, desumasu) = (count(kind, Style::Dearu), count(kind, Style::Desumasu));
            let is_mixed = dearu > 0 && desumasu > 0;
            (kind, is_mixed.then_some(if desumasu < dearu { Style::Desumasu } else { Style::Dearu }))
        });

        self.0.into_iter().filter(move |end| rarer.contains(&(end.kind, Some(end.style)))).map(|end| {
            let (this, other) = match end.style {
                Style::Dearu => ("である", "ですます"),
                Style::Desumasu => ("ですます", "である"),
            };
            let (at, range) = end.place;
            let message = format!("「{other}」調の文章に「{this}」調が混ざっています");
            (at, Hit { rule: Rule::NoMixDearuDesumasu, range, message, fix: None })
        })
    }
}

/// How a sentence ends, and where it does. Only a plain `である` counts: other endings are used in both styles.
fn style_of(tokens: &[Token<'_>]) -> Option<(Style, Range<usize>)> {
    let is_mark = |token: &Token<'_>| token.pos == "記号" || token.surface.trim().is_empty();
    let is_final_particle = |token: &Token<'_>| token.pos_detail_1.contains("終助詞");
    let mut from_end = tokens.iter().rev().skip_while(|token| is_mark(token) || is_final_particle(token));

    let last = from_end.next()?;
    let is_desumasu = matches!(last.conjugated_type, "特殊・デス" | "特殊・マス") && last.conjugated_form == "基本形";
    if is_desumasu {
        return Some((Style::Desumasu, last.range.clone()));
    }

    let de = from_end.next()?;
    let is_dearu = last.conjugated_type == "五段・ラ行アル" && de.conjugated_type == "特殊・ダ";
    is_dearu.then_some((Style::Dearu, de.range.start..last.range.end))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(text: &str) -> Option<Style> {
        style_of(&kousei_morph::tokenize(text)).map(|(style, _)| style)
    }

    #[test]
    fn styles_are_told_by_the_end() {
        assert_eq!(style("これは本である。"), Some(Style::Dearu));
        assert_eq!(style("これは本ですね。"), Some(Style::Desumasu));
        assert_eq!(style("本を読みます"), Some(Style::Desumasu));
        assert_eq!(style("本を読む。"), None);
    }
}
