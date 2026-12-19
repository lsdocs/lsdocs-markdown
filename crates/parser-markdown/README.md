# lsdocs-parser-markdown

First-party Markdown parser plugins, one per dialect. A plugin of [lsdocs](https://lsdocs.github.io), the documentation processor: what they do is in [Built-in plugins](https://lsdocs.github.io/plugins/#parser-myst) (parser-myst and parser-pulldown-cmark).

## The executables

lsdocs has both plugins built in. The crate's two executables,
`lsdocs-parser-myst` and `lsdocs-parser-pulldown-cmark`, are each one of
them on its own, for a version other than the one built into lsdocs.
One package installs both: `cargo binstall lsdocs-parser-markdown`,
`pip install lsdocs-parser-markdown` or
`npm install -g @lsdocs/parser-markdown`. Then use one in place of the
built-in with

```toml
[[plugins]]
name = "markdown"
command = ["lsdocs-parser-myst", "run-plugin"]
```

or, without installing, `command = ["uvx", "--from", "lsdocs-parser-markdown", "lsdocs-parser-myst", "run-plugin"]`
(the package is not named like the executable). Neither offers commands.
`--version` prints the plugin's version and protocol version. Both take
`lsdocs-parser-markdown`'s version; each is built with its dialect's
feature (the defaults build both).

Source: https://github.com/lsdocs/lsdocs-markdown. License: Apache-2.0 OR MIT.
