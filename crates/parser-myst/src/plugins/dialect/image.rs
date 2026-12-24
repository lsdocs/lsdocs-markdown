//! Doxygen's `\image`: a figure on a line of its own, with an optional
//! caption and size, or an image in a sentence (`\image{inline}`).

use markdown_it::parser::block::{BlockRule, BlockState};
use markdown_it::parser::inline::{InlineRoot, InlineRule, InlineState};
use markdown_it::{MarkdownIt, Node, NodeValue};

use super::{command, may_start};

/// Adds the images.
pub(super) fn add(md: &mut MarkdownIt) {
    md.inline.add_rule::<InlineScanner<'\\'>>().before_all();
    md.inline.add_rule::<InlineScanner<'@'>>().before_all();
    md.block.add_rule::<FigureScanner>().before_all();
}

/// An image. As a figure, its children are the caption's.
#[derive(Debug)]
pub(crate) struct DialectImage {
    pub(crate) url: String,
    /// The caption as written, for an image in a sentence.
    pub(crate) text: Option<String>,
    /// Whether it is a figure.
    pub(crate) figure: bool,
    pub(crate) id: Option<String>,
    pub(crate) width: Option<String>,
    pub(crate) height: Option<String>,
}

impl NodeValue for DialectImage {}

/// The formats of images, of which only those for `html` are shown.
const FORMATS: [&str; 5] = ["html", "latex", "docbook", "rtf", "xml"];

/// An `\image` command as written.
struct Written<'a> {
    inline: bool,
    id: Option<&'a str>,
    format: &'a str,
    file: &'a str,
    /// The caption, and where it is in the text.
    caption: Option<(usize, &'a str)>,
    width: Option<String>,
    height: Option<String>,
    /// Where it ends in the text.
    len: usize,
}

impl<'a> Written<'a> {
    /// The command `text` starts with.
    fn read(text: &'a str) -> Option<Self> {
        let (name, mut at) = command(text)?;
        if name != "image" {
            return None;
        }
        let (mut inline, mut id) = (false, None);
        if let Some(rest) = text[at..].strip_prefix('{') {
            // Up to the next brace or command only: a text of unclosed ones
            // would take quadratic time.
            let end = rest.find(['{', '}', '\\', '@'])?;
            let options = rest.split_at(end).0;
            if !rest[end..].starts_with('}') {
                return None;
            }
            for option in options.split(',').map(str::trim) {
                inline |= option == "inline";
                id = option.strip_prefix("anchor:").map(str::trim).or(id);
            }
            at += options.len() + 2;
        }
        let (_, format) = argument(text, &mut at)?;
        let mut file = quoted(text, &mut at);
        // In a sentence, its punctuation follows.
        let mut ended = false;
        if file.is_none() {
            file = argument(text, &mut at);
            if let Some((from, name)) = file.filter(|_| inline) {
                let name = unpunctuated(name);
                ended = from + name.len() < at;
                at = from + name.len();
                file = Some((from, name));
            }
        }
        let mut out = Self {
            inline,
            id: id.filter(|id| !id.is_empty()),
            format: FORMATS.into_iter().find(|f| *f == format)?,
            file: file.map(|(_, file)| file).filter(|f| !f.is_empty())?,
            caption: if ended { None } else { quoted(text, &mut at) },
            width: None,
            height: None,
            len: at,
        };
        while !ended && let Some((from, mut size)) = argument(text, &mut at) {
            if inline {
                size = unpunctuated(size);
                ended = from + size.len() < at;
                at = from + size.len();
            }
            if let Some(width) = size.strip_prefix("width=") {
                out.width = length(width);
            } else if let Some(height) = size.strip_prefix("height=") {
                out.height = length(height);
            } else {
                break;
            }
            out.len = at;
        }
        Some(out)
    }

    /// Its node; `None` if it is for another format.
    fn node(&self) -> Option<Node> {
        (self.format == "html").then(|| {
            Node::new(DialectImage {
                url: url(self.file),
                text: self.caption.map(|(_, text)| text.to_owned()),
                figure: !self.inline,
                id: self.id.map(str::to_owned),
                width: self.width.clone(),
                height: self.height.clone(),
            })
        })
    }
}

/// `word` without the punctuation it ends with.
fn unpunctuated(word: &str) -> &str {
    word.trim_end_matches(['.', ',', ';', ':', '!', '?', ')'])
}

/// The word after the whitespace at `at`, which moves past it, and where
/// it starts.
fn argument<'a>(text: &'a str, at: &mut usize) -> Option<(usize, &'a str)> {
    let rest = &text[*at..];
    let word = rest.trim_start();
    let from = *at + rest.len() - word.len();
    let word = word.split(char::is_whitespace).next()?;
    if from == *at || word.is_empty() {
        return None;
    }
    *at = from + word.len();
    Some((from, word))
}

/// As [`argument`], what is in the quotes after the whitespace.
fn quoted<'a>(text: &'a str, at: &mut usize) -> Option<(usize, &'a str)> {
    let rest = &text[*at..];
    let quote = rest.trim_start();
    let from = *at + rest.len() - quote.len() + 1;
    if from == *at + 1 {
        return None;
    }
    let (inner, _) = quote.strip_prefix('"')?.split_once('"')?;
    *at = from + inner.len() + 1;
    Some((from, inner))
}

/// `size` as a CSS length, a bare number being pixels; `None` for none
/// (LaTeX's `\textwidth`).
fn length(size: &str) -> Option<String> {
    let size = size.trim_matches('"');
    let unit = size.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
    let known = unit == "%" || unit.chars().all(|c| c.is_ascii_alphabetic());
    match unit {
        _ if unit.len() == size.len() || !known => None,
        "" => Some(format!("{size}px")),
        _ => Some(size.to_owned()),
    }
}

/// The URL of the file (or URL) `file`.
fn url(file: &str) -> String {
    if file.contains("://") {
        return file.replace(' ', "%20");
    }
    let mut out = String::with_capacity(file.len());
    for c in file.chars() {
        match c {
            '\\' => out.push('/'),
            '%' | ' ' | '#' | '?' => out.push_str(&format!("%{:02X}", u32::from(c))),
            _ => out.push(c),
        }
    }
    out
}

/// `\image{inline}` in a sentence.
struct InlineScanner<const MARKER: char>;

impl<const MARKER: char> InlineRule for InlineScanner<MARKER> {
    const MARKER: char = MARKER;

    fn run(state: &mut InlineState) -> Option<(Node, usize)> {
        if !may_start(state.src[..state.pos].chars().next_back()) {
            return None;
        }
        let text = &state.src[state.pos..state.pos_max];
        // A line's, as the command is.
        let line = text.split('\n').next()?;
        let image = Written::read(line).filter(|image| image.inline)?;
        Some((image.node().unwrap_or_default(), image.len))
    }
}

/// `\image` on a line of its own.
struct FigureScanner;

impl FigureScanner {
    fn read<'a>(state: &'a BlockState) -> Option<Written<'a>> {
        if state.line_indent(state.line) >= state.md.max_indent {
            return None;
        }
        let line = state.get_line(state.line).trim_end();
        Written::read(line).filter(|image| !image.inline && image.len == line.len())
    }
}

impl BlockRule for FigureScanner {
    fn check(state: &mut BlockState) -> Option<()> {
        Self::read(state).map(|_| ())
    }

    fn run(state: &mut BlockState) -> Option<(Node, usize)> {
        let image = Self::read(state)?;
        let Some(mut node) = image.node() else {
            return Some((Node::default(), 1));
        };
        if let Some((at, text)) = image.caption.filter(|(_, text)| !text.trim().is_empty()) {
            let from = state.line_offsets[state.line].first_nonspace + at;
            let mapping = vec![(0, from)];
            node.children
                .push(Node::new(InlineRoot::new(text.to_owned(), mapping)));
        }
        Some((node, 1))
    }
}
