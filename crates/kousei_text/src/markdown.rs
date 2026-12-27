use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::prose::{Builder, Kind, Prose};

pub(crate) fn prose(source: &str) -> Vec<Prose<'_>> {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_GFM
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;

    let mut out = Vec::new();
    let mut builder = Builder::new(source);
    let mut place = Place::default();

    for (event, range) in Parser::new_ext(source, options).into_offset_iter() {
        match event {
            Event::Start(tag) => {
                if is_block(&tag) {
                    builder.finish(place.kind(), &mut out);
                }
                place.enter(&tag);
            }
            Event::End(tag) => {
                if is_block_end(tag) {
                    builder.finish(place.kind(), &mut out);
                }
                place.leave(tag);
            }
            _ if place.is_code => {}
            Event::Text(text) => match source.get(range.clone()) {
                Some(written) if written == &*text => builder.verbatim(range),
                // e.g. `&amp;`
                _ => builder.replaced(&text, range),
            },
            Event::Code(_) | Event::FootnoteReference(_) => builder.placeholder(range),
            // Japanese has no spaces: a sentence goes on in the next line as if there were no line break.
            Event::SoftBreak if builder.ends_with_ascii() => builder.replaced(" ", range),
            Event::HardBreak => builder.replaced("\n", range),
            _ => {}
        }
    }
    builder.finish(place.kind(), &mut out);
    out
}

/// Where in the document the parser is.
#[derive(Default)]
struct Place {
    is_heading: bool,
    /// A code block, or the metadata at the head of the file
    is_code: bool,
    /// How many list items it is in.
    items: usize,
}

impl Place {
    const fn kind(&self) -> Kind {
        match (self.is_heading, self.items) {
            (true, _) => Kind::Heading,
            (false, 0) => Kind::Body,
            (false, _) => Kind::ListItem,
        }
    }

    const fn enter(&mut self, tag: &Tag<'_>) {
        match tag {
            Tag::Heading { .. } => self.is_heading = true,
            Tag::CodeBlock(_) | Tag::MetadataBlock(_) => self.is_code = true,
            Tag::Item => self.items = self.items.saturating_add(1),
            _ => {}
        }
    }

    const fn leave(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Heading(_) => self.is_heading = false,
            TagEnd::CodeBlock | TagEnd::MetadataBlock(_) => self.is_code = false,
            TagEnd::Item => self.items = self.items.saturating_sub(1),
            _ => {}
        }
    }
}

const fn is_block(tag: &Tag<'_>) -> bool {
    !matches!(tag, Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. } | Tag::Image { .. })
}

const fn is_block_end(tag: TagEnd) -> bool {
    !matches!(tag, TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link | TagEnd::Image)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(source: &str) -> Vec<(Kind, String)> {
        prose(source).into_iter().map(|prose| (prose.kind, prose.text.into_owned())).collect()
    }

    #[test]
    fn blocks_are_told_apart() {
        let source = "# だい\n\nほん\n\n- こう\n  - こ\n\n```\nこーど\n```\n\n| ひょう | b |\n|--|--|\n| う | c |\n";
        let expected = [
            (Kind::Heading, "だい"),
            (Kind::Body, "ほん"),
            (Kind::ListItem, "こう"),
            (Kind::ListItem, "こ"),
            (Kind::Body, "ひょう"),
            (Kind::Body, "う"),
        ];
        assert_eq!(texts(source), expected.map(|(kind, text)| (kind, text.to_owned())));
    }

    #[test]
    fn markup_is_left_out_and_code_is_a_placeholder() {
        let source = "**値**は`予め`と[りんく](あ)です";
        let prose = &prose(source)[0];
        assert_eq!(prose.text, "値はXとりんくです");
        assert_eq!(&source[prose.source_range(&(6..7))], "`予め`");
        assert_eq!(&source[prose.source_range(&(10..19))], "りんく");
    }

    #[test]
    fn a_sentence_goes_on_in_the_next_line() {
        assert_eq!(texts("これは\n文です foo\nbar")[0].1, "これは文です foo bar");
        assert_eq!(texts("> いち\n> に")[0].1, "いちに");
    }
}
