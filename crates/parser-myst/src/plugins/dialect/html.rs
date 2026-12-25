//! HTML in Doxygen's comments. A tag that is not one of HTML's is text, as
//! in Doxygen: comments name types with arguments (`Vec<bool>`), which
//! Markdown would read as text and a tag. Unlike in Doxygen, so is one in
//! mixed case (`Vec<Object>`), which is a type's name rather than a tag.

use markdown_it::parser::block::{BlockRule, BlockState};
use markdown_it::parser::inline::{InlineRule, InlineState};
use markdown_it::plugins::html::{html_block::HtmlBlockScanner, html_inline};
use markdown_it::{MarkdownIt, Node};

use super::plain;

/// Adds HTML, in place of markdown-it's own rules.
pub(crate) fn add(md: &mut MarkdownIt) {
    html_inline::add(md);
    md.inline.add_rule::<TextScanner>().before_all();
    md.block.add_rule::<BlockScanner>();
}

/// The `<` of what is not a tag.
struct TextScanner;

impl InlineRule for TextScanner {
    const MARKER: char = '<';

    fn run(state: &mut InlineState) -> Option<(Node, usize)> {
        is_text(&state.src[state.pos..state.pos_max]).then(|| (plain("<"), 1))
    }
}

/// Blocks of HTML, but for a line that is only a tag that is not HTML's.
struct BlockScanner;

impl BlockRule for BlockScanner {
    const NAMES: &'static [&'static str] = &["html_block"];

    fn check(state: &mut BlockState) -> Option<()> {
        if is_text(state.get_line(state.line)) {
            return None;
        }
        HtmlBlockScanner::check(state)
    }

    fn run(state: &mut BlockState) -> Option<(Node, usize)> {
        if is_text(state.get_line(state.line)) {
            return None;
        }
        HtmlBlockScanner::run(state)
    }
}

/// Whether the `<` that `text` starts with is one of a type's arguments or
/// the like: a tag that is not HTML's, or a qualified name (`<std::string>`),
/// which Markdown would read as a link with the scheme `std`.
fn is_text(text: &str) -> bool {
    let Some(tag) = text.strip_prefix('<') else {
        return false;
    };
    let tag = tag.strip_prefix('/').unwrap_or(tag);
    let end = tag
        .find(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_')
        .unwrap_or(tag.len());
    let (name, rest) = tag.split_at(end);
    if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return false;
    }
    let is_tag =
        rest.is_empty() || rest.starts_with(['>', ' ', '\t', '\n']) || rest.starts_with("/>");
    rest.starts_with("::") || is_tag && !is_html(name)
}

/// Whether `name` is that of one of HTML's tags, in one case (`Object` and
/// `Time` are types), or of a tag of XML documentation comments.
fn is_html(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    (name == lower || name == name.to_ascii_uppercase()) && HTML.contains(&lower.as_str())
        || XML.contains(&name)
}

/// The tags of HTML, those it had once too.
#[rustfmt::skip]
const HTML: &[&str] = &[
    "a", "abbr", "acronym", "address", "applet", "area", "article", "aside",
    "audio", "b", "base", "basefont", "bdi", "bdo", "big", "blink",
    "blockquote", "body", "br", "button", "canvas", "caption", "center",
    "cite", "code", "col", "colgroup", "data", "datalist", "dd", "del",
    "details", "dfn", "dialog", "dir", "div", "dl", "dt", "em", "embed",
    "fieldset", "figcaption", "figure", "font", "footer", "form", "frame",
    "frameset", "h1", "h2", "h3", "h4", "h5", "h6", "head", "header",
    "hgroup", "hr", "html", "i", "iframe", "img", "input", "ins", "kbd",
    "label", "legend", "li", "link", "main", "map", "mark", "marquee",
    "menu", "menuitem", "meta", "meter", "multicol", "nav", "nobr",
    "noembed", "noframes", "noscript", "object", "ol", "optgroup", "option",
    "output", "p", "param", "picture", "plaintext", "pre", "progress", "q",
    "rb", "rp", "rt", "rtc", "ruby", "s", "samp", "script", "search",
    "section", "select", "slot", "small", "source", "span", "strike",
    "strong", "style", "sub", "summary", "sup", "table", "tbody", "td",
    "template", "textarea", "tfoot", "th", "thead", "time", "title", "tr",
    "track", "tt", "u", "ul", "var", "video", "wbr", "xmp",
];

/// The tags of XML documentation comments (`<see cref="..."/>`).
#[rustfmt::skip]
const XML: &[&str] = &[
    "c", "description", "example", "exception", "include", "inheritdoc",
    "item", "list", "listheader", "para", "paramref", "permission",
    "remarks", "returns", "see", "seealso", "term", "typeparam",
    "typeparamref", "value",
];
