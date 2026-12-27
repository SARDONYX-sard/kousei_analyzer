//! Rules that need the words of a sentence and their part of speech.

mod joshi;
mod pattern;
mod phrases;
mod repeated;
mod style;
mod touten;
mod verbs;

use std::ops::Range;

use kousei_morph::{Token, tokenize};

pub(crate) use self::style::Styles;
use crate::{Config, Hit, Rule, sentence::sentences};

/// A sentence in words.
struct Sentence<'a> {
    /// Its first byte in the text of the prose. The ranges of the tokens start from there.
    start: usize,
    text: &'a str,
    tokens: Vec<Token<'a>>,
}

impl<'a> Sentence<'a> {
    fn all_of(text: &'a str) -> impl Iterator<Item = Self> {
        sentences(text).into_iter().filter_map(move |range| {
            let start = range.start;
            let text = text.get(range)?;
            Some(Self { start, text, tokens: tokenize(text) })
        })
    }

    /// A finding at `range` of the sentence.
    fn hit(&self, rule: Rule, range: &Range<usize>, message: impl Into<String>) -> Hit {
        let range = self.start.saturating_add(range.start)..self.start.saturating_add(range.end);
        Hit { rule, range, message: message.into(), fix: None }
    }
}

const RULES: [Rule; 9] = [
    Rule::MaxTen,
    Rule::NoDroppingTheRa,
    Rule::NoDoubleNegative,
    Rule::NoDoubledGa,
    Rule::NoDoubledConjunction,
    Rule::NoDoubledJoshi,
    Rule::NoSuccessiveWord,
    Rule::NoWeakPhrase,
    Rule::SentenceLength,
];

pub(crate) fn check(text: &str, config: &Config, hits: &mut Vec<Hit>) {
    // Splitting into words is most of the work: not for nothing.
    if !RULES.iter().any(|&rule| config.is_on(rule)) {
        return;
    }
    let sentences: Vec<Sentence<'_>> = Sentence::all_of(text).collect();

    for sentence in &sentences {
        if let Some(max) = config.limit(Rule::MaxTen) {
            hits.extend(touten::too_many(sentence, max));
        }
        if let Some(max) = config.limit(Rule::SentenceLength) {
            hits.extend(too_long(sentence, max));
        }
        if config.is_on(Rule::NoDroppingTheRa) {
            hits.extend(verbs::dropped_ra(sentence));
        }
        if config.is_on(Rule::NoDoubleNegative) {
            hits.extend(phrases::double_negatives(sentence));
        }
        if config.is_on(Rule::NoWeakPhrase) {
            hits.extend(phrases::weak(sentence));
        }
        if config.is_on(Rule::NoDoubledGa) {
            hits.extend(repeated::ga(sentence));
        }
        if config.is_on(Rule::NoSuccessiveWord) {
            hits.extend(repeated::words(sentence));
        }
        if config.is_on(Rule::NoDoubledJoshi) {
            hits.extend(joshi::doubled(sentence));
        }
    }
    if config.is_on(Rule::NoDoubledConjunction) {
        hits.extend(repeated::conjunctions(&sentences));
    }
}

fn too_long(sentence: &Sentence<'_>, max: usize) -> Option<Hit> {
    let len = sentence.text.trim().chars().count();
    let message = || format!("1文が{len}文字です。{max}文字までにします");
    (len > max).then(|| sentence.hit(Rule::SentenceLength, &(0..sentence.text.len()), message()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Setting, Settings};

    /// What `rule` alone finds.
    pub(super) fn found(rule: Rule, text: &str) -> Vec<&str> {
        hits(rule, text).into_iter().map(|hit| &text[hit.range]).collect()
    }

    pub(super) fn hits(rule: Rule, text: &str) -> Vec<Hit> {
        let on = |&other: &Rule| (other.id().to_owned(), Setting::IsOn(other == rule));
        let settings = Settings { rules: Rule::ALL.iter().map(on).collect(), ..Settings::default() };
        let mut hits = Vec::new();
        check(text, &Config::new([&settings]).unwrap(), &mut hits);
        hits
    }

    #[test]
    fn long_sentences_are_found() {
        let text = format!("短い。{}。", "あ".repeat(100));
        assert_eq!(found(Rule::SentenceLength, &text), [&text["短い。".len()..]]);
    }
}
