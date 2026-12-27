//! The string values of JSON. Not a parser: strings and comments are all it has to tell apart, so that a file with
//! an error in it, as it is while typing, is still read to its end.

use std::ops::Range;

use crate::prose::{Builder, Kind, Prose};

pub(crate) fn prose(source: &str) -> Vec<Prose<'_>> {
    let mut out = Vec::new();
    let mut builder = Builder::new(source);
    for string in (Strings { source, at: 0 }) {
        if !is_key(source, string.end) {
            decode(source, string, &mut builder);
            builder.finish(Kind::Body, &mut out);
        }
    }
    out
}

/// The insides of the strings, without the quotes.
struct Strings<'a> {
    source: &'a str,
    at: usize,
}

impl Iterator for Strings<'_> {
    type Item = Range<usize>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let rest = self.source.get(self.at..)?;
            let found = rest.find(['"', '/'])?;
            let start = self.at.saturating_add(found);
            let rest = self.source.get(start..)?;

            let comment_end = if rest.starts_with("//") {
                Some(rest.find('\n').unwrap_or(rest.len()))
            } else if rest.starts_with("/*") {
                Some(rest.find("*/").map_or(rest.len(), |end| end.saturating_add(2)))
            } else {
                rest.starts_with('/').then_some(1)
            };
            if let Some(end) = comment_end {
                self.at = start.saturating_add(end);
                continue;
            }

            let inside = start.saturating_add(1);
            let end = inside.saturating_add(string_len(self.source.get(inside..)?));
            self.at = end.saturating_add(1);
            return Some(inside..end);
        }
    }
}

/// Up to the closing quote. A string without one ends with its line.
fn string_len(rest: &str) -> usize {
    let mut is_escaped = false;
    rest.bytes()
        .position(|byte| {
            if is_escaped {
                is_escaped = false;
                return false;
            }
            is_escaped = byte == b'\\';
            matches!(byte, b'"' | b'\n')
        })
        .unwrap_or(rest.len())
}

/// Is a `:` after the closing quote at `end`?
fn is_key(source: &str, end: usize) -> bool {
    source.get(end.saturating_add(1)..).is_some_and(|rest| rest.trim_start().starts_with(':'))
}

fn decode(source: &str, string: Range<usize>, builder: &mut Builder<'_>) {
    let mut at = string.start;
    while let Some(rest) = source.get(at..string.end).filter(|rest| !rest.is_empty()) {
        let plain = rest.find(['\\', '`']).unwrap_or(rest.len());
        let special = at.saturating_add(plain);
        builder.verbatim(at..special);

        let Some(rest) = source.get(special..string.end).filter(|rest| !rest.is_empty()) else { break };
        if let Some(code) = rest.strip_prefix('`') {
            // Markdown in a string, as translations have it. e.g. `"`foo`を開く"`
            let len = code.find('`').map_or(1, |len| len.saturating_add(2));
            at = special.saturating_add(len);
            match len {
                1 => builder.verbatim(special..at),
                _ => builder.placeholder(special..at),
            }
        } else {
            let (c, len) = escape(rest);
            at = special.saturating_add(len).min(string.end);
            builder.replaced(c.encode_utf8(&mut [0; 4]), special..at);
        }
    }
}

/// The character that an escape stands for, and the length of the escape. `rest` starts with `\`.
fn escape(rest: &str) -> (char, usize) {
    match rest.chars().nth(1) {
        Some('n') => ('\n', 2),
        Some('r') => ('\r', 2),
        Some('t') => ('\t', 2),
        Some('u') => {
            let code = rest.get(2..6).and_then(|hex| u32::from_str_radix(hex, 16).ok());
            // Half of a surrogate pair is no character.
            (code.and_then(char::from_u32).unwrap_or(char::REPLACEMENT_CHARACTER), code.map_or(2, |_| 6))
        }
        Some(c) => (c, c.len_utf8().saturating_add(1)),
        None => ('\\', 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(source: &str) -> Vec<String> {
        prose(source).into_iter().map(|prose| prose.text.into_owned()).collect()
    }

    #[test]
    fn only_values_are_prose() {
        let source = r#"{ // "こめんと"
            "きー": "あたい", /* "い" */ "b": ["う", 1, "OK"],
        }"#;
        assert_eq!(texts(source), ["あたい", "う"]);
    }

    #[test]
    fn escapes_are_read_and_located() {
        let source = r#"["あ\n\u3044\"う"]"#;
        let prose = &prose(source)[0];
        assert_eq!(prose.text, "あ\nい\"う");
        assert_eq!(&source[prose.source_range(&(4..7))], r"\u3044");
        assert!(!prose.is_verbatim(&(4..7)) && prose.is_verbatim(&(8..11)));
    }

    #[test]
    fn code_in_a_string_is_a_placeholder() {
        assert_eq!(texts(r#"["`予め`を開く", "`あ"]"#), ["Xを開く", "`あ"]);
    }

    #[test]
    fn an_open_string_ends_with_its_line() {
        assert_eq!(texts("{ \"a\": \"あ\n \"b\": \"い\" }"), ["あ", "い"]);
        assert_eq!(texts("\"あ\\"), ["あ\\"]);
    }
}
