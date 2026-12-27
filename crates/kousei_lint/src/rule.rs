/// What is known about a [`Rule`] without running it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Info {
    /// The name in settings and diagnostics. The same as that of textlint where it has the rule.
    pub id: &'static str,
    /// What it finds, for the user.
    pub about: &'static str,
    pub example: &'static str,
    /// Is it on without any settings?
    pub is_default: bool,
    /// The number of a rule that has a limit, e.g. how many `、` a sentence may have.
    pub limit: Option<usize>,
}

/// The limit, for a rule that has none too.
const fn first(limits: &[usize]) -> Option<usize> {
    match limits {
        [limit, ..] => Some(*limit),
        [] => None,
    }
}

macro_rules! rules {
    ($($name:ident { $id:literal, $about:literal, $example:literal, $is_default:literal $(, $limit:literal)? })*) => {
        /// A proofreading rule.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Rule { $($name,)* }

        impl Rule {
            pub const ALL: &'static [Self] = &[$(Self::$name,)*];

            #[must_use]
            pub const fn info(self) -> Info {
                match self {
                    $(Self::$name => Info {
                        id: $id,
                        about: $about,
                        example: $example,
                        is_default: $is_default,
                        limit: first(&[$($limit)?]),
                    },)*
                }
            }
        }
    };
}

// The words of `words/table.rs`, then characters, then sentences.
rules! {
    Typo { "typo", "誤字や慣用句の誤用", "アボガド → アボカド", true }
    DuplicateMeaning { "duplicate-meaning", "意味が重なる言葉（重言）", "製造メーカー → メーカー", true }
    RedundantExpression { "redundant-expression", "冗長な表現や二重敬語", "おっしゃられる → おっしゃる", true }
    OpenKanji { "open-kanji", "ひらがなで書くと読みやすい漢字", "予め → あらかじめ", true }
    LongVowel { "long-vowel", "語尾の長音がない外来語", "エディタ → エディター", true }
    ProperNoun { "proper-noun", "社名やブランド名の表記", "キャノン → キヤノン", true }
    TechTerm { "tech-term", "技術用語の表記", "Javascript → JavaScript", true }

    NoHankakuKana { "no-hankaku-kana", "半角カタカナ", "ｶﾞｲﾄﾞ → ガイド", true }
    NoZenkakuAlnum { "no-zenkaku-alnum", "全角の英数字", "ＪＩＳ → JIS", true }
    NoNfd { "no-nfd", "文字と分かれた濁点・半濁点", "か + ゛ → が", true }
    NoKangxiRadicals { "no-kangxi-radicals", "漢字に見える康熙部首", "⽇本 → 日本", true }
    NoControlCharacter { "no-invalid-control-character", "制御文字", "U+0008", true }
    NoZeroWidthSpace { "no-zero-width-spaces", "見えない空白", "U+200B", true }
    NoSpaceBetweenJaAndAscii {
        "no-space-between-ja-and-ascii", "日本語と英数字の間の空白", "Rust で書く → Rustで書く", false
    }

    MaxTen { "max-ten", "1文の読点が多すぎる", "上限の既定は4", true, 4 }
    SentenceLength { "sentence-length", "1文が長すぎる", "上限の既定は100文字", false, 100 }
    NoDroppingTheRa { "no-dropping-the-ra", "ら抜き言葉", "見れる → 見られる", true }
    NoDoubleNegative { "no-double-negative-ja", "二重否定", "なくはない", true }
    NoDoubledGa { "no-doubled-conjunctive-particle-ga", "1文に2回以上の逆接の「が」", "〜したが、〜だが", true }
    NoDoubledConjunction { "no-doubled-conjunction", "続けて使われた同じ接続詞", "しかし〜。しかし〜。", true }
    NoDoubledJoshi { "no-doubled-joshi", "近くで繰り返された同じ助詞", "材料不足で代替素材で作る", false }
    NoSuccessiveWord { "ja-no-successive-word", "2回続いた同じ語", "これはは", true }
    NoWeakPhrase { "ja-no-weak-phrase", "弱い表現", "〜かもしれない、〜と思う", true }
    NoMixDearuDesumasu { "no-mix-dearu-desumasu", "「ですます」調と「である」調の混在", "本である。本です。", true }
}

impl Rule {
    /// e.g. `max-ten`
    #[must_use]
    pub const fn id(self) -> &'static str {
        self.info().id
    }

    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|rule| rule.id() == id)
    }
}
