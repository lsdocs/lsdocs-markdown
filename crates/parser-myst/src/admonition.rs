//! The admonition directives: docutils' own, as the reStructuredText parser
//! has them.

use std::sync::LazyLock;

use lsdocs_plugin_sdk::protocol::{
    ArgumentSyntax, ContentSyntax, DirectiveSyntax, OptionSpec, OptionSyntax,
};

/// The one whose argument is its title.
pub(crate) const TITLED: &str = "admonition";

/// Each directive and its description.
const DIRECTIVES: [(&str, &str); 10] = [
    (
        "attention",
        "An attention admonition: a notice that asks the reader to take care.",
    ),
    (
        "caution",
        "A caution admonition: warns the reader to proceed carefully.",
    ),
    ("danger", "A danger admonition: warns of a serious risk."),
    (
        "error",
        "An error admonition: describes something that went wrong.",
    ),
    ("hint", "A hint admonition: a helpful suggestion."),
    (
        "important",
        "An important admonition: information the reader should not miss.",
    ),
    ("note", "A note: an admonition set apart from the text."),
    ("tip", "A tip admonition: a useful piece of advice."),
    (
        "warning",
        "A warning admonition: alerts the reader to a possible problem.",
    ),
    (
        TITLED,
        "An admonition with a title of your choice.\n\n\
         The argument is the title; the content is the body.",
    ),
];

static SYNTAX: LazyLock<Vec<DirectiveSyntax>> = LazyLock::new(|| {
    DIRECTIVES
        .iter()
        .map(|&(name, description)| declaration(name, description))
        .collect()
});

/// The admonition directives' declarations.
pub(crate) fn syntax() -> &'static [DirectiveSyntax] {
    &SYNTAX
}

fn declaration(name: &str, description: &str) -> DirectiveSyntax {
    let titled = name == TITLED;
    let class = if titled {
        "Classes to add to the element. The first is the admonition's kind: `tip` looks like a tip."
    } else {
        "Classes to add to the element."
    };
    let options = [
        ("class", class),
        ("name", "A name to link to the element by."),
        (
            "collapsible",
            "Lets the reader fold the admonition: `open` starts open, \
             `closed` (or any other value, or none) closed.",
        ),
    ];
    DirectiveSyntax {
        name: name.into(),
        required_arguments: u32::from(titled),
        // Text on the opening line of the others is content.
        optional_arguments: u32::from(!titled),
        final_argument_whitespace: true,
        argument: ArgumentSyntax::Inline,
        options: options
            .into_iter()
            .map(|(option, description)| {
                let spec = OptionSpec {
                    kind: OptionSyntax::Value,
                    description: Some(description.into()),
                };
                (option.into(), spec)
            })
            .collect(),
        content: ContentSyntax::Blocks,
        description: Some(description.into()),
    }
}

/// The kind the option `class` gives an `admonition`: its first class,
/// in lower case, with anything but letters and digits as `-`
/// (`Reading_List` is `reading-list`, as in reStructuredText; docutils also
/// drops accents and leading digits).
pub(crate) fn kind(class: &str) -> Option<String> {
    let first = class.split_whitespace().next()?.to_lowercase();
    let kind: Vec<&str> = first
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect();
    (!kind.is_empty()).then(|| kind.join("-"))
}
