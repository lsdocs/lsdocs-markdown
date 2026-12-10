# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0](https://github.com/lsdocs/lsdocs-markdown/releases/tag/lsdocs-parser-myst/v0.1.0) - 2026-12-10

### Added

- [**breaking**] explicit labels become ObjectTarget nodes ([#21](https://github.com/lsdocs/lsdocs-markdown/pull/21))
- *(parser-myst)* eval-rst through host/parse, fragment requests ([#19](https://github.com/lsdocs/lsdocs-markdown/pull/19))
- *(parser-myst)* parse with markdown-it ([#15](https://github.com/lsdocs/lsdocs-markdown/pull/15))
- [**breaking**] Markdown dialects as features (pulldown-cmark, myst) ([#14](https://github.com/lsdocs/lsdocs-markdown/pull/14))

### Other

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
