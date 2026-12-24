//! Doxygen's markup: the commands that style a word (`\c`, `\b`, `\e`),
//! math (`\f$`), line breaks (`\n`), code blocks (`\code`, `\verbatim`),
//! lists (`-#`, `\li`), headings (`\section`) and labels (`\anchor`). A
//! command starts with `\` or `@`.

use markdown_it::common::sourcemap::SourcePos;
use markdown_it::parser::block::{BlockRule, BlockState};
use markdown_it::parser::extset::InlineRootExt;
use markdown_it::parser::inline::{InlineRoot, InlineRule, InlineState};
use markdown_it::plugins::cmark::block::fence::CodeFence;
use markdown_it::plugins::cmark::block::heading::ATXHeading;
use markdown_it::plugins::cmark::block::list::{BulletList, ListItem, OrderedList};
use markdown_it::plugins::cmark::block::paragraph::{Paragraph, ParagraphScanner};
use markdown_it::plugins::cmark::inline::emphasis::{Em, Strong};
use markdown_it::plugins::cmark::inline::newline::Hardbreak;
use markdown_it::{MarkdownIt, Node};

use super::{code, command, may_start, plain, word};
use crate::plugins::lazy;
use crate::plugins::math::Math;
use crate::plugins::target::Target;

pub(super) fn add(md: &mut MarkdownIt) {
    // Before the rules that would take their first character or line: a
    // backslash escape, a heading underlined inside a `\code`.
    md.inline.add_rule::<CommandScanner<'\\'>>().before_all();
    md.inline.add_rule::<CommandScanner<'@'>>().before_all();
    md.block.add_rule::<CodeScanner>().before_all();
    md.block.add_rule::<NumberedScanner>().before_all();
    md.block.add_rule::<LiScanner>().before_all();
    md.block.add_rule::<SectionScanner>().before_all();
    md.block
        .add_rule::<AnchorScanner>()
        .before::<ParagraphScanner>();
    md.block
        .add_rule::<BeforeCodeScanner>()
        .before::<ParagraphScanner>();
}

/// Inline commands starting with `MARKER`.
struct CommandScanner<const MARKER: char>;

impl<const MARKER: char> InlineRule for CommandScanner<MARKER> {
    const MARKER: char = MARKER;

    fn run(state: &mut InlineState) -> Option<(Node, usize)> {
        let text = &state.src[state.pos..state.pos_max];
        let after = text.strip_prefix(MARKER)?;
        // These may follow a word directly.
        if let Some(rest) = after.strip_prefix('f') {
            for (kind, brackets) in MATH.iter().enumerate() {
                if rest.starts_with(brackets.0) {
                    return math(state, kind);
                }
            }
        }
        let (name, end) = command(text)?;
        let starts = may_start(state.src[..state.pos].chars().next_back());
        // `@n` may be an email address's.
        if name == "n" && (starts || MARKER == '\\') {
            return Some((Node::new(Hardbreak), end));
        }
        if !starts {
            return None;
        }
        let rest = &text[end..];
        let argument = rest.trim_start();
        let word = word(argument);
        if word.is_empty() || argument.len() == rest.len() {
            return None;
        }
        let from = end + rest.len() - argument.len();
        let len = from + word.len();
        let mut node = match name {
            "c" | "p" => return Some((code(word), len)),
            "anchor" => return Some((Node::new(target(word)), len)),
            "b" => Node::new(Strong { marker: '*' }),
            "e" | "em" | "a" => Node::new(Em { marker: '*' }),
            _ => return None,
        };
        let mut inner = plain(word);
        inner.srcmap = state.get_map(state.pos + from, state.pos + len);
        node.children.push(inner);
        Some((node, len))
    }
}

/// What follows `\f` to open and to close math, and whether it is
/// display math.
const MATH: [(char, &str, bool); 3] = [('$', "f$", false), ('(', "f)", false), ('[', "f]", true)];

/// From where on (for an end) no closer follows in this inline text, for
/// each of [`MATH`]: once an opener finds none, no later one does.
#[derive(Debug, Default)]
struct NoCloser([Option<(usize, usize)>; 3]);

impl InlineRootExt for NoCloser {}

/// The math opened at the current position by `MATH[kind]`.
fn math(state: &mut InlineState, kind: usize) -> Option<(Node, usize)> {
    let known = state.inline_ext.get::<NoCloser>().and_then(|c| c.0[kind]);
    if known.is_some_and(|(from, max)| state.pos >= from && state.pos_max == max) {
        return None;
    }
    let (_, close, display) = MATH[kind];
    // An opener is 3 bytes, as is a closer with its `\` or `@`.
    let body = &state.src[state.pos + 3..state.pos_max];
    let end = body
        .match_indices(close)
        .map(|(at, _)| at)
        .find(|&at| body[..at].ends_with(['\\', '@']));
    let Some(end) = end else {
        let here = (state.pos, state.pos_max);
        state.inline_ext.get_or_insert_default::<NoCloser>().0[kind] = Some(here);
        return None;
    };
    let value = body[..end - 1].to_owned();
    Some((Node::new(Math { display, value }), end + 5))
}

/// The current line, unless it is indented code. It may be outside the
/// current container: a block there ends the paragraph before it.
fn line<'a>(state: &'a BlockState) -> Option<&'a str> {
    (state.line_indent(state.line) < state.md.max_indent).then(|| state.get_line(state.line))
}

/// Whether the current line is in the current container.
fn inside(state: &BlockState) -> bool {
    state.line < state.line_max && state.line_indent(state.line) >= 0
}

/// The text from `at` on line `first` through the lines that continue it
/// as a paragraph's, and the line after them.
fn text_from(state: &mut BlockState, first: usize, at: usize) -> (Node, usize) {
    let mut end = first + 1;
    while lazy(state, end) {
        end += 1;
    }
    let mut text = state.src[at..state.line_offsets[first].line_end].to_owned();
    let mut mapping = vec![(0, at)];
    if end > first + 1 {
        text.push('\n');
        let (more, lines) = state.get_lines(first + 1, end, state.blk_indent, false);
        mapping.extend(lines.iter().map(|&(to, from)| (to + text.len(), from)));
        text.push_str(&more);
    }
    (Node::new(InlineRoot::new(text, mapping)), end)
}

/// `\code` through `\endcode`, and `\verbatim` through `\endverbatim`, at
/// any indentation. Unclosed, they run to the end of their container.
struct CodeScanner;

impl CodeScanner {
    /// The block's end command, its language, and where the text after its
    /// start command is in the line.
    fn opening(line: &str) -> Option<(&'static str, String, usize)> {
        let (name, mut at) = command(line)?;
        let (end, mut language) = match name {
            "code" => ("endcode", String::new()),
            "verbatim" => ("endverbatim", "text".to_owned()),
            _ => return None,
        };
        if name == "code"
            && let Some((options, _)) = line[at..].strip_prefix('{').and_then(|r| r.split_once('}'))
        {
            let first = options.split(',').next().unwrap_or_default().trim();
            language = first.strip_prefix('.').unwrap_or(first).to_owned();
            at += options.len() + 2;
        }
        let rest = &line[at..];
        (rest.is_empty() || rest.starts_with(char::is_whitespace)).then_some((end, language, at))
    }

    /// Where `end` is in `text`, and where it ends.
    fn closing(text: &str, end: &str) -> Option<(usize, usize)> {
        text.match_indices(['\\', '@'])
            .find_map(|(at, _)| match command(&text[at..]) {
                Some((name, len)) if name == end => Some((at, at + len)),
                _ => None,
            })
    }
}

impl BlockRule for CodeScanner {
    fn check(state: &mut BlockState) -> Option<()> {
        Self::opening(state.get_line(state.line)).map(|_| ())
    }

    fn run(state: &mut BlockState) -> Option<(Node, usize)> {
        let start = state.line;
        let first = state.get_line(start);
        let (end, language, at) = Self::opening(first)?;
        let mut text = first[at..].to_owned();
        // The code's margin: the start command's, or its least indented
        // line's if that is less.
        let indent = (start + 1..state.line_max)
            .take_while(|&line| state.is_empty(line) || state.line_indent(line) >= 0)
            .take_while(|&line| Self::closing(state.get_line(line), end).is_none())
            .filter(|&line| !state.is_empty(line))
            .map(|line| state.line_offsets[line].indent_nonspace)
            .fold(state.line_offsets[start].indent_nonspace, i32::min)
            .max(0) as usize;
        let mut content = String::new();
        let mut next = start;
        let mut after = None;
        loop {
            let line_end = state.line_offsets[next].line_end;
            next += 1;
            let closing = Self::closing(&text, end);
            let kept = closing.map_or(text.as_str(), |(at, _)| &text[..at]);
            // The commands' own lines may hold code too.
            if (next > start + 1 && closing.is_none()) || !kept.trim().is_empty() {
                let kept = if next == start + 1 {
                    kept.trim_start()
                } else {
                    kept
                };
                content.push_str(if closing.is_some() {
                    kept.trim_end()
                } else {
                    kept
                });
                content.push('\n');
            }
            if let Some((_, at)) = closing {
                after = Some(line_end - (text.len() - at));
                break;
            }
            if next >= state.line_max || (!state.is_empty(next) && state.line_indent(next) < 0) {
                break;
            }
            text = state.get_lines(next, next + 1, indent, false).0;
        }
        let mut node = Node::new(CodeFence {
            info: language,
            marker: '`',
            marker_len: 3,
            content,
            lang_prefix: "",
        });
        let Some(after) = after else {
            return Some((node, next - start));
        };
        let rest = &state.src[after..state.line_offsets[next - 1].line_end];
        let text = rest.trim_start();
        if text.is_empty() {
            return Some((node, next - start));
        }
        // Text after the end command starts a paragraph.
        let at = after + rest.len() - text.len();
        node.srcmap = state.get_map_from_offsets(state.line_offsets[start].first_nonspace, after);
        state.node.children.push(node);
        let (text, next) = text_from(state, next - 1, at);
        let mut paragraph = Node::new(Paragraph);
        paragraph.srcmap = state.get_map_from_offsets(at, state.line_offsets[next - 1].line_end);
        paragraph.children.push(text);
        state.node.children.push(paragraph);
        Some((Node::default(), next - start))
    }
}

/// A paragraph up to a code command indented as far as indented code,
/// which the paragraph rule takes for more of its text.
struct BeforeCodeScanner;

impl BlockRule for BeforeCodeScanner {
    fn check(_: &mut BlockState) -> Option<()> {
        None
    }

    fn run(state: &mut BlockState) -> Option<(Node, usize)> {
        let start = state.line;
        let is_code = |state: &BlockState, line: usize| {
            state.line_indent(line) >= state.md.max_indent
                && CodeScanner::opening(state.get_line(line)).is_some()
        };
        (start + 1..state.line_max)
            .take_while(|&line| !state.is_empty(line))
            .find(|&line| is_code(state, line))?;
        let mut end = start + 1;
        while lazy(state, end) {
            end += 1;
        }
        if end >= state.line_max || !is_code(state, end) {
            return None;
        }
        let (text, mapping) = state.get_lines(start, end, state.blk_indent, false);
        let mut paragraph = Node::new(Paragraph);
        paragraph
            .children
            .push(Node::new(InlineRoot::new(text, mapping)));
        Some((paragraph, end - start))
    }
}

/// The label `name`.
fn target(name: &str) -> Target {
    Target {
        label: name.to_owned(),
    }
}

/// `\section name title` and those below it: a heading, and its label.
struct SectionScanner;

impl SectionScanner {
    /// The heading's level, its name, and where its title is in the line.
    fn section(state: &BlockState) -> Option<(u8, String, usize)> {
        let line = line(state)?.trim_end();
        let (command, end) = command(line)?;
        let level = match command {
            "section" => 1,
            "subsection" => 2,
            "subsubsection" => 3,
            "paragraph" => 4,
            _ => return None,
        };
        let argument = line[end..].trim_start();
        let name = argument.split(char::is_whitespace).next()?;
        if name.is_empty() || argument.len() == line.len() - end {
            return None;
        }
        let title = argument[name.len()..].trim_start();
        // Without a title, its name is.
        let title = if title.is_empty() { argument } else { title };
        Some((level, name.to_owned(), line.len() - title.len()))
    }
}

impl BlockRule for SectionScanner {
    fn check(state: &mut BlockState) -> Option<()> {
        Self::section(state).map(|_| ())
    }

    fn run(state: &mut BlockState) -> Option<(Node, usize)> {
        let (level, name, at) = Self::section(state)?;
        let mut label = Node::new(target(&name));
        label.srcmap = state.get_map(state.line, state.line);
        // Before the heading, it names it.
        state.node.children.push(label);
        let title = state.get_line(state.line)[at..].trim_end().to_owned();
        let mapping = vec![(0, state.line_offsets[state.line].first_nonspace + at)];
        let mut heading = Node::new(ATXHeading { level });
        heading
            .children
            .push(Node::new(InlineRoot::new(title, mapping)));
        Some((heading, 1))
    }
}

/// `\anchor name` on a line of its own, before a block: the block's label.
/// Elsewhere it is inline (see [`CommandScanner`]).
struct AnchorScanner;

impl BlockRule for AnchorScanner {
    fn check(_: &mut BlockState) -> Option<()> {
        None
    }

    fn run(state: &mut BlockState) -> Option<(Node, usize)> {
        let line = line(state)?;
        let (name, end) = command(line)?;
        let mut words = line[end..].split_whitespace();
        let (Some(label), None) = (words.next(), words.next()) else {
            return None;
        };
        let label = word(label);
        (name == "anchor" && !label.is_empty()).then(|| (Node::new(target(label)), 1))
    }
}

/// A list of `-#` items, nested by their indentation.
struct NumberedScanner;

impl NumberedScanner {
    /// Where the item's text starts in the current line.
    fn item(state: &BlockState) -> Option<usize> {
        let line = line(state)?;
        let rest = line.strip_prefix("-#")?;
        let text = rest.trim_start();
        (text.len() < rest.len() && !text.is_empty()).then(|| line.len() - text.len())
    }
}

impl BlockRule for NumberedScanner {
    fn check(state: &mut BlockState) -> Option<()> {
        // Between a list's items, an item is no other block.
        if state.node.is::<OrderedList>() {
            return None;
        }
        Self::item(state).map(|_| ())
    }

    fn run(state: &mut BlockState) -> Option<(Node, usize)> {
        let mut text = Self::item(state)?;
        let start = state.line;
        let list = Node::new(OrderedList {
            start: 1,
            marker: '#',
        });
        let outer = std::mem::replace(&mut state.node, list);
        let mut tight = true;
        let mut blank_before = false;
        loop {
            let first = state.line;
            let offsets = state.line_offsets[first].clone();
            let old = (state.blk_indent, state.list_indent, state.tight);
            // What is indented as far as the end of the marker is the
            // item's, so a nested list may be indented by 2.
            state.list_indent = Some(old.0 as u32);
            state.blk_indent = offsets.indent_nonspace.max(0) as usize + 2;
            state.tight = true;
            state.line_offsets[first].first_nonspace += text;
            // Its first line is where it is written, unless that would make
            // it indented code.
            let spaces = Some(text - 2).filter(|&n| n < state.md.max_indent as usize);
            state.line_offsets[first].indent_nonspace =
                (state.blk_indent + spaces.unwrap_or_default()) as i32;
            let list = std::mem::replace(&mut state.node, Node::new(ListItem));
            state.md.block.tokenize(state);
            tight &= state.tight && !blank_before;
            blank_before = state.line - first > 1 && state.is_empty(state.line - 1);
            (state.blk_indent, state.list_indent, state.tight) = old;
            state.line_offsets[first] = offsets;
            let mut item = std::mem::replace(&mut state.node, list);
            item.srcmap = state.get_map(first, state.line - 1);
            state.node.children.push(item);
            if !inside(state) || state.test_rules_at_line() {
                break;
            }
            match Self::item(state) {
                Some(next) => text = next,
                None => break,
            }
        }
        if tight {
            for item in &mut state.node.children {
                let children = std::mem::take(&mut item.children);
                for mut child in children {
                    if child.is::<Paragraph>() {
                        item.children.append(&mut child.children);
                    } else {
                        item.children.push(child);
                    }
                }
            }
        }
        let end = state.line;
        state.line = start;
        Some((std::mem::replace(&mut state.node, outer), end - start))
    }
}

/// A list of `\li` (or `\arg`) items. Each is one paragraph's text.
struct LiScanner;

impl LiScanner {
    /// Where the item's text starts in the current line.
    fn item(state: &BlockState) -> Option<usize> {
        let line = line(state)?;
        let (name, at) = command(line)?;
        let text = line[at..].trim_start();
        let is_item = matches!(name, "li" | "arg") && text.len() < line.len() - at;
        (is_item && !text.is_empty()).then(|| line.len() - text.len())
    }
}

impl BlockRule for LiScanner {
    fn check(state: &mut BlockState) -> Option<()> {
        Self::item(state).map(|_| ())
    }

    fn run(state: &mut BlockState) -> Option<(Node, usize)> {
        let start = state.line;
        let mut list = Node::new(BulletList { marker: '-' });
        while inside(state)
            && let Some(text) = Self::item(state)
        {
            let first = state.line;
            let at = state.line_offsets[first].first_nonspace;
            let (text, next) = text_from(state, first, at + text);
            let mut item = Node::new(ListItem);
            item.srcmap = Some(SourcePos::new(at, state.line_offsets[next - 1].line_end));
            item.children.push(text);
            list.children.push(item);
            state.line = next;
        }
        let end = state.line;
        state.line = start;
        (end > start).then(|| (list, end - start))
    }
}
