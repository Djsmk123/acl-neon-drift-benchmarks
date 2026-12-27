//! `acl --help`/`-h` print the full usage to stdout; no arguments or an unknown command print it to stderr.
use std::process::{Command, Output};

fn acl(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_acl")).args(args).output().unwrap()
}

#[test]
fn help_flags_print_full_usage_to_stdout() {
    for flag in ["--help", "-h"] {
        let out = acl(&[flag]);
        assert_eq!(out.status.code(), Some(0));
        let text = String::from_utf8(out.stdout).unwrap();
        for cmd in ["init", "update", "validate-update", "gate", "hook", "check", "build", "run", "verify", "replay"] {
            assert!(text.contains(cmd), "{flag}: missing {cmd}");
        }
        assert!(out.stderr.is_empty());
    }
}

#[test]
fn no_args_and_unknown_command_print_same_usage_to_stderr() {
    let help = String::from_utf8(acl(&["--help"]).stdout).unwrap();
    for args in [&[][..], &["bogus"][..]] {
        let out = acl(args);
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
        assert_eq!(String::from_utf8(out.stderr).unwrap().trim_end(), help.trim_end());
    }
}
