//! The regular expressions of the dictionaries, spelled out as plain strings.
//!
//! The dictionaries use only a few forms, and all of them stand for a handful of strings. So nothing has to run a
//! regular expression on the text of the user:
//!
//! | Pattern                | Strings                                         |
//! | ---------------------- | ----------------------------------------------- |
//! | `貰(う|い)`            | `貰う` (`$1` = `う`), `貰い` (`$1` = `い`)      |
//! | `関わ?らず`            | `関わらず`, `関らず`                            |
//! | `エディタ(?!([ーァ-ヴ]))` | `エディタ`, not before a character of the class |
//! | `Service([^s]|$)`      | `Service`, not before `s`                       |
//! | `(?<!事)故に`          | `故に`, not after `事`                          |

use anyhow::{Context as _, bail, ensure};

/// Characters, as inclusive ranges. e.g. `[ーァ-ヴ]` -> `[('ー', 'ー'), ('ァ', 'ヴ')]`
pub(crate) type Class = Vec<(char, char)>;

/// One string that a pattern stands for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Literal {
    pub(crate) text: String,
    /// What the group `$1` matched, if there is one.
    pub(crate) group: Option<String>,
    pub(crate) not_after: Class,
    pub(crate) not_before: Class,
}

/// `pattern`: `/regular expression/`, or else a plain string.
pub(crate) fn expand(pattern: &str) -> anyhow::Result<Vec<Literal>> {
    let Some(body) = pattern.strip_prefix('/').and_then(|rest| rest.strip_suffix('/')) else {
        return Ok(vec![Literal { text: pattern.to_owned(), ..Literal::default() }]);
    };
    expand_regex(body).with_context(|| format!("the pattern `{pattern}`"))
}

fn expand_regex(body: &str) -> anyhow::Result<Vec<Literal>> {
    let mut found = vec![Literal::default()];
    let mut rest = body;

    if let Some((class, after)) = rest.strip_prefix("(?<!").and_then(|rest| rest.split_once(')')) {
        let not_after: Class = class.chars().map(|c| (c, c)).collect();
        found = vec![Literal { not_after, ..Literal::default() }];
        rest = after;
    }

    while let Some(c) = rest.chars().next() {
        if let Some(class) = rest.strip_prefix("(?!([").and_then(|rest| rest.strip_suffix("]))")) {
            let class = parse_class(class)?;
            for literal in &mut found {
                literal.not_before.clone_from(&class);
            }
            break;
        }
        if let Some(class) = rest.strip_prefix("([^").and_then(|rest| rest.strip_suffix("]|$)")) {
            let class = parse_class(class)?;
            for literal in &mut found {
                literal.not_before.clone_from(&class);
            }
            break;
        }

        if let Some(group) = rest.strip_prefix('(') {
            let (choices, after) = group.split_once(')').context("no `)`")?;
            let (is_optional, after) = after.strip_prefix('?').map_or((false, after), |after| (true, after));
            let mut choices = choices_of(choices)?;
            if is_optional {
                choices.push(String::new());
            }
            found = product(&found, &choices);
            rest = after;
            continue;
        }

        ensure!(!r"[]\^$.*+?|)".contains(c), "`{c}` is not supported");
        let after = &rest[c.len_utf8()..];
        if let Some(after) = after.strip_prefix('?') {
            let without = found.clone();
            for literal in &mut found {
                literal.text.push(c);
            }
            found.extend(without);
            rest = after;
        } else {
            for literal in &mut found {
                literal.text.push(c);
            }
            rest = after;
        }
    }
    Ok(found)
}

/// `う|い` -> `う`, `い`. `[横縦]` -> `横`, `縦`.
fn choices_of(group: &str) -> anyhow::Result<Vec<String>> {
    if let Some(class) = group.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
        return Ok(class.chars().map(String::from).collect());
    }
    ensure!(!group.contains(['[', ']', '(', '?', '\\']), "the group `{group}` is not supported");
    Ok(group.split('|').map(str::to_owned).collect())
}

fn product(found: &[Literal], choices: &[String]) -> Vec<Literal> {
    found
        .iter()
        .flat_map(|literal| {
            choices.iter().map(|choice| Literal {
                text: format!("{}{choice}", literal.text),
                group: Some(choice.clone()),
                ..literal.clone()
            })
        })
        .collect()
}

/// The inside of `[...]`. e.g. `ーァ-ヴ`, `\.com`
fn parse_class(class: &str) -> anyhow::Result<Class> {
    let class: Vec<char> = class.chars().filter(|&c| c != '\\').collect();
    let mut ranges = Class::new();
    let mut rest = class.as_slice();
    loop {
        rest = match rest {
            [] => break,
            ['^', ..] => bail!("`[^...]` is not supported here"),
            [first, '-', last, after @ ..] => {
                ranges.push((*first, *last));
                after
            }
            [one, after @ ..] => {
                ranges.push((*one, *one));
                after
            }
        };
    }
    Ok(ranges)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(pattern: &str) -> Vec<String> {
        expand(pattern).unwrap().into_iter().map(|literal| literal.text).collect()
    }

    #[test]
    fn a_plain_string_is_itself() {
        assert_eq!(texts("Vue.JS"), ["Vue.JS"]);
    }

    #[test]
    fn groups_and_optional_characters_are_spelled_out() {
        assert_eq!(texts("/貰(う|い)/"), ["貰う", "貰い"]);
        assert_eq!(texts("/関わ?らず/"), ["関わらず", "関らず"]);
        assert_eq!(texts("/([横縦])?並びに/"), ["横並びに", "縦並びに", "並びに"]);
        assert_eq!(expand("/貰(う|い)/").unwrap()[1].group.as_deref(), Some("い"));
    }

    #[test]
    fn what_is_around_becomes_a_condition() {
        let katakana = vec![('ー', 'ー'), ('ァ', 'ヴ')];
        assert_eq!(expand("/エディタ(?!([ーァ-ヴ]))/").unwrap()[0].not_before, katakana);
        assert_eq!(expand("/Service([^s]|$)/").unwrap()[0].not_before, [('s', 's')]);
        assert_eq!(expand("/(?<!事)故に/").unwrap()[0].not_after, [('事', '事')]);
    }

    #[test]
    fn an_unknown_form_is_an_error() {
        assert!(expand("/a+/").is_err() && expand("/a(b/").is_err());
    }
}
