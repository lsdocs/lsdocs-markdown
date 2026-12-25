//! The markdown-it parser: CommonMark and the plugins MyST needs.

use lsdocs_plugin_sdk::protocol::Syntax;
use markdown_it::MarkdownIt;
use markdown_it::plugins::{cmark, extra};

use crate::plugins::dialect::{self, Preset};
use crate::plugins::{deflist, directive, footnote, math, role, target};

/// A parser for `syntax`'s directives and roles; with `front_matter`, a
/// file's leading front matter is read as such; with a `preset`, so is its
/// dialect's markup.
pub(crate) fn parser(syntax: &Syntax, front_matter: bool, preset: Option<Preset>) -> MarkdownIt {
    let mut md = MarkdownIt::new();
    cmark::add(&mut md);
    dialect::add_html(&mut md, preset);
    extra::tables::add(&mut md);
    extra::tasklist::add(&mut md);
    if front_matter {
        extra::front_matter::add(&mut md);
    }
    footnote::add(&mut md);
    math::add(&mut md);
    deflist::add(&mut md);
    directive::add(&mut md, syntax);
    role::add(&mut md);
    target::add(&mut md);
    if let Some(preset) = preset {
        dialect::add(&mut md, preset);
    }
    md
}
