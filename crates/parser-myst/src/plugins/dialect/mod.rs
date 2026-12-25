//! Presets for the dialects doc comments are written in, chosen by a
//! fragment's `dialect_preset`. Each adds its dialect's markup to MyST;
//! section tags (`\param`, `@returns`) are not markup, and stay text.

mod doxygen;
mod html;
pub(crate) mod image;
mod jsdoc;
#[cfg(test)]
mod tests;

use markdown_it::parser::extset::InlineRootExt;
use markdown_it::parser::inline::InlineState;
use markdown_it::{MarkdownIt, Node};

/// A dialect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Preset {
    /// Doxygen's commands: `\c word`, `\code`, `-#` lists.
    Doxygen,
    /// The inline tags of JSDoc and TSDoc comments: `{@code text}`.
    Jsdoc,
}

impl Preset {
    /// The preset a fragment names, if there is one of that name.
    pub(crate) fn named(name: &str) -> Option<Self> {
        match name {
            "doxygen" => Some(Self::Doxygen),
            "jsdoc" => Some(Self::Jsdoc),
            _ => None,
        }
    }
}

/// Adds the rules for HTML, as `preset` reads it.
pub(crate) fn add_html(md: &mut MarkdownIt, preset: Option<Preset>) {
    match preset {
        Some(Preset::Doxygen) => html::add(md),
        Some(Preset::Jsdoc) | None => markdown_it::plugins::html::add(md),
    }
}

/// Adds the rules of `preset`.
pub(crate) fn add(md: &mut MarkdownIt, preset: Preset) {
    match preset {
        Preset::Doxygen => {
            doxygen::add(md);
            image::add(md);
        }
        Preset::Jsdoc => jsdoc::add(md),
    }
}

/// The command `text` starts with (`\name` or `@name`): its name, and
/// where what follows it starts.
fn command(text: &str) -> Option<(&str, usize)> {
    let rest = text.strip_prefix(['\\', '@'])?;
    let len = rest.len()
        - rest
            .trim_start_matches(|c: char| c.is_ascii_alphabetic())
            .len();
    let ends = !rest[len..].starts_with(|c: char| c.is_alphanumeric() || c == '_');
    (len > 0 && ends).then(|| (&rest[..len], len + 1))
}

/// Whether a command may start after the character `before`: not in a
/// word, a path or an email address.
fn may_start(before: Option<char>) -> bool {
    !before.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | ':' | '.' | '/' | '\\' | '@'))
}

/// The word `text` starts with, without its trailing punctuation.
/// `name()` keeps its parentheses; the closing one of a parenthesis
/// around a word is not part of it.
fn word(text: &str) -> &str {
    let word = text.split(char::is_whitespace).next().unwrap_or_default();
    let base = word.trim_end_matches(['.', ',', ';', ':', '!', '?']);
    if base.ends_with("()") {
        base
    } else {
        base.trim_end_matches(')')
    }
}

/// An inline tag (`{@name body}`) at the current position.
struct InlineTag<'a> {
    name: &'a str,
    body: &'a str,
    /// Of the whole tag.
    len: usize,
}

/// Where each `{` of an inline text is closed, in order. Found once: a
/// search from each would take a text of unclosed ones quadratic time.
#[derive(Debug)]
struct Braces(Vec<(usize, usize)>);

impl InlineRootExt for Braces {}

impl Braces {
    fn of(text: &str) -> Self {
        let mut open = Vec::new();
        let mut pairs = Vec::new();
        for (at, brace) in text.match_indices(['{', '}']) {
            if brace == "{" {
                open.push(at);
            } else if let Some(from) = open.pop() {
                pairs.push((from, at));
            }
        }
        pairs.sort_unstable();
        Self(pairs)
    }

    fn close(&self, open: usize) -> Option<usize> {
        let i = self.0.binary_search_by_key(&open, |&(from, _)| from).ok()?;
        Some(self.0[i].1)
    }
}

/// The inline tag at the current position, its braces balanced.
fn inline_tag<'a>(state: &'a mut InlineState) -> Option<InlineTag<'a>> {
    if !state.src[state.pos..state.pos_max].starts_with("{@") {
        return None;
    }
    if state.inline_ext.get::<Braces>().is_none() {
        state.inline_ext.insert(Braces::of(&state.src));
    }
    let close = state.inline_ext.get::<Braces>()?.close(state.pos)?;
    if close >= state.pos_max {
        return None;
    }
    let tag = &state.src[state.pos + 1..close];
    let (name, body) = command(tag)?;
    let body = &tag[body..];
    let trimmed = body.trim();
    (body.starts_with(char::is_whitespace) && !trimmed.is_empty()).then_some(InlineTag {
        name,
        body: trimmed,
        len: close + 1 - state.pos,
    })
}

/// Inline code holding `text`.
fn code(text: &str) -> Node {
    let mut node = Node::new(markdown_it::plugins::cmark::inline::backticks::CodeInline {
        marker: '`',
        marker_len: 1,
    });
    node.children.push(plain(text));
    node
}

/// `text`, none of it markup.
fn plain(text: &str) -> Node {
    Node::new(markdown_it::parser::inline::Text {
        content: text.to_owned(),
    })
}
