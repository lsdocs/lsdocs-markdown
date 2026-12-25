//! The `lsdocs-parser-myst` and `lsdocs-parser-pulldown-cmark` executables:
//! each is its plugin on its own and reports the protocol it speaks.

#![allow(clippy::unwrap_used)]

use std::process::Command;

/// Runs `exe --version` and checks it names `builtin` and the protocol.
fn reports_its_protocol(exe: &str, builtin: &str) {
    let out = Command::new(exe).arg("--version").output().unwrap();
    assert!(out.status.success(), "{exe} --version: {:?}", out.status);
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains(builtin), "{stdout}");
    assert!(stdout.contains("protocol 0.10.1"), "{stdout}");
}

#[cfg(feature = "myst")]
#[test]
fn myst_executable_reports_its_protocol() {
    reports_its_protocol(env!("CARGO_BIN_EXE_lsdocs-parser-myst"), "parser-myst");
}

#[cfg(feature = "pulldown-cmark")]
#[test]
fn pulldown_cmark_executable_reports_its_protocol() {
    reports_its_protocol(
        env!("CARGO_BIN_EXE_lsdocs-parser-pulldown-cmark"),
        "parser-pulldown-cmark",
    );
}
