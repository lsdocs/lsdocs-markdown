//! `lsdocs-parser-pulldown-cmark`: the `parser-pulldown-cmark` plugin as an
//! executable. `run-plugin` serves it.

use std::process::ExitCode;

fn main() -> ExitCode {
    lsdocs_plugin_sdk::main(lsdocs_parser_markdown::pulldown_cmark::plugin())
}
