# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0](https://github.com/lsdocs/lsdocs-markdown/compare/lsdocs-parser-markdown/v0.1.0...lsdocs-parser-markdown/v0.2.0) - 2027-01-01

### Added

- admonition directives ([#51](https://github.com/lsdocs/lsdocs-markdown/pull/51))
- presets for Doxygen's and JSDoc's markup ([#38](https://github.com/lsdocs/lsdocs-markdown/pull/38))
- the lsdocs-parser-myst and lsdocs-parser-pulldown-cmark executables ([#34](https://github.com/lsdocs/lsdocs-markdown/pull/34))
- [**breaking**] Markdown dialects as features (pulldown-cmark, myst) ([#14](https://github.com/lsdocs/lsdocs-markdown/pull/14))

### Fixed

- a README for the PyPI package ([#35](https://github.com/lsdocs/lsdocs-markdown/pull/35))
- build with diagnostics' fixes and lint fields ([#31](https://github.com/lsdocs/lsdocs-markdown/pull/31))
- build against doctree's new image and table cell fields ([#29](https://github.com/lsdocs/lsdocs-markdown/pull/29))

### Other

- bump lsdocs-plugin-sdk (protocol 0.10.1) ([#46](https://github.com/lsdocs/lsdocs-markdown/pull/46))
- bump lsdocs-plugin-sdk (protocol 0.10.0) ([#44](https://github.com/lsdocs/lsdocs-markdown/pull/44))
- bump lsdocs-plugin-sdk (protocol 0.9.0) ([#37](https://github.com/lsdocs/lsdocs-markdown/pull/37))

### Added

- Dialects as features, all on by default (at least one is required),
  each its own plugin: `pulldown-cmark` (`parser-pulldown-cmark`, Markdown as
  pulldown-cmark reads it, with a `smart-punctuation` setting, off by
  default) and `myst` (`parser-myst`, from `lsdocs-parser-myst`).

### Removed

- The `parser-markdown` plugin: sites name `parser-myst` (same output)
  or `parser-pulldown-cmark`.

## [0.1.0](https://github.com/lsdocs/lsdocs-markdown/releases/tag/lsdocs-parser-markdown/v0.1.0) - 2026-11-22

### Added

- release automation ([#3](https://github.com/lsdocs/lsdocs-markdown/pull/3))
- *(host)* result dependencies and site/parse (Phase 12a)
- *(sphinx-addons)* syntax extensions and Sphinx's directives and roles (Phase 11)
- content-hash build cache (Phase 7b)
- adopt the shared document shape in plugins (Phase 6d-3 to 6d-5)
- *(host)* normalize parsed documents (Phase 6d-2)
- *(doctree)* add the shared document shape (Phase 6d-1)
- add site navigation and a sitemap (Phase 6b)
- render a real site from CommonMark with templates (Phase 4)
- add plugin SDK, host pipeline and CLI (Phase 3)

### Other

- deny unwrap, expect and panic outside tests
- License lsdocs under Apache-2.0 OR MIT
- Scaffold the lsdocs workspace (roadmap Phase 0)
