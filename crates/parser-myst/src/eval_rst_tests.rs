//! `eval-rst` and fragments, with a stand-in reStructuredText parser.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::sync::{Arc, Mutex};

use lsdocs_plugin_sdk::doctree::{Document, Node, Paragraph, Span, Text};
use lsdocs_plugin_sdk::protocol::{
    Diagnostic, FragmentContext, InitializeParams, Origin, ParseParams, ParseResult, Severity,
};
use lsdocs_plugin_sdk::testing::{context, context_with_parsers};
use lsdocs_plugin_sdk::{Context, Parser as _, Plugin, PluginResult};

use crate::Myst;

/// The requests the stand-in parser got.
type Seen = Arc<Mutex<Vec<ParseParams>>>;

/// Parses `rst` into one paragraph holding the text (trimmed), spanning
/// it, with a warning on its first byte, as a real parser would finish a
/// fragment.
struct FakeRst(Seen);

impl lsdocs_plugin_sdk::Parser for FakeRst {
    fn extensions(&self) -> Vec<String> {
        vec!["rst".into()]
    }

    async fn parse(&self, params: ParseParams, _ctx: &Context) -> PluginResult<ParseResult> {
        self.0.lock().unwrap().push(params.clone());
        let len = u32::try_from(params.text.len()).unwrap();
        let mut document = Document::new(params.source.clone());
        document.children = vec![
            Paragraph {
                span: Some(Span::new(0, len)),
                children: vec![Node::Text(Text {
                    span: Some(Span::new(0, len)),
                    value: params.text.trim().to_owned(),
                })],
            }
            .into(),
        ];
        let result = ParseResult {
            document,
            diagnostics: vec![Diagnostic {
                severity: Severity::Warning,
                message: "from rst".into(),
                source: Some(params.source.clone()),
                span: Some(Span::new(0, 1)),
                code: None,
                ..Default::default()
            }],
            dependencies: vec!["inc.rst".into()],
        };
        Ok(lsdocs_plugin_sdk::fragment::finish(&params, result))
    }
}

fn myst() -> Plugin {
    crate::plugin()
}

/// Parses `text` as `page.md` with the stand-in as the host's rst parser.
async fn parse(text: &str, params: impl FnOnce(&mut ParseParams)) -> (ParseResult, Seen) {
    let seen = Seen::default();
    let fake = Plugin::new("fake-rst", "0").parser(FakeRst(seen.clone()));
    let plugin = myst();
    let setup = plugin.setup(&InitializeParams::default()).unwrap();
    let ctx = context_with_parsers(&plugin, &setup, vec![fake]);
    let mut request = ParseParams {
        source: "page.md".into(),
        text: text.into(),
        ..ParseParams::default()
    };
    params(&mut request);
    (Myst.parse(request, &ctx).await.unwrap(), seen)
}

fn paragraph(node: &Node) -> (&Paragraph, &Text) {
    let Node::Paragraph(p) = node else {
        panic!("not a paragraph: {node:?}")
    };
    let Node::Text(t) = &p.children[0] else {
        panic!("not text: {:?}", p.children[0])
    };
    (p, t)
}

#[tokio::test]
async fn eval_rst_content_is_parsed_by_the_host_in_place() {
    let input = "Before.\n\n```{eval-rst}\nSome *rst*.\n```\n\nAfter.\n";
    let (result, seen) = parse(input, |_| {}).await;
    let body = input.find("Some").unwrap();
    let body_end = body + "Some *rst*.".len();

    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].text, "Some *rst*.");
    assert_eq!(seen[0].source, "page.md");
    assert_eq!(
        seen[0].fragment.as_ref().unwrap().context,
        FragmentContext::Block
    );
    let offset = u32::try_from(body).unwrap();
    assert_eq!(
        seen[0].origin,
        Some(Origin {
            source: "page.md".into(),
            offset,
            ..Default::default()
        })
    );

    let children = &result.document.children;
    assert_eq!(children.len(), 3, "{children:?}");
    let (p, t) = paragraph(&children[1]);
    assert_eq!(t.value, "Some *rst*.");
    let end = u32::try_from(body_end).unwrap();
    assert_eq!(p.span, Some(Span::new(offset, end)));
    assert_eq!(&input[body..body_end], "Some *rst*.");
    // The rst parser's diagnostic, at its place in the file.
    assert_eq!(result.diagnostics.len(), 1, "{:?}", result.diagnostics);
    assert_eq!(result.diagnostics[0].source.as_deref(), Some("page.md"));
    assert_eq!(
        result.diagnostics[0].span,
        Some(Span::new(offset, offset + 1))
    );
    assert_eq!(result.dependencies, ["inc.rst"]);
}

#[tokio::test]
async fn crlf_content_is_sent_as_it_is_in_the_file() {
    let input = "```{eval-rst}\r\nOne\r\nTwo\r\n```\r\n";
    let (result, seen) = parse(input, |_| {}).await;
    let body = input.find("One").unwrap();
    assert_eq!(seen.lock().unwrap()[0].text, "One\r\nTwo");
    let (p, _) = paragraph(&result.document.children[0]);
    let start = u32::try_from(body).unwrap();
    assert_eq!(p.span, Some(Span::new(start, start + 8)));
}

#[tokio::test]
async fn content_that_is_not_a_slice_of_the_file_points_at_the_directive() {
    let input = "> ```{eval-rst}\n> Quoted.\n> ```\n";
    let (result, seen) = parse(input, |_| {}).await;
    let seen = seen.lock().unwrap();
    assert_eq!(seen[0].text, "Quoted.");
    assert_eq!(seen[0].origin, None);
    let Node::BlockQuote(quote) = &result.document.children[0] else {
        panic!("{:?}", result.document.children)
    };
    let directive = Some(Span::new(2, u32::try_from(input.len()).unwrap() - 1));
    let (p, t) = paragraph(&quote.children[0]);
    assert_eq!(t.value, "Quoted.");
    assert_eq!(p.span, directive);
    assert_eq!(t.span, directive);
    assert_eq!(result.diagnostics[0].span, directive);
}

#[tokio::test]
async fn without_a_host_the_placeholder_stays_with_a_warning() {
    let plugin = myst();
    let setup = plugin.setup(&InitializeParams::default()).unwrap();
    let ctx = context(&setup);
    let request = ParseParams {
        source: "page.md".into(),
        text: "```{eval-rst}\nText.\n```\n".into(),
        ..ParseParams::default()
    };
    let result = Myst.parse(request, &ctx).await.unwrap();
    let Node::Directive(directive) = &result.document.children[0] else {
        panic!("{:?}", result.document.children)
    };
    assert_eq!(directive.name, "eval-rst");
    assert_eq!(result.diagnostics.len(), 1);
    assert!(
        result.diagnostics[0]
            .message
            .starts_with("directive \"eval-rst\": cannot parse its content"),
        "{:?}",
        result.diagnostics
    );
}

#[tokio::test]
async fn arguments_are_a_problem() {
    let (result, _) = parse("```{eval-rst} nope\nText.\n```\n", |_| {}).await;
    let messages: Vec<&str> = result
        .diagnostics
        .iter()
        .map(|d| d.message.as_str())
        .collect();
    assert!(
        messages.contains(&"directive \"eval-rst\": no arguments permitted"),
        "{messages:?}"
    );
}

#[tokio::test]
async fn fragments_have_no_front_matter_and_inline_ones_unwrap() {
    let block = |p: &mut ParseParams| {
        p.fragment = Some(lsdocs_plugin_sdk::protocol::Fragment {
            context: FragmentContext::Block,
            ..Default::default()
        });
    };
    let (result, _) = parse("---\ntitle: x\n---\n\nText.\n", block).await;
    assert!(result.document.metadata.is_empty());
    assert!(result.document.children.len() > 1, "{:?}", result.document);

    let inline = |p: &mut ParseParams| {
        p.fragment = Some(lsdocs_plugin_sdk::protocol::Fragment {
            context: FragmentContext::Inline,
            ..Default::default()
        });
    };
    let (result, _) = parse("Some *text*.", inline).await;
    let kinds: Vec<String> = result
        .document
        .children
        .iter()
        .map(|n| n.kind().into_owned())
        .collect();
    assert_eq!(kinds, ["text", "emphasis", "text"]);
}
