//! Wrong words that are found by how they are written alone.

mod table;

use std::sync::LazyLock;

use aho_corasick::{AhoCorasick, Input, MatchKind};

use self::table::WORDS;
use crate::{Config, Hit, Rule};

struct Word {
    rule: Rule,
    from: &'static str,
    to: &'static str,
    /// Why. Often empty.
    note: &'static str,
    /// It is no such word after one of these characters. e.g. `故に` of `事故に`
    not_after: &'static [(char, char)],
    /// The same for the character after it. e.g. `エディタ` of `エディター`
    not_before: &'static [(char, char)],
}

/// Finds all words of the table in one go. `None` if it cannot be built, which only a broken table can cause.
static FINDER: LazyLock<Option<AhoCorasick>> = LazyLock::new(|| {
    let words = WORDS.iter().map(|word| word.from);
    AhoCorasick::builder().match_kind(MatchKind::LeftmostLongest).build(words).ok()
});

pub(crate) fn check(text: &str, config: &Config, hits: &mut Vec<Hit>) {
    let Some(finder) = FINDER.as_ref() else { return };

    let mut at = 0;
    while let Some(found) = finder.find(Input::new(text).range(at..)) {
        at = found.end();
        let Some(word) = WORDS.get(found.pattern().as_usize()) else { continue };
        let (before, after) = (&text[..found.start()], &text[found.end()..]);
        if !word.fits(before, after) {
            // Another word may start inside of this one.
            at = found.start().saturating_add(word.from.chars().next().map_or(1, char::len_utf8));
            continue;
        }
        if config.is_on(word.rule) {
            hits.push(Hit {
                rule: word.rule,
                range: found.range(),
                message: word.message(),
                fix: Some(word.to.to_owned()),
            });
        }
    }
}

impl Word {
    fn fits(&self, before: &str, after: &str) -> bool {
        let (previous, next) = (before.chars().next_back(), after.chars().next());
        let is_in = |c: Option<char>, class: &[(char, char)]| {
            c.is_some_and(|c| class.iter().any(|&(first, last)| (first..=last).contains(&c)))
        };
        let is_part_of_name = |edge: Option<char>, neighbour: Option<char>| {
            edge.is_some_and(|c| c.is_ascii_alphanumeric()) && neighbour.is_some_and(is_name_char)
        };

        !is_in(previous, self.not_after)
            && !is_in(next, self.not_before)
            && !is_part_of_name(self.from.chars().next(), previous)
            && !is_part_of_name(self.from.chars().next_back(), next)
            && !self.is_right_already(before, after)
    }

    /// Is this wrong word only a part of the right one? e.g. `Google Map` of `Google Maps`
    fn is_right_already(&self, before: &str, after: &str) -> bool {
        self.to.match_indices(self.from).any(|(at, _)| {
            let (head, tail) = (&self.to[..at], &self.to[at.saturating_add(self.from.len())..]);
            before.ends_with(head) && after.starts_with(tail)
        })
    }

    fn message(&self) -> String {
        let what = match self.rule {
            Rule::DuplicateMeaning => "意味が重複しています",
            Rule::RedundantExpression => "冗長な表現です",
            Rule::OpenKanji => "ひらがなで書くと読みやすくなります",
            Rule::LongVowel => "外来語の語尾には長音を付けます",
            Rule::ProperNoun => "固有名詞の表記が違います",
            Rule::TechTerm => "技術用語の表記が違います",
            _ => "誤字や誤用です",
        };
        let is_note_new = !self.note.is_empty() && !matches!(self.rule, Rule::OpenKanji | Rule::LongVowel);
        let note = if is_note_new { format!("（{}）", self.note) } else { String::new() };
        format!("{what}: 「{}」→「{}」{note}", self.from, self.to)
    }
}

/// Can `c` be a part of a file name, a URL or an identifier? `Github` of `my-Github_page` is no word to correct.
const fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '/' | '\\' | '@' | '#')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixes(text: &str) -> Vec<(String, String)> {
        let mut hits = Vec::new();
        check(text, &Config::default(), &mut hits);
        hits.into_iter().map(|hit| (text[hit.range].to_owned(), hit.fix.unwrap())).collect()
    }

    fn pair(from: &str, to: &str) -> (String, String) {
        (from.to_owned(), to.to_owned())
    }

    #[test]
    fn wrong_words_are_found() {
        assert_eq!(fixes("アボガドを貰う"), [pair("アボガド", "アボカド"), pair("貰う", "もらう")]);
        assert_eq!(fixes("Javascriptで書く"), [pair("Javascript", "JavaScript")]);
    }

    #[test]
    fn right_words_are_not() {
        assert_eq!(fixes("エディターとエディタ"), [pair("エディタ", "エディター")]);
        assert!(fixes("事故に遭う").is_empty());
        assert!(fixes("横並びに置く").is_empty());
        assert!(fixes("github.comやmy_Javascriptを見る").is_empty());
    }

    #[test]
    fn a_word_in_the_table_never_corrects_to_something_wrong() {
        for word in &WORDS {
            let wrong: Vec<_> = fixes(word.to).into_iter().filter(|(from, _)| from == word.from).collect();
            assert!(wrong.is_empty(), "`{}` -> `{}` is corrected again", word.from, word.to);
        }
    }
}
