// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: Copyright (c) 2026 mjun0812
// SPDX-FileCopyrightText: Copyright (c) 2015-2016 azu
// SPDX-FileCopyrightText: Copyright (c) 2026 SARDONYX
//
// From `src/rules/morph/pattern.rs` of jafix 0.2.0 (https://github.com/mjun0812/jafix), cut down to what the phrases
// here need.

//! Finds words by their fields. e.g. `ない` + `も` (a particle) + `ない`

use std::ops::Range;

use kousei_morph::Token;

/// What a word has to be: one of the values, all as IPADIC writes them.
#[derive(Clone, Copy)]
pub(super) enum Is {
    Surface(&'static str),
    Basic(&'static [&'static str]),
    Reading(&'static str),
    Pos(&'static str),
    /// `で` of `だ`: `ない` + `わけ` + `で` + `は`
    De,
}

impl Is {
    fn matches(self, token: &Token<'_>) -> bool {
        match self {
            Self::Surface(surface) => token.surface == surface,
            Self::Basic(forms) => forms.contains(&token.basic_form),
            Self::Reading(reading) => token.reading == reading,
            Self::Pos(pos) => token.pos == pos,
            Self::De => token.surface == "で",
        }
    }
}

/// One word per slice, and all of the slice has to be true for it.
pub(super) type Pattern = &'static [&'static [Is]];

/// The bytes of every place where `pattern` is.
pub(super) fn find(tokens: &[Token<'_>], pattern: Pattern) -> impl Iterator<Item = Range<usize>> {
    tokens.windows(pattern.len().max(1)).filter_map(move |words| {
        let is_match = words.iter().zip(pattern).all(|(word, all)| all.iter().all(|is| is.matches(word)));
        let (first, last) = (words.first()?, words.last()?);
        is_match.then_some(first.range.start..last.range.end)
    })
}
