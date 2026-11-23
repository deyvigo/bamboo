//! The command line of the real binary: the actions that print and exit.

use std::path::PathBuf;
use std::process::{Command, Output};

fn utrr(args: &[&str], config: Option<&PathBuf>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_utrr"));
    command
        .args(args)
        .env_remove("XDG_CONFIG_HOME")
        .env("HOME", "/nonexistent")
        .env_remove("UTRR_CONFIG");
    if let Some(path) = config {
        command.env("UTRR_CONFIG", path);
    }
    command.output().expect("the binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).expect("UTF-8 output")
}

fn config_file(name: &str, contents: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("utrr-test-{}-{name}.conf", std::process::id()));
    std::fs::write(&path, contents).expect("the file is written");
    path
}

#[test]
fn show_config_default_prints_a_template_and_opens_no_window() {
    let output = utrr(&["+show-config", "--default"], None);
    assert_eq!(output.status.code(), Some(0));
    let out = text(&output.stdout);
    assert!(out.starts_with("# uTrr configuration."), "{out}");
    assert!(out.contains("font-size = 14\n"));
    assert!(output.stderr.is_empty(), "{}", text(&output.stderr));
}

#[test]
fn show_config_prints_what_the_file_sets() {
    let path = config_file("effective", "font-size = 21\nbackground = #010203 # dark\n");
    let output = utrr(&["+show-config"], Some(&path));
    let _ = std::fs::remove_file(&path);
    assert_eq!(output.status.code(), Some(0));
    let out = text(&output.stdout);
    assert!(out.contains("font-size = 21\n"), "{out}");
    assert!(out.contains("background = #010203\n"), "{out}");
    assert!(out.contains("foreground = #c0caf5\n"), "the default stays");
}

#[test]
fn show_config_without_a_file_prints_the_defaults() {
    let output = utrr(&["+show-config"], None);
    assert_eq!(output.status.code(), Some(0));
    assert!(text(&output.stdout).contains("font-size = 14\n"));
    assert!(output.stderr.is_empty());
}

#[test]
fn a_mistake_in_the_file_is_reported_with_its_line_and_the_rest_applies() {
    let path = config_file("mistake", "font-size = 21\nbackground = nope\n");
    let output = utrr(&["+show-config"], Some(&path));
    let _ = std::fs::remove_file(&path);
    assert_eq!(output.status.code(), Some(0));
    assert!(
        text(&output.stderr).contains("line 2"),
        "{}",
        text(&output.stderr)
    );
    assert!(text(&output.stdout).contains("font-size = 21\n"));
}

#[test]
fn a_missing_utrr_config_is_reported() {
    let path = PathBuf::from("/nonexistent/utrr.conf");
    let output = utrr(&["+show-config"], Some(&path));
    assert_eq!(output.status.code(), Some(0));
    assert!(text(&output.stderr).contains("/nonexistent/utrr.conf"));
}

#[test]
fn an_unknown_action_exits_with_code_2() {
    let output = utrr(&["+nothing"], None);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(text(&output.stderr).contains("unknown action `+nothing`"));
}

#[test]
fn an_unknown_option_exits_with_code_2() {
    let output = utrr(&["+show-config", "--nope"], None);
    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output.stderr).contains("unknown option `--nope`"));
}
