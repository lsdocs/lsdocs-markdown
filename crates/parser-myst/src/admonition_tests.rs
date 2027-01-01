//! The admonition directives.

#![allow(clippy::unwrap_used, clippy::panic)]

use lsdocs_plugin_sdk::doctree::{Admonition, Collapsible, Node, Span, plain_text};
use lsdocs_plugin_sdk::protocol::{Diagnostic, DirectiveSyntax, Syntax};

use crate::{parse, parse_with_syntax};

const NAMES: [&str; 9] = [
    "attention",
    "caution",
    "danger",
    "error",
    "hint",
    "important",
    "note",
    "tip",
    "warning",
];

fn nodes(input: &str) -> (Vec<Node>, Vec<Diagnostic>) {
    let (doc, diagnostics) = parse("t.md", input);
    (doc.children, diagnostics)
}

/// The admonition `input` starts with, which parses without a problem.
fn admonition(input: &str) -> Admonition {
    let (nodes, diagnostics) = nodes(input);
    assert!(diagnostics.is_empty(), "{input}: {diagnostics:?}");
    let Node::Admonition(a) = &nodes[0] else {
        panic!("{input}: {nodes:?}")
    };
    a.clone()
}

#[test]
fn admonition_directives() {
    for name in NAMES {
        for (open, close) in [("```", "```"), (":::", ":::"), ("~~~~", "~~~~")] {
            let input = format!("{open}{{{name}}}\nSee [x][r].\n\n- item\n{close}\n\n[r]: /u\n");
            let a = admonition(&input);
            assert_eq!((a.kind.as_str(), &a.title), (name, &None));
            assert_eq!(a.collapsible, None);
            let kinds: Vec<_> = a.children.iter().map(Node::kind).collect();
            assert_eq!(kinds, ["paragraph", "list"]);
            let Node::Link(link) = &a.children[0].children()[1] else {
                panic!("{a:?}")
            };
            assert_eq!(link.url, "/u");
        }
    }
    let a = admonition(":::{admonition} Mind the *gap*\nText.\n:::\n");
    assert_eq!(a.kind, "admonition");
    assert_eq!(a.title.as_deref(), Some("Mind the gap"));
    assert_eq!(plain_text(&a.children), "Text.");
}

#[test]
fn admonitions_nest() {
    let a = admonition("::::{note}\nOuter.\n\n:::{tip}\nInner.\n:::\n::::\n");
    let Node::Admonition(inner) = &a.children[1] else {
        panic!("{a:?}")
    };
    assert_eq!(inner.kind, "tip");
}

/// As in MyST and reStructuredText, text on the opening line is content.
#[test]
fn text_on_the_opening_line_is_content() {
    let input = ":::{note} Careful *here*.\n:class: x\n\nMore.\n:::\n";
    let a = admonition(input);
    assert_eq!(a.title, None);
    let kinds: Vec<_> = a.children.iter().map(Node::kind).collect();
    assert_eq!(kinds, ["paragraph", "paragraph"]);
    let Some(Span { start, end, .. }) = a.children[0].span() else {
        panic!("{a:?}")
    };
    assert_eq!(&input[start as usize..end as usize], "Careful *here*.");
    assert_eq!(plain_text(a.children[1].children()), "More.");
    assert_eq!(admonition("```{tip} Short.\n```\n").children.len(), 1);
}

/// The line after the opening one goes on with its paragraph.
#[test]
fn the_opening_line_runs_on() {
    for (text, expected) in [
        ("One\n*two*.\n\nThree.", vec!["One\ntwo.", "Three."]),
        ("One\n:class: x\n\nTwo.", vec!["One", "Two."]),
        ("One\n\nTwo.", vec!["One", "Two."]),
        ("One\n- Two.", vec!["One", "Two."]),
    ] {
        let input = format!("```{{note}} {text}\n```\n");
        let a = admonition(&input);
        let texts: Vec<_> = a
            .children
            .iter()
            .map(|n| plain_text(n.children()))
            .collect();
        assert_eq!(texts, expected, "{input}");
    }
    let input = "> :::{tip} One\n> two.\n> :::\n";
    let (nodes, _) = nodes(input);
    let Node::Admonition(a) = &nodes[0].children()[0] else {
        panic!("{nodes:?}")
    };
    let span = a.children[0].span().unwrap();
    assert_eq!(
        &input[span.start as usize..span.end as usize],
        "One\n> two."
    );
}

#[test]
fn a_title_keeps_its_math_and_code() {
    let a = admonition("```{admonition} E $a^2$ and `x`\nText.\n```\n");
    assert_eq!(a.title.as_deref(), Some("E a^2 and x"));
}

#[test]
fn admonition_needs_a_title() {
    let (nodes, diagnostics) = nodes("```{admonition}\nText.\n```\n");
    let messages: Vec<_> = diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        messages,
        ["directive \"admonition\": 1 argument(s) required, 0 supplied"]
    );
    assert!(matches!(&nodes[0], Node::Admonition(a) if a.title.is_none()));
}

#[test]
fn collapsible_admonitions() {
    for (option, expected) in [
        (":collapsible: open\n", Some(Collapsible::Open)),
        (":collapsible:  OPEN \n", Some(Collapsible::Open)),
        ("---\ncollapsible: open\n---\n", Some(Collapsible::Open)),
        (":collapsible: closed\n", Some(Collapsible::Closed)),
        (":collapsible: false\n", Some(Collapsible::Closed)),
        (":collapsible:\n", Some(Collapsible::Closed)),
        (":class: x\n", None),
    ] {
        for directive in ["{note}", "{admonition} Mine"] {
            let a = admonition(&format!("```{directive}\n{option}\nText.\n```\n"));
            assert_eq!(a.collapsible, expected, "{directive} {option:?}");
        }
    }
}

#[test]
fn an_admonitions_class_is_its_kind() {
    for (directive, kind) in [
        ("{admonition} Mine\n:class: tip extra", "tip"),
        ("{admonition} Mine\n:class: Reading_List", "reading-list"),
        ("{admonition} Mine\n:class:", "admonition"),
        ("{admonition} Mine", "admonition"),
        ("{admonition} Tip", "admonition"),
        ("{admonition} Mine\n---\nclass: [tip, extra]\n---", "tip"),
        ("{note}\n:class: tip", "note"),
    ] {
        let a = admonition(&format!("```{directive}\n\nText.\n```\n"));
        assert_eq!(a.kind, kind, "{directive}");
    }
}

#[test]
fn a_name_is_a_label() {
    let (nodes, diagnostics) = nodes("```{note}\n:name: my note\n\nText.\n```\n\n# Title\n");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let Node::ObjectTarget(t) = &nodes[0] else {
        panic!("{nodes:?}")
    };
    assert_eq!(
        (t.id.as_str(), t.name.as_str(), t.kind.as_str()),
        ("my-note", "my note", "label")
    );
    assert!(matches!(nodes[1], Node::Admonition(_)));
}

#[test]
fn unknown_options_are_reported() {
    let (_, diagnostics) = nodes("```{note}\n:nope: 1\n\nText.\n```\n");
    assert_eq!(
        diagnostics[0].message,
        "directive \"note\": unknown option: \"nope\""
    );
}

#[test]
fn an_overridden_admonition_stays_a_directive() {
    let syntax = Syntax {
        directives: vec![DirectiveSyntax {
            name: "note".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let (doc, _) = parse_with_syntax("t.md", "```{note}\n```\n\n```{tip}\nA.\n```\n", &syntax);
    assert!(matches!(&doc.children[0], Node::Directive(d) if d.name == "note"));
    assert!(matches!(&doc.children[1], Node::Admonition(_)));
}

#[test]
fn alerts_are_as_before() {
    let a = admonition("> [!NOTE]\n> Text.\n");
    assert_eq!(
        (a.kind.as_str(), a.title, a.collapsible),
        ("note", None, None)
    );
}
