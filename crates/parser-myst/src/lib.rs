//! The MyST Markdown parser plugin, `parser-myst`.
//!
//! Parses Markdown with markdown-it (the `markdown-it-rs` crate), the
//! parser MyST is built on, with MyST's syntax as markdown-it rules, into
//! a document tree in the shared shape (see "Document shape" in
//! `spec/wire.md`). Every node carries the byte span it came from.
//!
//! - Top-level headings open sections: everything up to the next heading of
//!   the same or a higher level is nested in a `section` whose first child
//!   is the heading. Headings inside block quotes or lists stay headings.
//! - Extensions: GitHub tables, task lists and alerts (`> [!NOTE]` becomes
//!   an `admonition`), footnotes (`[^1]`), definition lists, and math
//!   (`$x$` inline, `$$x$$` display).
//! - Front matter: YAML between `---` fences, or TOML between `+++` fences,
//!   at the very start of the file. It must be a mapping; it becomes the
//!   document's metadata.
//! - An explicit `{#id}` on a heading becomes its section's `id`, as does
//!   a `(label)=` target before it; a target elsewhere is an `anchor`. The
//!   host generates the other ids after parsing.
//! - Raw HTML becomes `raw` nodes with format `html`.
//! - Soft line breaks become `\n` within text; hard breaks become
//!   `line_break` nodes.
//! - Directives and roles, in MyST's syntax: a backtick, tilde or colon
//!   (`:::`) fence whose info string starts with `{name}` is a directive
//!   (the rest of the info line is its argument, leading `:option: value`
//!   lines or a `---` YAML block its options, the rest its content), and
//!   `` {name}`text` `` is a role. Those plugins declare (see "Syntax
//!   extensions" in `spec/wire.md`) are read by their declaration: options
//!   are checked and markup content is parsed in place, with the page's
//!   link references and footnotes, into `directive` and `role` nodes.
//!   Other directives become `directive` nodes with the content as text,
//!   as unknown reStructuredText directives do; other roles stay text and
//!   code.
//! - `eval-rst` (MyST's): its content is reStructuredText, parsed by the
//!   host's reStructuredText parser (`host/parse`, a block fragment) and
//!   put in its place. Its sections nest under the section it is in. Node
//!   spans point into the file when the content is one slice of it, and
//!   at the directive otherwise (inside a block quote, say). Parsed
//!   without a host ([`parse`]), it stays a `directive` node holding the
//!   text.
//! - The admonitions `attention`, `caution`, `danger`, `error`, `hint`,
//!   `important`, `note`, `tip` and `warning`, and `admonition`, whose
//!   argument is its title: `admonition` nodes, unless a plugin declares a
//!   directive of the name. Text on the opening line of the others starts
//!   their first paragraph (other block markup there is text). Options: `class` (the first is the kind of an
//!   `admonition`), `name` (a label) and `collapsible`. These and
//!   `eval-rst` are the parser's built-ins ([`builtins`]).
//! - Fragments (`fragment` in the request): no front matter is read, and
//!   an inline fragment is the children of its one paragraph.
//! - Dialect presets (a fragment's `dialect_preset`), for doc comments:
//!   they add a dialect's markup to all of the above. A name that is none
//!   of these is ignored. Section tags (`\param`, `@returns`) stay text.
//!   - `doxygen`: `\c` and `\p` (code), `\b` (strong), `\e`, `\em` and
//!     `\a` (emphasis) style the next word; `\f$x\f$` and `\f(x\f)` are
//!     inline math, `\f[x\f]` display math, `\n` a line break; `\code` and
//!     `\verbatim` blocks; lists of `-#` items (numbered) and of `\li` or
//!     `\arg` items; `\section name title`, `\subsection`,
//!     `\subsubsection` and `\paragraph` are headings of levels 1 to 4,
//!     labelled `name`; `\anchor name` is a label;
//!     `\image html file "caption" width=400px` on a line of its own is a
//!     figure (`{anchor:id}` gives it an id), and `\image{inline}` an image
//!     in the sentence. Images for other formats than `html` are left out.
//!     A tag that is not one of HTML's is text (`Vec<bool>`), and so are
//!     one in mixed case (`Vec<Object>`) and a qualified name in angle
//!     brackets (`<std::string>`).
//!     `@` may stand for the backslash.
//!   - `jsdoc`: `{@code x}` is code, `{@literal x}` text with no markup
//!     read in it, and `{@label X}` shows nothing.

mod admonition;
#[cfg(test)]
mod admonition_tests;
mod convert;
#[cfg(test)]
mod eval_rst_tests;
mod lines;
mod md;
mod plugins;

use lsdocs_plugin_sdk::doctree::Document;
use std::panic::{AssertUnwindSafe, catch_unwind};

use lsdocs_plugin_sdk::doctree::Node;
use lsdocs_plugin_sdk::fragment::{finish, nest_sections, pin_spans, shift_spans};
use lsdocs_plugin_sdk::protocol::{
    Builtins, ContentSyntax, Diagnostic, DirectiveSyntax, Fragment, FragmentContext,
    HostParseParams, Origin, ParseParams, ParseResult, Severity, Syntax,
};
use lsdocs_plugin_sdk::{BoxFuture, Context, Parser, Plugin, PluginResult};

use crate::plugins::dialect::Preset;
use crate::plugins::directive::EVAL_RST;

/// What MyST builds in: `eval-rst`, whose text content is
/// reStructuredText, and the admonitions. No roles.
pub fn builtins() -> Builtins {
    let mut directives = vec![DirectiveSyntax {
        name: EVAL_RST.into(),
        content: ContentSyntax::Text,
        description: Some(
            "Embeds reStructuredText in a Markdown document.\n\n\
                 The content is parsed as reStructuredText and its output takes the \
                 directive's place."
                .into(),
        ),
        ..DirectiveSyntax::default()
    }];
    directives.extend_from_slice(admonition::syntax());
    Builtins {
        directives,
        roles: Vec::new(),
    }
}

/// The plugin, as registered with the host.
pub fn plugin() -> Plugin {
    Plugin::new("parser-myst", env!("CARGO_PKG_VERSION"))
        .parser(Myst)
        .cacheable()
}

/// The MyST parser.
#[derive(Debug, Clone, Copy, Default)]
pub struct Myst;

impl Parser for Myst {
    fn extensions(&self) -> Vec<String> {
        vec!["md".into(), "markdown".into()]
    }

    fn builtins(&self) -> Builtins {
        builtins()
    }

    async fn parse(&self, params: ParseParams, ctx: &Context) -> PluginResult<ParseResult> {
        let (mut document, mut diagnostics) = parse_text(
            &params.source,
            &params.text,
            &params.syntax,
            params.fragment.is_none(),
            params
                .fragment
                .as_ref()
                .and_then(|f| f.dialect_preset.as_deref())
                .and_then(Preset::named),
        );
        let mut dependencies = Vec::new();
        EvalRst {
            params: &params,
            ctx,
            diagnostics: &mut diagnostics,
            dependencies: &mut dependencies,
        }
        .fill(&mut document.children, 0)
        .await;
        let result = ParseResult {
            document,
            diagnostics,
            dependencies,
        };
        Ok(finish(&params, result))
    }
}

/// Fills `eval-rst` placeholders through `host/parse`.
struct EvalRst<'a> {
    params: &'a ParseParams,
    ctx: &'a Context,
    diagnostics: &'a mut Vec<Diagnostic>,
    dependencies: &'a mut Vec<String>,
}

impl EvalRst<'_> {
    /// Replaces each placeholder in `nodes` (at any depth) with the nodes
    /// its reStructuredText makes.
    fn fill<'b>(&'b mut self, nodes: &'b mut Vec<Node>, enclosing: u8) -> BoxFuture<'b, ()> {
        Box::pin(async move {
            let mut i = 0;
            while i < nodes.len() {
                if let Node::Directive(directive) = &nodes[i]
                    && directive.name == EVAL_RST
                {
                    if let Some(mut parsed) = self.parse(directive).await {
                        nest_sections(&mut parsed, enclosing);
                        let n = parsed.len();
                        nodes.splice(i..=i, parsed);
                        i += n;
                        continue;
                    }
                } else {
                    // Inside a section, its title is the enclosing one.
                    let inner = match &nodes[i] {
                        Node::Section(s) => match s.children.first() {
                            Some(Node::Heading(h)) => h.level,
                            _ => enclosing,
                        },
                        _ => enclosing,
                    };
                    if let Some(children) = nodes[i].children_mut() {
                        self.fill(children, inner).await;
                    }
                }
                i += 1;
            }
        })
    }

    /// The nodes `placeholder`'s reStructuredText makes, or `None` (with a
    /// warning) if the host cannot parse it.
    async fn parse(
        &mut self,
        placeholder: &lsdocs_plugin_sdk::doctree::Directive,
    ) -> Option<Vec<Node>> {
        let Some(Node::Text(body)) = placeholder.children.first() else {
            return Some(Vec::new());
        };
        let source = &self.params.source;
        // The body as it is in the file (line endings and all), if it is
        // one slice of it.
        let slice = body.span.and_then(|s| {
            let text = self.params.text.get(s.start as usize..s.end as usize)?;
            Some((text.to_owned(), s.start))
        });
        let (text, offset) = match slice {
            Some((text, at)) => (text, Some(at)),
            None => (body.value.clone(), None),
        };
        let request = HostParseParams {
            extension: "rst".into(),
            source: source.clone(),
            text,
            fragment: Some(Fragment {
                context: FragmentContext::Block,
                ..Default::default()
            }),
            origin: offset.map(|offset| Origin {
                source: source.clone(),
                offset,
                ..Default::default()
            }),
            ..HostParseParams::default()
        };
        match self.ctx.host_parse(request).await {
            Ok(result) => {
                let mut nodes = result.document.children;
                match offset {
                    Some(offset) => shift_spans(&mut nodes, offset),
                    None => pin_spans(&mut nodes, placeholder.span),
                }
                for mut d in result.diagnostics {
                    if offset.is_none() && d.source.as_deref().is_none_or(|s| s == source) {
                        d.source = Some(source.clone());
                        d.span = placeholder.span;
                    }
                    self.diagnostics.push(d);
                }
                self.dependencies.extend(result.dependencies);
                Some(nodes)
            }
            Err(e) => {
                self.diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    message: format!("directive \"{EVAL_RST}\": cannot parse its content: {e}"),
                    source: Some(source.clone()),
                    span: placeholder.span,
                    code: Some("directive".into()),
                    ..Default::default()
                });
                None
            }
        }
    }
}

/// Parses Markdown into a document, plus any problems found (e.g. invalid
/// front matter).
pub fn parse(source: &str, input: &str) -> (Document, Vec<Diagnostic>) {
    parse_with_syntax(source, input, &Syntax::default())
}

/// Parses Markdown as [`parse`] does, reading the directives and roles of
/// `syntax` by their declarations.
pub fn parse_with_syntax(
    source: &str,
    input: &str,
    syntax: &Syntax,
) -> (Document, Vec<Diagnostic>) {
    parse_text(source, input, syntax, true, None)
}

/// [`parse_with_syntax`], reading front matter only with `front_matter`.
fn parse_text(
    source: &str,
    input: &str,
    syntax: &Syntax,
    front_matter: bool,
    preset: Option<Preset>,
) -> (Document, Vec<Diagnostic>) {
    let text = lines::normalize(input);
    let md = md::parser(syntax, front_matter, preset);
    // markdown-it-rs 0.7 can overflow on some input (its emphasis rule):
    // in builds with overflow checks that panics; report it, don't crash.
    let parsed = catch_unwind(AssertUnwindSafe(|| md.parse(&text.text)));
    let (mut document, mut diagnostics) = match parsed {
        Ok(root) => convert::document(source, &text.text, &root),
        Err(_) => (
            Document::new(source),
            vec![Diagnostic {
                severity: Severity::Error,
                message: "the Markdown parser (markdown-it-rs) failed on this file".into(),
                source: Some(source.to_owned()),
                span: None,
                code: Some("parser-failed".into()),
                ..Default::default()
            }],
        ),
    };
    text.map(&mut document, &mut diagnostics);
    (document, diagnostics)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::*;
    use lsdocs_plugin_sdk::doctree::{Align, Node, Span, Text};
    use serde_json::{Value, json};

    /// The plugin is a parser only: it declares no hooks and defines no
    /// roles, directives or node kinds (those come from other plugins and
    /// reach it as `syntax`). A change here is a visible diff.
    #[test]
    fn declares_hooks() {
        let caps = plugin().capabilities();
        assert!(caps.hooks.is_empty(), "{:?}", caps.hooks);
        assert_eq!(caps.defines, Default::default());
        assert_eq!(caps.parse.unwrap().extensions, ["md", "markdown"]);
    }

    /// Every built-in directive, role and directive option carries a
    /// non-empty description (editors show it in completion and hover).
    #[test]
    fn builtins_have_descriptions() {
        let parse = plugin().capabilities().parse;
        assert!(parse.is_some(), "no parse capability");
        let builtins = parse.unwrap().builtins;
        let filled = |d: &Option<String>| d.as_deref().is_some_and(|s| !s.trim().is_empty());
        let mut missing = Vec::new();
        for directive in &builtins.directives {
            if !filled(&directive.description) {
                missing.push(format!("directive {}", directive.name));
            }
            for (option, spec) in &directive.options {
                if !filled(&spec.description) {
                    missing.push(format!("option {}:{option}", directive.name));
                }
            }
        }
        for role in &builtins.roles {
            if !filled(&role.description) {
                missing.push(format!("role {}", role.name));
            }
        }
        assert!(missing.is_empty(), "missing descriptions: {missing:?}");
    }

    /// The directives of `input`'s first top-level node, as JSON.
    fn mdit_json(input: &str) -> (Vec<Node>, serde_json::Value) {
        let (doc, diagnostics) = parse_with_syntax("t.md", input, &syntax());
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let value = serde_json::to_value(&doc.children).unwrap();
        (doc.children, value)
    }

    #[test]
    fn colon_fence_is_a_directive() {
        let (nodes, value) =
            mdit_json(":::{versionadded} 1.2 beta\n:class: x\n\n*New* here.\n:::\n");
        assert_eq!(value[0]["name"], "versionadded");
        assert_eq!(
            directive_parts(&value[0]),
            json!({"argument": "1.2 beta", "options": {"class": "x"}})
        );
        assert_eq!(plain(nodes[0].children()), "New here.");
    }

    #[test]
    fn colon_fences_nest() {
        let (nodes, value) =
            mdit_json("::::{versionadded} 1\n:::{versionadded} 2\ninner\n:::\nouter\n::::\n");
        assert_eq!(nodes.len(), 1);
        let outer = nodes[0].children();
        assert_eq!(value[0]["children"][0]["argument"], "2");
        assert_eq!(plain(outer[0].children()), "inner");
        assert_eq!(plain(&outer[1..]), "outer");
    }

    #[test]
    fn unterminated_colon_fence_runs_to_end() {
        let (nodes, _) = mdit_json(":::{versionadded} 1\ntext\n\nmore\n");
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].children().len(), 2);
        let (nodes, _) = mdit_json("> :::{versionadded} 1\n> x\n\nafter\n");
        assert_eq!(nodes.len(), 2);
        assert_eq!(plain(&nodes[1..]), "after");
    }

    #[test]
    fn directive_content_sees_page_references() {
        let (nodes, _) =
            mdit_json("```{versionadded} 1\n[x][r] and note[^n]\n```\n\n[r]: /u\n\n[^n]: N.\n");
        let inline = nodes[0].children()[0].children();
        let Node::Link(link) = &inline[0] else {
            panic!("{inline:?}")
        };
        assert_eq!(link.url, "/u");
        assert!(inline.iter().any(|n| n.kind() == "footnote_reference"));
    }

    /// `nodes` as `kind` or `kind(id)`, top level only.
    fn ids(nodes: &[Node]) -> Vec<String> {
        nodes
            .iter()
            .map(|n| match n {
                Node::ObjectTarget(t) => format!("label({})", t.id),
                Node::Section(s) => format!("section({})", s.id.as_deref().unwrap_or("-")),
                n => n.kind().into_owned(),
            })
            .collect()
    }

    #[test]
    fn target_is_an_object_target() {
        let (nodes, _) = mdit_json(
            "(My-Label)=

text
",
        );
        let Node::ObjectTarget(t) = &nodes[0] else {
            panic!("{nodes:?}")
        };
        assert_eq!(
            (t.id.as_str(), t.domain.as_str(), t.kind.as_str()),
            ("My-Label", "std", "label")
        );
        assert_eq!((t.name.as_str(), t.display.as_deref()), ("My-Label", None));
    }

    #[test]
    fn heading_label_keeps_its_object_target() {
        let (nodes, _) = mdit_json(
            "(intro)=
# Introduction

Text.
",
        );
        let Node::Section(s) = &nodes[0] else {
            panic!("{nodes:?}")
        };
        assert_eq!(s.id.as_deref(), Some("intro"));
        assert_eq!(s.children[0].kind(), "heading");
        let Node::ObjectTarget(t) = &s.children[1] else {
            panic!("{s:?}")
        };
        assert_eq!(t.id, "intro");
        assert_eq!(t.display.as_deref(), Some("Introduction"));
    }

    #[test]
    fn target_names_next_section() {
        let (nodes, _) = mdit_json("(intro)=\n# Intro\n");
        assert_eq!(ids(&nodes), ["section(intro)"]);
        let (nodes, _) = mdit_json("(intro)=\n\n## Intro\n");
        assert_eq!(ids(&nodes), ["section(intro)"]);
    }

    #[test]
    fn target_elsewhere_is_a_label() {
        let input = "(a)=\n\ntext\n";
        let (nodes, _) = mdit_json(input);
        assert_eq!(ids(&nodes), ["label(a)", "paragraph"]);
        assert_eq!(at(input, &nodes[0]), "(a)=\n");
    }

    #[test]
    fn target_at_end_is_a_label() {
        let (nodes, _) = mdit_json("text\n(z)=\n");
        assert_eq!(ids(&nodes), ["paragraph", "label(z)"]);
    }

    #[test]
    fn explicit_heading_id_wins_over_target() {
        let (nodes, _) = mdit_json("(t)=\n# H {#x}\n");
        assert_eq!(ids(&nodes), ["label(t)", "section(x)"]);
    }

    #[test]
    fn footnote_and_math_edges() {
        // An undefined label is text; a definition's indented paragraph is
        // its own.
        let doc = parse_ok("Undefined[^none] here.\n");
        assert_eq!(plain_text_of(&doc.children[0]), "Undefined[^none] here.");
        let doc = parse_ok("x[^a]\n\n[^a]: First.\n\n    Second.\n");
        let Node::FootnoteDefinition(def) = &doc.children[1] else {
            panic!("{doc:?}")
        };
        assert_eq!(def.children.len(), 2);
        // `$` before a digit or after a space does not delimit math.
        let doc = parse_ok("Price $5 and $ x $ no.\n");
        assert_eq!(plain_text_of(&doc.children[0]), "Price $5 and $ x $ no.");
        let doc = parse_ok("$$\nx^2\n$$\n");
        let Node::Math(math) = &doc.children[0].children()[0] else {
            panic!("{doc:?}")
        };
        assert_eq!((math.value.as_str(), math.display), ("\nx^2\n", true));
    }

    #[test]
    fn alert_and_definition_edges() {
        let doc = parse_ok("> [!note]\n> lower\n");
        let Node::Admonition(alert) = &doc.children[0] else {
            panic!("{doc:?}")
        };
        assert_eq!(alert.kind, "note");
        let doc = parse_ok("Term\n: One\n: Two\n\nOther\n: Def\n");
        let kinds: Vec<_> = doc.children[0]
            .children()
            .iter()
            .map(|n| n.kind())
            .collect();
        assert_eq!(
            kinds,
            [
                "definition_term",
                "definition_description",
                "definition_description",
                "definition_term",
                "definition_description"
            ]
        );
    }

    #[test]
    fn role_text_reads_as_code() {
        let (doc, _) = parse_with_syntax("t.md", "{kbd}` a  b `\n", &syntax());
        let value = serde_json::to_value(&doc.children[0].children()[0]).unwrap();
        assert_eq!(value["text"], "a  b");
    }

    /// Asserts every span in `doc` (and its diagnostics) lies in `input`
    /// on character boundaries.
    fn spans_in_input(input: &str, doc: &Document, diagnostics: &[Diagnostic]) {
        let mut spans: Vec<Span> = doc.descendants().filter_map(Node::span).collect();
        spans.extend(diagnostics.iter().filter_map(|d| d.span));
        for s in spans {
            let (a, b) = (s.start as usize, s.end as usize);
            assert!(
                a <= b
                    && b <= input.len()
                    && input.is_char_boundary(a)
                    && input.is_char_boundary(b),
                "span {a}..{b} outside {input:?}"
            );
        }
    }

    #[test]
    fn crlf_reads_as_lf_with_spans_in_the_file() {
        let input = "*a\r\nb*\r\n";
        let (doc, diagnostics) = parse("t.md", input);
        spans_in_input(input, &doc, &diagnostics);
        assert_eq!(at(input, &doc.children[0].children()[0]), "*a\r\nb*");
        let input = "# T\r\n\r\npara\r\n";
        let doc = parse_ok(input);
        let Node::Section(section) = &doc.children[0] else {
            panic!("{doc:?}")
        };
        assert_eq!(at(input, &section.children[0]), "# T\r\n");
        assert_eq!(at(input, &section.children[1]), "para\r\n");
    }

    #[test]
    fn spans_stay_in_the_file() {
        for input in [
            "- *x*\n\ta*b*\n",
            "- *`*\n\ta",
            ">\t:",
            "- \n\t:\n",
            "Intro paragraph here.\n\nword \n*x*\n",
            "*\u{e9}\r\n]*",
        ] {
            let (doc, diagnostics) = parse("t.md", input);
            spans_in_input(input, &doc, &diagnostics);
        }
    }

    #[test]
    fn inline_argument_span_is_the_argument() {
        let input = "```{centered} e\n```\n";
        let (doc, _) = parse_with_syntax("t.md", input, &syntax());
        let argument = &doc.children[0].children()[0];
        assert_eq!(argument.span(), Some(Span::new(14, 15)));
    }

    #[test]
    fn lazy_lines_continue_footnotes_and_definitions() {
        let doc = parse_ok("x[^n]\n\n[^n]: a\nb\n");
        assert_eq!(doc.children.len(), 2, "{doc:?}");
        assert_eq!(plain(doc.children[1].children()), "a\nb");
        let doc = parse_ok("Term\n: def\nlazy\n");
        assert_eq!(doc.children.len(), 1, "{doc:?}");
        assert_eq!(plain(&doc.children[0].children()[1..]), "def\nlazy");
    }

    #[test]
    fn unclosed_math_and_footnotes_are_linear() {
        let started = std::time::Instant::now();
        parse_ok(&"$x [^a ".repeat(30_000));
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
    }

    fn parse_ok(input: &str) -> Document {
        let (doc, diagnostics) = parse("t.md", input);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        doc
    }

    fn at(input: &str, node: &Node) -> String {
        let s = node.span().unwrap();
        input[s.start as usize..s.end as usize].to_owned()
    }

    #[test]
    fn block_structure_and_spans() {
        let input = "# Title\n\nSome *em* and **strong** with `code`.\n\n> quote\n\n---\n";
        let doc = parse_ok(input);
        let [Node::Section(section)] = &doc.children[..] else {
            panic!("{doc:?}")
        };
        let kinds: Vec<_> = section.children.iter().map(|n| n.kind()).collect();
        assert_eq!(
            kinds,
            ["heading", "paragraph", "block_quote", "thematic_break"]
        );
        // The section spans its heading through its last child.
        assert_eq!(at(input, &doc.children[0]), input);
        assert_eq!(at(input, &section.children[0]), "# Title\n");
        let para = &section.children[1];
        assert_eq!(at(input, para), "Some *em* and **strong** with `code`.\n");
        let inline: Vec<_> = para.children().iter().map(|n| n.kind()).collect();
        assert_eq!(
            inline,
            [
                "text",
                "emphasis",
                "text",
                "strong",
                "text",
                "inline_code",
                "text"
            ]
        );
        assert_eq!(at(input, &para.children()[1]), "*em*");
    }

    #[test]
    fn yaml_and_toml_front_matter() {
        let doc = parse_ok("---\ntitle: Hello\ntags: [a, b]\nweight: 3\n---\n# Hi\n");
        assert_eq!(doc.metadata["title"], json!("Hello"));
        assert_eq!(doc.metadata["tags"], json!(["a", "b"]));
        assert_eq!(doc.metadata["weight"], json!(3));
        assert_eq!(doc.children.len(), 1);

        let doc = parse_ok("+++\ntitle = \"Plus\"\n+++\ntext\n");
        assert_eq!(doc.metadata["title"], json!("Plus"));
    }

    #[test]
    fn bad_front_matter_is_a_warning() {
        let (doc, diagnostics) = parse("t.md", "---\ntitle: [unclosed\n---\n# Hi\n");
        assert_eq!(doc.children.len(), 1);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Warning);
        assert!(
            diagnostics[0]
                .message
                .starts_with("invalid YAML front matter"),
            "{diagnostics:?}"
        );
        assert_eq!(diagnostics[0].span.unwrap().start, 0);

        let (_, diagnostics) = parse("t.md", "---\n- just\n- a list\n---\n");
        assert!(
            diagnostics[0].message.contains("must be a mapping"),
            "{diagnostics:?}"
        );
    }

    /// Sections as `title(id)[subsections]`, with `-` for no id.
    fn outline(nodes: &[Node]) -> String {
        nodes
            .iter()
            .filter_map(|n| match n {
                Node::Section(s) => {
                    let Some(Node::Heading(h)) = s.children.first() else {
                        panic!("a section starts with its heading: {s:?}")
                    };
                    assert_eq!(h.id, None, "the id belongs to the section");
                    let inner = outline(&s.children[1..]);
                    let inner = if inner.is_empty() {
                        inner
                    } else {
                        format!("[{inner}]")
                    };
                    Some(format!(
                        "{}({}){inner}",
                        plain(&h.children),
                        s.id.as_deref().unwrap_or("-")
                    ))
                }
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn plain(nodes: &[Node]) -> String {
        lsdocs_plugin_sdk::doctree::plain_text(nodes)
    }

    #[test]
    fn headings_open_nested_sections() {
        let input = "intro\n\n# A\n\na\n\n## B {#bee}\n\n#### D\n\n### C\n\n# E\n\n> ## Quoted\n";
        let doc = parse_ok(input);
        assert_eq!(doc.children[0].kind(), "paragraph");
        assert_eq!(outline(&doc.children), "A(-)[B(bee)[D(-) C(-)]] E(-)");
        // A heading in a block quote is not a section.
        let Node::Section(e) = &doc.children[2] else {
            panic!()
        };
        assert_eq!(e.children[1].children()[0].kind(), "heading");
        assert_eq!(
            at(input, &doc.children[1]),
            "# A\n\na\n\n## B {#bee}\n\n#### D\n\n### C\n"
        );
    }

    #[test]
    fn alerts_footnotes_definitions_and_math() {
        let input = "> [!WARNING]\n> Careful.\n\nSee[^n] $a+b$ and\n$$x^2$$\n\nTerm\n: Meaning\n\n[^n]: The note.\n";
        let doc = parse_ok(input);
        let kinds: Vec<_> = doc.descendants().map(|n| n.kind().into_owned()).collect();
        for kind in [
            "admonition",
            "footnote_reference",
            "math",
            "definition_list",
            "definition_term",
            "definition_description",
            "footnote_definition",
        ] {
            assert!(kinds.iter().any(|k| k == kind), "{kind} missing: {kinds:?}");
        }
        let Node::Admonition(alert) = &doc.children[0] else {
            panic!("{doc:?}")
        };
        assert_eq!(alert.kind, "warning");
        assert_eq!(plain(&alert.children), "Careful.");
        let maths: Vec<_> = doc
            .descendants()
            .filter_map(|n| match n {
                Node::Math(m) => Some((m.value.as_str(), m.display)),
                _ => None,
            })
            .collect();
        assert_eq!(maths, [("a+b", false), ("x^2", true)]);
        let label = doc.descendants().find_map(|n| match n {
            Node::FootnoteDefinition(f) => Some(f.label.as_str()),
            _ => None,
        });
        assert_eq!(label, Some("n"));
    }

    fn syntax() -> Syntax {
        serde_json::from_value(json!({
            "directives": [
                {"name": "versionadded", "required_arguments": 1,
                 "final_argument_whitespace": true,
                 "options": {"class": "value", "hidden": "flag"}, "content": "blocks"},
                {"name": "centered", "required_arguments": 1,
                 "final_argument_whitespace": true, "argument": "inline"},
                {"name": "code-block", "optional_arguments": 1, "content": "text"},
            ],
            "roles": [{"name": "kbd"}],
        }))
        .unwrap()
    }

    #[test]
    fn declared_directives_and_roles_become_syntax_nodes() {
        let input = "```{versionadded} 1.2 beta\n:class: x\n:hidden:\n\n*New* here.\n```\n\n\
                     ```{centered} Hello *world*\n```\n\n\
                     ```{code-block} rust\nfn main() {}\n```\n\n\
                     Press {kbd}`Ctrl+C` or `code`.\n";
        let (doc, diagnostics) = parse_with_syntax("t.md", input, &syntax());
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let value = serde_json::to_value(&doc.children).unwrap();
        assert_eq!(value[0]["name"], "versionadded");
        assert_eq!(
            directive_parts(&value[0]),
            json!({"argument": "1.2 beta", "options": {"class": "x", "hidden": true}})
        );
        // Content is parsed, with spans in the file.
        let Node::Directive(added) = &doc.children[0] else {
            panic!()
        };
        assert_eq!(at(input, &added.children[0]), "*New* here.");
        assert_eq!(at(input, &added.children[0].children()[0]), "*New*");
        assert_eq!(value[1]["name"], "centered");
        let Node::Directive(centered) = &doc.children[1] else {
            panic!()
        };
        let argument = &centered.children[0];
        assert_eq!(value[1]["children"][0]["kind"], "directive_argument");
        assert_eq!(at(input, argument), "Hello *world*");
        assert_eq!(at(input, &argument.children()[1]), "*world*");
        assert_eq!(
            directive_parts(&value[2]),
            json!({"argument": "rust", "content": "fn main() {}"})
        );
        let para = &doc.children[3];
        let kinds: Vec<_> = para.children().iter().map(|n| n.kind()).collect();
        assert_eq!(kinds, ["text", "role:kbd", "text", "inline_code", "text"]);
        assert_eq!(at(input, &para.children()[1]), "{kbd}`Ctrl+C`");
        assert_eq!(
            role_parts(&value[3]["children"][1]),
            json!({"name": "kbd", "text": "Ctrl+C"})
        );
        assert_eq!(plain_text_of(para), "Press Ctrl+C or code.");
    }

    /// A directive node's argument, options and content, as given.
    fn directive_parts(value: &Value) -> Value {
        let keys = ["argument", "options", "content"];
        Value::Object(
            keys.iter()
                .filter_map(|k| Some(((*k).to_owned(), value.get(*k)?.clone())))
                .collect(),
        )
    }

    /// A role node's name and text.
    fn role_parts(value: &Value) -> Value {
        json!({"name": value["name"], "text": value["text"]})
    }

    fn plain_text_of(node: &Node) -> String {
        lsdocs_plugin_sdk::doctree::plain_text(node.children())
    }

    #[test]
    fn directive_options_in_yaml_and_problems() {
        let input = "```{versionadded} 2\n---\nclass: big\nhidden: true\n---\nText.\n```\n";
        let (doc, diagnostics) = parse_with_syntax("t.md", input, &syntax());
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let value = serde_json::to_value(&doc.children[0]).unwrap();
        assert_eq!(value["options"], json!({"class": "big", "hidden": true}));
        assert_eq!(value["children"][0]["type"], "paragraph");
        let input = "```{versionadded}\n:nope: 1\n:hidden: yes\n```\n";
        let (_, diagnostics) = parse_with_syntax("t.md", input, &syntax());
        let messages: Vec<_> = diagnostics.iter().map(|d| d.message.as_str()).collect();
        assert_eq!(
            messages,
            [
                "directive \"versionadded\": 1 argument(s) required, 0 supplied",
                "directive \"versionadded\": unknown option: \"nope\"",
                "directive \"versionadded\": option \"hidden\" takes no value",
            ]
        );
        assert!(diagnostics.iter().all(|d| d.span.is_some()));
    }

    #[test]
    fn declared_domain_patterns_cover_the_domain() {
        let syntax: Syntax = serde_json::from_value(json!({"roles": [{"name": "py:*"}]})).unwrap();
        let input = "{py:func}`os.path.join` and {PY:Class}`A` and {cpp:func}`f`
";
        let (doc, diagnostics) = parse_with_syntax("t.md", input, &syntax);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let value = serde_json::to_value(doc.children[0].children()).unwrap();
        assert_eq!(value[0]["type"], "role");
        assert_eq!(
            role_parts(&value[0]),
            json!({"name": "py:func", "text": "os.path.join"})
        );
        assert_eq!(
            role_parts(&value[2]),
            json!({"name": "py:class", "text": "A"})
        );
        // Another domain is not covered: text and code.
        assert_eq!(value[4]["type"], "inline_code");
    }

    #[test]
    fn undeclared_directives_and_roles() {
        let input = "```{mermaid} arg\n:theme: dark\n\ngraph TD; A-->B\n```\n\n{kbd}`x`\n";
        let doc = parse_ok(input);
        let value = serde_json::to_value(&doc.children).unwrap();
        assert_eq!(value[0]["name"], "mermaid");
        assert_eq!(
            directive_parts(&value[0]),
            json!({"argument": "arg", "options": {"theme": "dark"}, "content": "graph TD; A-->B"})
        );
        let kinds: Vec<_> = doc.children[1]
            .children()
            .iter()
            .map(|n| n.kind())
            .collect();
        assert_eq!(kinds, ["text", "inline_code"]);
    }

    #[test]
    fn directives_nest_in_containers() {
        let input = "> ```{versionadded} 1\n> Inside **quote**.\n> ```\n";
        let (doc, diagnostics) = parse_with_syntax("t.md", input, &syntax());
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let quote = &doc.children[0];
        let Node::Directive(added) = &quote.children()[0] else {
            panic!("{doc:?}")
        };
        let strong = &added.children[0].children()[1];
        assert_eq!(at(input, strong), "**quote**");
    }

    #[test]
    fn code_blocks() {
        let doc = parse_ok("```rust title=\"x.rs\"\nfn main() {}\n```\n\n    indented\n");
        let Node::CodeBlock(fenced) = &doc.children[0] else {
            panic!()
        };
        assert_eq!(fenced.language.as_deref(), Some("rust"));
        assert_eq!(fenced.info.as_deref(), Some("title=\"x.rs\""));
        assert_eq!(fenced.value, "fn main() {}\n");
        let Node::CodeBlock(indented) = &doc.children[1] else {
            panic!()
        };
        assert_eq!(
            (indented.language.as_deref(), indented.value.as_str()),
            (None, "indented\n")
        );
    }

    #[test]
    fn lists_and_task_items() {
        let doc = parse_ok("3. three\n4. four\n\n- [x] done\n- [ ] todo\n");
        let Node::List(ordered) = &doc.children[0] else {
            panic!()
        };
        assert!(ordered.ordered);
        assert_eq!(ordered.start, Some(3));
        let Node::List(tasks) = &doc.children[1] else {
            panic!()
        };
        let checked: Vec<_> = tasks
            .children
            .iter()
            .map(|n| match n {
                Node::ListItem(i) => i.checked,
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(checked, [Some(true), Some(false)]);
    }

    #[test]
    fn tables() {
        let doc = parse_ok("| a | b |\n|:--|--:|\n| 1 | 2 |\n");
        let Node::Table(table) = &doc.children[0] else {
            panic!()
        };
        assert_eq!(table.align, [Align::Left, Align::Right]);
        let rows: Vec<bool> = table
            .children
            .iter()
            .map(|r| match r {
                Node::TableRow(r) => r.header,
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(rows, [true, false]);
        let Node::Text(a) = &table.children[0].children()[0].children()[0] else {
            panic!()
        };
        assert_eq!(a.value, "a");
    }

    #[test]
    fn links_images_html_and_breaks() {
        let doc = parse_ok(
            "[docs](guide.md \"Guide\") ![alt *text*](a.png)  \nnext <b>x</b>\n\n<div>\nblock\n</div>\n",
        );
        let para = doc.children[0].children();
        let Node::Link(link) = &para[0] else {
            panic!("{para:?}")
        };
        assert_eq!(
            (link.url.as_str(), link.title.as_deref()),
            ("guide.md", Some("Guide"))
        );
        let Node::Image(image) = &para[2] else {
            panic!("{para:?}")
        };
        assert_eq!(
            (image.url.as_str(), image.alt.as_str()),
            ("a.png", "alt text")
        );
        assert!(para.iter().any(|n| matches!(n, Node::LineBreak(_))));
        assert!(
            para.iter()
                .any(|n| matches!(n, Node::Raw(r) if r.value == "<b>"))
        );
        let Node::Raw(block) = &doc.children[1] else {
            panic!()
        };
        assert_eq!(block.value, "<div>\nblock\n</div>\n");
    }

    #[test]
    fn soft_breaks_merge_into_text() {
        let doc = parse_ok("one\ntwo\n");
        assert_eq!(
            doc.children[0].children(),
            [Node::Text(Text {
                span: Some(Span::new(0, 7)),
                value: "one\ntwo".into()
            })]
        );
    }

    #[test]
    fn myst_builds_in_eval_rst_and_admonitions() {
        let b = builtins();
        let names: Vec<&str> = b.directives.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "eval-rst",
                "attention",
                "caution",
                "danger",
                "error",
                "hint",
                "important",
                "note",
                "tip",
                "warning",
                "admonition"
            ]
        );
        assert_eq!(b.directives[0].content, ContentSyntax::Text);
        assert!(b.roles.is_empty());
    }
}
