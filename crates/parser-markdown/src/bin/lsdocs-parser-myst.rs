//! `lsdocs-parser-myst`: the `parser-myst` plugin as an executable.
//! `run-plugin` serves it.

use std::process::ExitCode;

fn main() -> ExitCode {
    lsdocs_plugin_sdk::main(lsdocs_parser_markdown::myst::plugin())
}
