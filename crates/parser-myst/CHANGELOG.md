# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0](https://github.com/lsdocs/lsdocs-markdown/releases/tag/lsdocs-parser-myst/v0.1.0) - 2027-01-01

### Added

- admonition directives ([#51](https://github.com/lsdocs/lsdocs-markdown/pull/51))
- read Doxygen's \image ([#43](https://github.com/lsdocs/lsdocs-markdown/pull/43))
- *(parser-myst)* read Doxygen's sections and anchors ([#42](https://github.com/lsdocs/lsdocs-markdown/pull/42))
- presets for Doxygen's and JSDoc's markup ([#38](https://github.com/lsdocs/lsdocs-markdown/pull/38))
- *(parser-myst)* descriptions for the built-in directives and roles ([#32](https://github.com/lsdocs/lsdocs-markdown/pull/32))
- [**breaking**] explicit labels become ObjectTarget nodes ([#21](https://github.com/lsdocs/lsdocs-markdown/pull/21))
- *(parser-myst)* eval-rst through host/parse, fragment requests ([#19](https://github.com/lsdocs/lsdocs-markdown/pull/19))
- *(parser-myst)* parse with markdown-it ([#15](https://github.com/lsdocs/lsdocs-markdown/pull/15))
- [**breaking**] Markdown dialects as features (pulldown-cmark, myst) ([#14](https://github.com/lsdocs/lsdocs-markdown/pull/14))

### Fixed

- show type arguments in Doxygen's comments as text ([#45](https://github.com/lsdocs/lsdocs-markdown/pull/45))
- read Doxygen code blocks at any indentation ([#39](https://github.com/lsdocs/lsdocs-markdown/pull/39))
- build with diagnostics' fixes and lint fields ([#31](https://github.com/lsdocs/lsdocs-markdown/pull/31))
- build against doctree's new image and table cell fields ([#29](https://github.com/lsdocs/lsdocs-markdown/pull/29))

### Other

- bump lsdocs-plugin-sdk (protocol 0.10.1) ([#46](https://github.com/lsdocs/lsdocs-markdown/pull/46))
- [**breaking**] declare built-ins, make directive and role nodes ([#28](https://github.com/lsdocs/lsdocs-markdown/pull/28))
- build on the hook API ([#25](https://github.com/lsdocs/lsdocs-markdown/pull/25))
- *(myst)* declared domain patterns cover a domain ([#23](https://github.com/lsdocs/lsdocs-markdown/pull/23))

### Added

- The MyST parser, moved from `lsdocs-parser-markdown` and registered as
  `parser-myst`.
- Parsing with markdown-it (`markdown-it-rs`) in place of pulldown-cmark,
  with MyST's syntax as markdown-it rules; output as before.
- MyST colon fences (`:::{name}`), `(label)=` targets, and declared
  directive content parsed in place, with the page's link references and
  footnotes.
