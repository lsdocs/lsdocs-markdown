//! The dialect presets.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::time::{Duration, Instant};

use lsdocs_plugin_sdk::Parser as _;
use lsdocs_plugin_sdk::doctree::Node;
use lsdocs_plugin_sdk::protocol::{Fragment, ParseParams, Syntax};

use super::Preset;
use crate::{Myst, parse_text};

const DOXYGEN: Option<Preset> = Some(Preset::Doxygen);
const JSDOC: Option<Preset> = Some(Preset::Jsdoc);

fn nodes(input: &str, preset: Option<Preset>) -> Vec<Node> {
    let (document, diagnostics) = parse_text("t.md", input, &Syntax::default(), false, preset);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    document.children
}

/// `input` parsed, in short: `p[..]` a paragraph, `code(..)` inline code,
/// `block:lang(..)` a code block, `ol[..]`, `ul[..]` and `li[..]` lists.
fn read(input: &str, preset: Option<Preset>) -> String {
    show(&nodes(input, preset))
}

fn show(nodes: &[Node]) -> String {
    nodes.iter().map(show_one).collect()
}

fn show_one(node: &Node) -> String {
    let inner = || show(node.children());
    match node {
        Node::Text(t) => t.value.clone(),
        Node::Paragraph(_) => format!("p[{}]", inner()),
        Node::InlineCode(c) => format!("code({})", c.value),
        Node::Strong(_) => format!("strong({})", inner()),
        Node::Emphasis(_) => format!("em({})", inner()),
        Node::Math(m) if m.display => format!("display({})", m.value),
        Node::Math(m) => format!("math({})", m.value),
        Node::LineBreak(_) => "<br>".to_owned(),
        Node::CodeBlock(c) => {
            format!("block:{}({})", c.language.as_deref().unwrap_or(""), c.value)
        }
        Node::List(l) => format!("{}[{}]", if l.ordered { "ol" } else { "ul" }, inner()),
        Node::BlockQuote(_) => format!("quote[{}]", inner()),
        Node::ListItem(_) => format!("li[{}]", inner()),
        Node::Raw(r) => format!("raw({})", r.value.trim_end()),
        Node::Link(l) => format!("link({})", l.url),
        other => format!("{other:?}"),
    }
}

/// The text of `input` that each node of the first paragraph spans.
fn spans(input: &str, preset: Option<Preset>) -> Vec<String> {
    let nodes = nodes(input, preset);
    nodes[0]
        .children()
        .iter()
        .map(|n| {
            let span = n.span().unwrap();
            input[span.start as usize..span.end as usize].to_owned()
        })
        .collect()
}

#[test]
fn preset_names() {
    assert_eq!(Preset::named("doxygen"), DOXYGEN);
    assert_eq!(Preset::named("jsdoc"), JSDOC);
    assert_eq!(Preset::named("Doxygen"), None);
    assert_eq!(Preset::named("other"), None);
}

#[test]
fn doxygen_inline_commands() {
    for (command, shown) in [
        ("c", "code(foo)"),
        ("p", "code(foo)"),
        ("b", "strong(foo)"),
        ("e", "em(foo)"),
        ("em", "em(foo)"),
        ("a", "em(foo)"),
    ] {
        for mark in ['\\', '@'] {
            let input = format!("Use {mark}{command} foo, now.");
            assert_eq!(read(&input, DOXYGEN), format!("p[Use {shown}, now.]"));
        }
    }
    assert_eq!(
        read("Call \\c f(). (see \\c g) \\c *x*", DOXYGEN),
        "p[Call code(f()). (see code(g)) code(*x*)]"
    );
    assert_eq!(
        read("*see \\b this one*", DOXYGEN),
        "p[em(see strong(this) one)]"
    );
    assert_eq!(
        spans("Use \\c foo, now", DOXYGEN),
        ["Use ", "\\c foo", ", now"]
    );
}

#[test]
fn doxygen_math() {
    assert_eq!(
        read("So \\f$x^2 * y * z\\f$ and @f$a@f$.", DOXYGEN),
        "p[So math(x^2 * y * z) and math(a).]"
    );
    assert_eq!(read("text\\f(x\\f)", DOXYGEN), "p[textmath(x)]");
    assert_eq!(read("\\f[\n  y_1\n\\f]", DOXYGEN), "p[display(\n  y_1\n)]");
    assert_eq!(read("\\f$ x", DOXYGEN), read("\\f$ x", None));
}

#[test]
fn doxygen_line_break() {
    assert_eq!(
        read("one\\n two \\n three", DOXYGEN),
        "p[one<br> two <br> three]"
    );
    assert_eq!(read("one \\new two", DOXYGEN), "p[one \\new two]");
}

#[test]
fn doxygen_line_break_with_at() {
    assert_eq!(read("a @n b", DOXYGEN), "p[a <br> b]");
    assert_eq!(read("me@n.org", DOXYGEN), "p[me@n.org]");
}

#[test]
fn escapes_are_characters() {
    assert_eq!(
        read("a \\@ \\# \\% \\< \\:: \\-- \\--- \\\\ b", DOXYGEN),
        "p[a @ # % < :: -- --- \\ b]"
    );
}

#[test]
fn backslashes_in_text_stay() {
    for input in [
        "C:\\code\\bin and D:\\a b",
        "\\d+ or [a-z]\\w",
        "\\frac 1 2",
        "me@example.com and a@b c",
        "\\unknown word",
        "ends with \\c",
        "\\c",
    ] {
        assert_eq!(read(input, DOXYGEN), read(input, None), "{input}");
    }
}

#[test]
fn commands_in_code_stay() {
    assert_eq!(read("`\\c x`", DOXYGEN), "p[code(\\c x)]");
    assert_eq!(
        read("```c\n\\c x\n\\li y\n```", DOXYGEN),
        "block:c(\\c x\n\\li y\n)"
    );
}

#[test]
fn no_preset_reads_no_commands() {
    assert_eq!(read("Use \\c foo", None), "p[Use \\c foo]");
    assert_eq!(read("-# a\n-# b", None), "p[-# a\n-# b]");
    assert_eq!(read("{@code x}", None), "p[{@code x}]");
}

#[test]
fn doxygen_code_blocks() {
    for (open, language) in [
        ("\\code", ""),
        ("@code", ""),
        ("\\code{.py}", "py"),
        ("\\code{cpp}", "cpp"),
        ("\\verbatim", "text"),
    ] {
        let close = if open.contains("verbatim") {
            "\\endverbatim"
        } else {
            "@endcode"
        };
        assert_eq!(
            read(
                &format!("Before.\n{open}\nint *x;\n\n  \\param y\n{close}\nAfter."),
                DOXYGEN
            ),
            format!("p[Before.]block:{language}(int *x;\n\n  \\param y\n)p[After.]"),
        );
    }
    // On the lines of its commands.
    assert_eq!(read("\\code int x; \\endcode", DOXYGEN), "block:(int x;\n)");
    assert_eq!(
        read("\\code\na\n\\endcode Then.", DOXYGEN),
        "block:(a\n)p[Then.]"
    );
    // Unclosed.
    assert_eq!(read("\\code\na\n\nb", DOXYGEN), "block:(a\n\nb\n)");
    // Indented with its comment's text.
    assert_eq!(
        read("  \\code\n  a\n    b\n  \\endcode", DOXYGEN),
        "block:(a\n  b\n)"
    );
    assert_eq!(read("\\codes\n", DOXYGEN), "p[\\codes]");
}

#[test]
fn doxygen_code_at_any_indentation() {
    for (input, expected) in [
        (
            "Example:\n    @code\n    int x = 0;\n\n      @return kept\n    @endcode\nAfter.",
            "p[Example:]block:(int x = 0;\n\n  @return kept\n)p[After.]",
        ),
        (
            "Example:\n\n        \\code\n        x\n        \\endcode",
            "p[Example:]block:(x\n)",
        ),
        (
            "\\li one\n     \\code\n     x\n     \\endcode",
            "ul[li[one]]block:(x\n)",
        ),
        (
            "- one\n\n      \\verbatim\n      x\n      \\endverbatim\n- two",
            "ul[li[p[one]block:text(x\n)]li[p[two]]]",
        ),
        // Other indented text still goes on with the paragraph.
        ("One\n    two\n    \\codes", "p[One\ntwo\n\\codes]"),
    ] {
        assert_eq!(read(input, DOXYGEN), expected, "{input}");
    }
}

#[test]
fn doxygen_code_in_numbered_items() {
    for indent in ["  ", "   "] {
        let input = format!("-# \\code\n{indent}x\n{indent}  y\n{indent}\\endcode\n-# b");
        assert_eq!(
            read(&input, DOXYGEN),
            "ol[li[block:(x\n  y\n)]li[b]]",
            "{input}"
        );
    }
}

#[test]
fn doxygen_numbered_lists() {
    assert_eq!(
        read("Do:\n-# a\n-# *b*", DOXYGEN),
        "p[Do:]ol[li[a]li[em(b)]]"
    );
    assert_eq!(
        read("-# a\n  -# in a\n  -# more\n-# b\n   second line", DOXYGEN),
        "ol[li[aol[li[in a]li[more]]]li[b\nsecond line]]"
    );
    assert_eq!(read("-# a\n\nAfter.", DOXYGEN), "ol[li[a]]p[After.]");
    assert_eq!(
        read("-# a\n\n   more\n-# b", DOXYGEN),
        "ol[li[p[a]p[more]]li[p[b]]]"
    );
    assert_eq!(read("-#a", DOXYGEN), "p[-#a]");
    // In a Markdown list, and beside one.
    assert_eq!(
        read("- x\n  -# a\n  -# b\n- y\n-# c", DOXYGEN),
        "ul[li[xol[li[a]li[b]]]li[y]]ol[li[c]]"
    );
    assert_eq!(
        read("> -# a\n> -# b\n\nAfter.", DOXYGEN),
        "quote[ol[li[a]li[b]]]p[After.]"
    );
}

#[test]
fn doxygen_li() {
    for command in ["\\li", "@li", "\\arg"] {
        assert_eq!(
            read(
                &format!("Has:\n{command} a\nstill a\n{command} *b*\n\nAfter."),
                DOXYGEN
            ),
            "p[Has:]ul[li[a\nstill a]li[em(b)]]p[After.]"
        );
    }
    assert_eq!(read("\\list a", DOXYGEN), "p[\\list a]");
    // One beside a Markdown list.
    assert_eq!(read("- x\n\\li y", DOXYGEN), "ul[li[x]]ul[li[y]]");
    assert_eq!(read("- x\n  \\li y", DOXYGEN), "ul[li[xul[li[y]]]]");
    assert_eq!(
        read("- x\n  \\li y\n\\li z", DOXYGEN),
        "ul[li[xul[li[y]]]]ul[li[z]]"
    );
}

#[test]
fn jsdoc_inline_tags() {
    assert_eq!(
        read("Is {@code a{b}c *d*}.", JSDOC),
        "p[Is code(a{b}c *d*).]"
    );
    assert_eq!(read("Is {@literal *x* `y`}.", JSDOC), "p[Is *x* `y`.]");
    assert_eq!(read("Is {@label STRING}here.", JSDOC), "p[Is here.]");
    for input in [
        "{@other x}",
        "{@code x",
        "{@code}",
        "{@codes x}",
        "{code x}",
    ] {
        assert_eq!(read(input, JSDOC), read(input, None), "{input}");
    }
    assert_eq!(spans("a {@code b} c", JSDOC), ["a ", "{@code b}", " c"]);
}

#[test]
fn jsdoc_reads_no_doxygen() {
    for input in ["\\c x", "@c x", "-# a", "\\li a", "\\code\nx\n\\endcode"] {
        assert_eq!(read(input, JSDOC), read(input, None), "{input}");
    }
}

#[test]
fn spans_of_blocks() {
    let text = |input: &str| -> Vec<String> {
        nodes(input, DOXYGEN)
            .iter()
            .map(|n| {
                let span = n.span().unwrap();
                input[span.start as usize..span.end as usize].to_owned()
            })
            .collect()
    };
    assert_eq!(
        text("A.\n\\code\nx\n\\endcode Then\nmore.\n\n-# a\n-# b\n"),
        [
            "A.\n",
            "\\code\nx\n\\endcode",
            "Then\nmore.\n",
            "-# a\n-# b\n"
        ]
    );
}

#[tokio::test]
async fn preset_from_the_request() {
    let setup = crate::plugin().setup(&Default::default()).unwrap();
    let ctx = lsdocs_plugin_sdk::testing::context(&setup);
    for (preset, shown) in [
        (Some("jsdoc"), "p[Use code(x).]"),
        (Some("other"), "p[Use {@code x}.]"),
        (None, "p[Use {@code x}.]"),
    ] {
        let request = ParseParams {
            source: "t.md".into(),
            text: "Use {@code x}.".into(),
            fragment: Some(Fragment {
                dialect_preset: preset.map(Into::into),
                ..Default::default()
            }),
            ..Default::default()
        };
        let result = Myst.parse(request, &ctx).await.unwrap();
        assert_eq!(show(&result.document.children), shown);
    }
}

#[test]
fn markdown_works_in_both() {
    let input = "# T\n\n- a\n- b\n\n**x** $y$ `z` {ref}`w`\n\n```{note}\nx\n```\n";
    for preset in [DOXYGEN, JSDOC] {
        assert_eq!(nodes(input, preset), nodes(input, None));
    }
}

/// Every short mix of these pieces parses, and keeps its spans inside the
/// text.
#[test]
fn any_mix_parses() {
    let pieces = [
        "\\code",
        "\\endcode",
        "-# ",
        "\\li ",
        "- ",
        "> ",
        "  ",
        "\n",
        "\n\n",
        "\u{e9} ",
        "\\f$",
        "\\c ",
        "{@code ",
        "}",
    ];
    fn check(nodes: &[Node], len: usize, input: &str) {
        for node in nodes {
            if let Some(span) = node.span() {
                assert!(
                    span.start <= span.end && span.end as usize <= len,
                    "{input:?}"
                );
                assert!(
                    input.get(span.start as usize..span.end as usize).is_some(),
                    "{input:?}"
                );
            }
            check(node.children(), len, input);
        }
    }
    let n = pieces.len();
    for i in 0..n.pow(3) {
        let input: String = (0..3).map(|k| pieces[i / n.pow(k) % n]).collect::<String>() + "x";
        for preset in [DOXYGEN, JSDOC] {
            check(&nodes(&input, preset), input.len(), &input);
        }
    }
}

#[test]
fn unclosed_openers_are_linear() {
    for (opener, preset) in [
        ("\\f$ ", DOXYGEN),
        ("\\f[ ", DOXYGEN),
        ("\\code\n", DOXYGEN),
        ("\\code x\n\n", DOXYGEN),
        ("\\li a\n", DOXYGEN),
        ("-# a\n", DOXYGEN),
        ("{@code ", JSDOC),
    ] {
        let mut input = opener.repeat(10_000);
        input.push('}');
        let start = Instant::now();
        let _ = nodes(&input, preset);
        let took = start.elapsed();
        assert!(took < Duration::from_secs(4), "{opener:?}: {took:?}");
    }
}

/// [`read`] with sections in short too, as `#id{h2[..]..}`, and labels, as
/// `label(name)`, with the title of what the label names, if any.
fn outline(input: &str) -> String {
    sections(&nodes(input, DOXYGEN))
}

fn sections(nodes: &[Node]) -> String {
    nodes
        .iter()
        .map(|node| match node {
            Node::Section(s) => {
                let id = s.id.as_deref().unwrap_or_default();
                format!("#{id}{{{}}}", sections(&s.children))
            }
            Node::Heading(h) => format!("h{}[{}]", h.level, show(&h.children)),
            Node::Paragraph(p) => format!("p[{}]", sections(&p.children)),
            other => label(other),
        })
        .collect()
}

fn label(node: &Node) -> String {
    match node {
        Node::ObjectTarget(t) => {
            assert_eq!((t.domain.as_str(), t.kind.as_str()), ("std", "label"));
            assert_eq!(t.id, t.name);
            match &t.display {
                Some(title) => format!("label({}: {title})", t.name),
                None => format!("label({})", t.name),
            }
        }
        other => show_one(other),
    }
}

#[test]
fn doxygen_sections() {
    assert_eq!(
        outline("Text.\n\\section use How to \\c use it\nMore.\n@subsection a-b Two\n"),
        "p[Text.]#use{h1[How to code(use) it]label(use: How to use it)\
         p[More.]#a-b{h2[Two]label(a-b: Two)}}"
    );
    assert_eq!(
        outline("\\subsubsection c Three\n\n   \\paragraph d Four  \n"),
        "#c{h3[Three]label(c: Three)#d{h4[Four]label(d: Four)}}"
    );
    // Without a title, its name is.
    assert_eq!(outline("\\section use\n"), "#use{h1[use]label(use: use)}");
    // It ends a list.
    assert_eq!(
        outline("- a\n\\section b B\n"),
        "ul[li[a]]#b{h1[B]label(b: B)}"
    );
    // No sections: no name, a longer command, code, another dialect.
    for text in ["\\section", "\\sections a b", "a \\section b C"] {
        assert_eq!(read(text, DOXYGEN), format!("p[{text}]"));
    }
    assert_eq!(
        read("```\n\\section a B\n```\n", DOXYGEN),
        "block:(\\section a B\n)"
    );
    assert_eq!(read("@section a B", JSDOC), "p[@section a B]");
}

#[test]
fn doxygen_section_spans() {
    let input = "One.\n\n\\section use How \\c so\n";
    let nodes = nodes(input, DOXYGEN);
    let Node::Section(section) = &nodes[1] else {
        panic!("{nodes:?}");
    };
    let text = |node: &Node| {
        let span = node.span().unwrap();
        input[span.start as usize..span.end as usize].trim_end()
    };
    let [heading, label] = section.children.as_slice() else {
        panic!("{section:?}");
    };
    assert_eq!(text(heading), "\\section use How \\c so");
    assert_eq!(text(label), "\\section use How \\c so");
    let title: Vec<&str> = heading.children().iter().map(text).collect();
    assert_eq!(title, ["How", "\\c so"]);
}

#[test]
fn doxygen_anchors() {
    // On a line of its own, it names what follows.
    assert_eq!(outline("\\anchor here\nText.\n"), "label(here)p[Text.]");
    assert_eq!(
        outline("@anchor here\n# Title\n"),
        "#here{h1[Title]label(here: Title)}"
    );
    assert_eq!(
        outline("Text \\anchor here and on.\n"),
        "p[Text label(here) and on.]"
    );
    assert_eq!(
        outline("Text\n\\anchor here\nand on.\n"),
        "p[Text\nlabel(here)\nand on.]"
    );
    // The same name wherever it is.
    assert_eq!(outline("\\anchor here.\nText.\n"), "label(here)p[Text.]");
    assert_eq!(outline("Text \\anchor here.\n"), "p[Text label(here).]");
    assert_eq!(outline("Text \\anchor\n"), "p[Text \\anchor]");
    assert_eq!(outline("`\\anchor a`"), "p[code(\\anchor a)]");
}

/// [`read`] with images in short too: `img(url alt? title? WxH?)`, and
/// figures, as `fig#id[..]` with `cap[..]`.
fn images(input: &str) -> String {
    fn one(node: &Node) -> String {
        let inner = || node.children().iter().map(one).collect::<String>();
        match node {
            Node::Figure(f) => format!(
                "fig{}[{}]",
                f.id.as_ref().map_or(String::new(), |id| format!("#{id}")),
                inner()
            ),
            Node::Caption(_) => format!("cap[{}]", inner()),
            Node::Paragraph(_) => format!("p[{}]", inner()),
            Node::Image(i) => {
                let parts = [
                    Some(i.url.clone()),
                    Some(i.alt.clone()).filter(|a| !a.is_empty()),
                    i.title.as_ref().map(|t| format!("title={t}")),
                    i.width.as_ref().map(|w| format!("w={w}")),
                    i.height.as_ref().map(|h| format!("h={h}")),
                ];
                format!(
                    "img({})",
                    parts.into_iter().flatten().collect::<Vec<_>>().join(" ")
                )
            }
            other => show_one(other),
        }
    }
    nodes(input, DOXYGEN).iter().map(one).collect()
}

#[test]
fn doxygen_images() {
    assert_eq!(images("\\image html a.png"), "fig[img(a.png)]");
    assert_eq!(
        images("One.\n@image html img/a.png \"How \\c it works\" width=400 height=50%\nTwo."),
        "p[One.]fig[img(img/a.png w=400px h=50%)cap[How code(it) works]]p[Two.]"
    );
    assert_eq!(
        images("\\image{anchor:flow} html \"my flow.png\" width=10cm"),
        "fig#flow[img(my%20flow.png w=10cm)]"
    );
    // Absolute ones, and those on other sites.
    assert_eq!(
        images("\\image html \"C:\\my docs\\a#1.png\""),
        "fig[img(C:/my%20docs/a%231.png)]"
    );
    assert_eq!(images("\\image html /srv/a.png"), "fig[img(/srv/a.png)]");
    assert_eq!(
        images("\\image html https://x.org/a.png?b#c"),
        "fig[img(https://x.org/a.png?b#c)]"
    );
}

#[test]
fn doxygen_images_in_a_line() {
    assert_eq!(
        images("The \\image{inline} html a.png \"An a\" height=1em button.\n"),
        "p[The img(a.png An a title=An a h=1em) button.]"
    );
    assert_eq!(images("\\image{inline} html a.png"), "p[img(a.png)]");
    // The sentence's punctuation is not the file's, nor the size's.
    assert_eq!(
        images(
            "(\\image{inline} html a.png) and \\image{inline} html a.png, or \\image{inline} html a.png."
        ),
        "p[(img(a.png)) and img(a.png), or img(a.png).]"
    );
    assert_eq!(
        images("See \\image{inline} html a.png \"A\" width=10px."),
        "p[See img(a.png A title=A w=10px).]"
    );
    // Its anchor is a label.
    let anchored = nodes("\\image{inline, anchor:zz} html a.png", DOXYGEN);
    let [Node::ObjectTarget(label), Node::Image(_)] = anchored[0].children() else {
        panic!("{anchored:?}");
    };
    assert_eq!(label.name, "zz");
}

#[test]
fn doxygen_images_of_other_formats() {
    assert_eq!(
        images("\\image html a.png\n\\image latex a.eps \"A\" width=\\textwidth\nText."),
        "fig[img(a.png)]p[Text.]"
    );
    assert_eq!(images("A\\image{inline} b"), "p[A\\image{inline} b]");
    assert_eq!(images("An \\image{inline} rtf a.png x"), "p[An  x]");
    // No image: text.
    for text in [
        "\\image",
        "\\image html",
        "\\images html a.png",
        "\\image a.png",
    ] {
        assert_eq!(images(text), format!("p[{text}]"));
    }
    assert_eq!(
        images("\\image html a.png Not quoted"),
        "p[\\image html a.png Not quoted]"
    );
    assert_eq!(read("@image html a.png", JSDOC), "p[@image html a.png]");
}

#[test]
fn doxygen_image_spans() {
    let input = "One.\n\n  \\image html a.png \"The \\b cap\"\n";
    let nodes = nodes(input, DOXYGEN);
    let of = |node: &Node| {
        let span = node.span().unwrap();
        input[span.start as usize..span.end as usize].trim_end()
    };
    assert_eq!(of(&nodes[1]), "\\image html a.png \"The \\b cap\"");
    let [image, caption] = nodes[1].children() else {
        panic!("{nodes:?}");
    };
    assert_eq!(of(image), "\\image html a.png \"The \\b cap\"");
    assert_eq!(of(caption), "The \\b cap");
    assert_eq!(of(&caption.children()[1]), "\\b cap");
}

/// Options that are never closed do not take the rest of the text each.
#[test]
fn many_unclosed_doxygen_images_are_fast() {
    let plain = "\\imagf{".repeat(1500);
    let images = "\\image{".repeat(1500);
    let time = |input: &str| {
        let from = Instant::now();
        read(input, DOXYGEN);
        from.elapsed()
    };
    let (plain, images) = (time(&plain), time(&images));
    assert!(
        images < plain * 2 + Duration::from_millis(100),
        "{images:?}, {plain:?}"
    );
}

#[test]
fn doxygen_tags_that_are_not_html_are_text() {
    let same = |input: &str| assert_eq!(read(input, DOXYGEN), format!("p[{input}]"));
    same("See Vec<bool>.");
    same("A Vec<Vec<int>>, a Map<Key, Vec<Item>> or a </T>.");
    same("The path is <root>/<file name=\"x\">.");
    // Names of HTML's tags are in one case.
    same("A Vec<Object>, Vec<Data> or Vec<Time>.");
    // Markup around them is read.
    assert_eq!(
        read("**Vec<bool>** and `Vec<bool>`, *a<T>*", DOXYGEN),
        "p[strong(Vec<bool>) and code(Vec<bool>), em(a<T>)]"
    );
    assert_eq!(read("Vec<bool>", None), "p[Vecraw(<bool>)]");
    assert_eq!(read("Vec<bool>", JSDOC), "p[Vecraw(<bool>)]");
}

#[test]
fn doxygen_reads_html_tags() {
    assert_eq!(
        read("a<br>b <B>c</B> <a href=\"x\">d</a><!-- e -->", DOXYGEN),
        "p[araw(<br>)b raw(<B>)craw(</B>) raw(<a href=\"x\">)draw(</a>)raw(<!-- e -->)]"
    );
    assert_eq!(
        read("H<sub>2</sub>O<h1 >", DOXYGEN),
        "p[Hraw(<sub>)2raw(</sub>)Oraw(<h1 >)]"
    );
    // XML documentation comments.
    assert_eq!(
        read("A <c>b</c> <see cref=\"b\"/>", DOXYGEN),
        "p[A raw(<c>)braw(</c>) raw(<see cref=\"b\"/>)]"
    );
    assert_eq!(
        read(
            "One.\n<table>\n<tr><td>a</td></tr>\n</table>\n\nTwo.",
            DOXYGEN
        ),
        "p[One.]raw(<table>\n<tr><td>a</td></tr>\n</table>)p[Two.]"
    );
    assert_eq!(read("<span>\na *b*", DOXYGEN), "raw(<span>\na *b*)");
}

#[test]
fn doxygen_line_of_a_tag_that_is_not_html() {
    assert_eq!(
        read("<T>\nis *any* type.", DOXYGEN),
        "p[<T>\nis em(any) type.]"
    );
    assert_eq!(read("</Item>", DOXYGEN), "p[</Item>]");
    assert_eq!(read("<T>", None), "raw(<T>)");
}

#[test]
fn doxygen_qualified_types_are_not_links() {
    assert_eq!(
        read("A Vec<std::string>, <geo::Id&>.", DOXYGEN),
        "p[A Vec<std::string>, <geo::Id&>.]"
    );
    assert_eq!(
        read("<https://x.org/a::b> <mailto:a@b.org>", DOXYGEN),
        "p[link(https://x.org/a::b) link(mailto:a@b.org)]"
    );
    assert_eq!(read("<std::string>", None), "p[link(std::string)]");
}

#[test]
fn doxygen_type_named_like_a_block_tag_stays_in_its_paragraph() {
    assert_eq!(read("Takes a\n<Title>", DOXYGEN), "p[Takes a\n<Title>]");
    assert_eq!(
        read("**bold\n<Option> more**", DOXYGEN),
        "p[strong(bold\n<Option> more)]"
    );
    assert_eq!(
        read("> quote\n<Option> lazy", DOXYGEN),
        "quote[p[quote\n<Option> lazy]]"
    );
    assert_eq!(read("a\n<Option", DOXYGEN), "p[a\n<Option]");
    assert_eq!(read("One.\n<table>", DOXYGEN), "p[One.]raw(<table>)");
}
