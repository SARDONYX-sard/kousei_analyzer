//! Characters that should be other ones.

mod kangxi;

use std::ops::Range;

use crate::{Config, Hit, Rule};

pub(crate) fn check(text: &str, config: &Config, hits: &mut Vec<Hit>) {
    let mut run = |rule: Rule, message: &str, is_wrong: fn(char) -> bool, fix: fn(&str) -> String| {
        if config.is_on(rule) {
            hits.extend(runs(text, is_wrong).map(|range| {
                let fix = fix(&text[range.clone()]);
                Hit { rule, range, message: message.to_owned(), fix: Some(fix) }
            }));
        }
    };

    run(Rule::NoHankakuKana, "半角カタカナです。全角で書きます", is_hankaku_kana, zenkaku_kana);
    run(Rule::NoZenkakuAlnum, "全角の英数字です。半角で書きます", is_zenkaku_alnum, hankaku_alnum);
    run(Rule::NoKangxiRadicals, "漢字に見える別の文字（康熙部首）です", kangxi::is_radical, kangxi::to_kanji);
    run(Rule::NoControlCharacter, "制御文字が混ざっています", is_control, |_| String::new());
    run(Rule::NoZeroWidthSpace, "見えない空白が混ざっています", is_zero_width, |_| String::new());

    if config.is_on(Rule::NoNfd) {
        hits.extend(separate_marks(text));
    }
    if config.is_on(Rule::NoSpaceBetweenJaAndAscii) {
        hits.extend(spaces(text));
    }
}

/// Runs of characters that are all `is_wrong`. Each run is one finding, not each character.
fn runs(text: &str, is_wrong: fn(char) -> bool) -> impl Iterator<Item = Range<usize>> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let rest = text.get(at..)?;
        let start = at.saturating_add(rest.find(is_wrong)?);
        let run = text.get(start..)?;
        let end = start.saturating_add(run.find(|c| !is_wrong(c)).unwrap_or(run.len()));
        at = end;
        Some(start..end)
    })
}

const fn is_control(c: char) -> bool {
    c.is_control() && !matches!(c, '\n' | '\r' | '\t')
}

/// Not the zero width joiner: emoji need it.
const fn is_zero_width(c: char) -> bool {
    matches!(c, '\u{200B}' | '\u{200C}' | '\u{2060}' | '\u{FEFF}')
}

const fn is_zenkaku_alnum(c: char) -> bool {
    matches!(c, '０'..='９' | 'Ａ'..='Ｚ' | 'ａ'..='ｚ')
}

/// e.g. `ＪＩＳ` -> `JIS`
fn hankaku_alnum(text: &str) -> String {
    /// From `Ａ` to `A`, and the same for the rest.
    const DISTANCE: u32 = 0xFEE0;
    text.chars().map(|c| shifted(c, DISTANCE).unwrap_or(c)).collect()
}

fn shifted(c: char, down: u32) -> Option<char> {
    char::from_u32(u32::from(c).checked_sub(down)?)
}

const fn is_hankaku_kana(c: char) -> bool {
    matches!(c, '\u{FF66}'..='\u{FF9F}')
}

/// e.g. `ｶﾞｲﾄﾞ` -> `ガイド`
fn zenkaku_kana(text: &str) -> String {
    /// From U+FF66 `ｦ` to U+FF9F `ﾟ`
    const KANA: &str = "ヲァィゥェォャュョッーアイウエオカキクケコサシスセソタチツテトナニヌネノハヒフヘホマミムメモヤユヨラリルレロワン゛゜";

    let mut out = String::new();
    for c in text.chars() {
        let index = u32::from(c).checked_sub(0xFF66).and_then(|index| usize::try_from(index).ok());
        let kana = index.and_then(|index| KANA.chars().nth(index)).unwrap_or(c);
        match out.chars().next_back().and_then(|base| with_mark(base, kana)) {
            Some(joined) => {
                out.pop();
                out.push(joined);
            }
            None => out.push(kana),
        }
    }
    out
}

/// `base` with a voiced (`゛`) or a semi-voiced (`゜`) mark, if there is such a character.
/// e.g. `か` and `゛` -> `が`, `ハ` and `゜` -> `パ`
fn with_mark(base: char, mark: char) -> Option<char> {
    /// The marks stand after what they belong to, or are combined with it.
    const VOICED: [char; 2] = ['゛', '\u{3099}'];
    const SEMI_VOICED: [char; 2] = ['゜', '\u{309A}'];

    let is_ha = matches!(base, 'は' | 'ひ' | 'ふ' | 'へ' | 'ほ' | 'ハ' | 'ヒ' | 'フ' | 'ヘ' | 'ホ');
    let has_voiced = is_ha || "かきくけこさしすせそたちつてとカキクケコサシスセソタチツテト".contains(base);
    let next = |up: u32| char::from_u32(u32::from(base).checked_add(up)?);

    if VOICED.contains(&mark) {
        match base {
            'う' => Some('ゔ'),
            'ウ' => Some('ヴ'),
            _ if has_voiced => next(1),
            _ => None,
        }
    } else if SEMI_VOICED.contains(&mark) && is_ha {
        next(2)
    } else {
        None
    }
}

/// Marks that are characters of their own, as file names of macOS have them.
fn separate_marks(text: &str) -> impl Iterator<Item = Hit> {
    text.char_indices().zip(text.chars().skip(1)).filter_map(|((at, base), mark)| {
        let joined = matches!(mark, '\u{3099}' | '\u{309A}').then(|| with_mark(base, mark)).flatten()?;
        let end = at.saturating_add(base.len_utf8()).saturating_add(mark.len_utf8());
        Some(Hit {
            rule: Rule::NoNfd,
            range: at..end,
            message: format!("濁点・半濁点が文字と分かれています。「{joined}」の1文字で書きます"),
            fix: Some(joined.to_string()),
        })
    })
}

/// Spaces as in `Rust で` and `これは Rust`.
fn spaces(text: &str) -> impl Iterator<Item = Hit> {
    const fn is_ja(c: char) -> bool {
        matches!(c, 'ぁ'..='ゖ' | 'ァ'..='ー' | '々' | '一'..='龥')
    }
    let is_alnum = |c: char| c.is_ascii_alphanumeric();

    runs(text, |c| c == ' ').filter_map(move |range| {
        let before = text.get(..range.start)?.chars().next_back()?;
        let after = text.get(range.end..)?.chars().next()?;
        let is_between = (is_ja(before) && is_alnum(after)) || (is_alnum(before) && is_ja(after));
        is_between.then(|| Hit {
            rule: Rule::NoSpaceBetweenJaAndAscii,
            range,
            message: "日本語と英数字の間に空白は入れません".to_owned(),
            fix: Some(String::new()),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Setting, Settings};

    fn fixes(text: &str) -> Vec<(Rule, String)> {
        let id = Rule::NoSpaceBetweenJaAndAscii.id().to_owned();
        let settings = Settings { rules: [(id, Setting::IsOn(true))].into(), ..Settings::default() };
        let mut hits = Vec::new();
        check(text, &Config::new([&settings]).unwrap(), &mut hits);
        hits.into_iter().map(|hit| (hit.rule, hit.fix.unwrap())).collect()
    }

    #[test]
    fn widths_are_corrected() {
        assert_eq!(
            fixes("ｶﾞｲﾄﾞとﾊﾟﾝ"),
            [(Rule::NoHankakuKana, "ガイド".to_owned()), (Rule::NoHankakuKana, "パン".to_owned())]
        );
        assert_eq!(fixes("ＪＩＳ１"), [(Rule::NoZenkakuAlnum, "JIS1".to_owned())]);
    }

    #[test]
    fn lookalikes_are_corrected() {
        assert_eq!(fixes("⽇本"), [(Rule::NoKangxiRadicals, "日".to_owned())]);
        assert_eq!(fixes("か\u{3099}き"), [(Rule::NoNfd, "が".to_owned())]);
        assert_eq!(
            fixes("あ\u{200B}い\u{8}"),
            [(Rule::NoControlCharacter, String::new()), (Rule::NoZeroWidthSpace, String::new())]
        );
    }

    #[test]
    fn spaces_next_to_ascii_are_removed() {
        assert_eq!(fixes("これは Rust で a b、 c").len(), 3);
    }
}
