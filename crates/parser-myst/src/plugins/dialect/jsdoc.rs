//! The inline tags of JSDoc and TSDoc comments that are markup:
//! `{@code text}`, `{@literal text}`, and `{@label NAME}`, which shows
//! nothing. The first two are Javadoc's, common in JSDoc comments too.
//! The text around them is Markdown already.

use markdown_it::parser::inline::{InlineRule, InlineState};
use markdown_it::{MarkdownIt, Node};

use super::{code, inline_tag, plain};

pub(super) fn add(md: &mut MarkdownIt) {
    md.inline.add_rule::<TagScanner>().before_all();
}

struct TagScanner;

impl InlineRule for TagScanner {
    const MARKER: char = '{';

    fn run(state: &mut InlineState) -> Option<(Node, usize)> {
        let tag = inline_tag(state)?;
        let node = match tag.name {
            "code" => code(tag.body),
            "literal" => plain(tag.body),
            "label" => Node::default(),
            _ => return None,
        };
        Some((node, tag.len))
    }
}
