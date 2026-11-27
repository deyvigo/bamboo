//! The command line of the real binary: the actions that print and exit.

use std::path::PathBuf;
use std::process::{Command, Output};

fn bamboo(args: &[&str], config: Option<&PathBuf>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_bamboo"));
    command
        .args(args)
        .env_remove("XDG_CONFIG_HOME")
        .env("HOME", "/nonexistent")
        .env_remove("BAMBOO_CONFIG");
    if let Some(path) = config {
        command.env("BAMBOO_CONFIG", path);
    }
    command.output().expect("the binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).expect("UTF-8 output")
}

fn config_file(name: &str, contents: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("bamboo-test-{}-{name}.conf", std::process::id()));
    std::fs::write(&path, contents).expect("the file is written");
    path
}

#[test]
fn show_config_default_prints_a_template_and_opens_no_window() {
    let output = bamboo(&["+show-config", "--default"], None);
    assert_eq!(output.status.code(), Some(0));
    let out = text(&output.stdout);
    assert!(out.starts_with("# Bamboo configuration."), "{out}");
    assert!(out.contains("font-size = 14\n"));
    assert!(output.stderr.is_empty(), "{}", text(&output.stderr));
}

#[test]
fn show_config_prints_what_the_file_sets() {
    let path = config_file("effective", "font-size = 21\nbackground = #010203 # dark\n");
    let output = bamboo(&["+show-config"], Some(&path));
    let _ = std::fs::remove_file(&path);
    assert_eq!(output.status.code(), Some(0));
    let out = text(&output.stdout);
    assert!(out.contains("font-size = 21\n"), "{out}");
    assert!(out.contains("background = #010203\n"), "{out}");
    assert!(out.contains("foreground = #c0caf5\n"), "the default stays");
}

#[test]
fn show_config_without_a_file_prints_the_defaults() {
    let output = bamboo(&["+show-config"], None);
    assert_eq!(output.status.code(), Some(0));
    assert!(text(&output.stdout).contains("font-size = 14\n"));
    assert!(output.stderr.is_empty());
}

#[test]
fn a_mistake_in_the_file_is_reported_with_its_line_and_the_rest_applies() {
    let path = config_file("mistake", "font-size = 21\nbackground = nope\n");
    let output = bamboo(&["+show-config"], Some(&path));
    let _ = std::fs::remove_file(&path);
    assert_eq!(output.status.code(), Some(0));
    assert!(
        text(&output.stderr).contains(":2:"),
        "{}",
        text(&output.stderr)
    );
    assert!(text(&output.stdout).contains("font-size = 21\n"));
}

#[test]
fn a_missing_bamboo_config_is_reported() {
    let path = PathBuf::from("/nonexistent/bamboo.conf");
    let output = bamboo(&["+show-config"], Some(&path));
    assert_eq!(output.status.code(), Some(0));
    assert!(text(&output.stderr).contains("/nonexistent/bamboo.conf"));
}

#[test]
fn an_unknown_action_exits_with_code_2() {
    let output = bamboo(&["+nothing"], None);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(text(&output.stderr).contains("unknown action `+nothing`"));
}

#[test]
fn an_unknown_option_exits_with_code_2() {
    let output = bamboo(&["+show-config", "--nope"], None);
    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output.stderr).contains("unknown option `--nope`"));
}

#[test]
fn validate_config_says_valid_for_a_good_file_and_opens_no_window() {
    let path = config_file(
        "valid",
        "font-size = 12\n# comment\nscrollback-lines = 10\n",
    );
    let output = bamboo(&["+validate-config"], Some(&path));
    let _ = std::fs::remove_file(&path);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), format!("{}: valid\n", path.display()));
    assert!(output.stderr.is_empty(), "{}", text(&output.stderr));
}

#[test]
fn validate_config_reports_each_mistake_as_file_line_message_and_exits_with_1() {
    let path = config_file(
        "broken",
        "font-sze = 12\nbackground = #000000\ncursor-style = line\n",
    );
    let output = bamboo(&["+validate-config"], Some(&path));
    let _ = std::fs::remove_file(&path);
    assert_eq!(output.status.code(), Some(1));
    let shown = path.display();
    assert_eq!(
        text(&output.stderr),
        format!(
            "{shown}:1: unknown key `font-sze`; did you mean `font-size`?\n\
             {shown}:3: `cursor-style` expects block, bar or underline, found `line`\n"
        )
    );
    assert_eq!(text(&output.stdout), format!("{shown}: 2 errors\n"));
}

#[test]
fn validate_config_with_a_path_checks_that_file() {
    let path = config_file("given", "bogus\n");
    let output = bamboo(&["+validate-config", path.to_str().unwrap()], None);
    let _ = std::fs::remove_file(&path);
    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).contains(":1: expected `key = value`"));
}

#[test]
fn validate_config_with_a_missing_path_exits_with_1() {
    let output = bamboo(&["+validate-config", "/nonexistent/bamboo.conf"], None);
    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).starts_with("/nonexistent/bamboo.conf: cannot read the file"));
}

#[test]
fn validate_config_without_any_file_is_valid() {
    let output = bamboo(&["+validate-config"], None);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "no configuration file found; the defaults apply\n"
    );
}

#[test]
fn validate_config_with_a_wrong_use_exits_with_2() {
    let output = bamboo(&["+validate-config", "--strict"], None);
    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output.stderr).contains("usage: bamboo +validate-config [FILE]"));
}

#[test]
fn validate_config_follows_an_include_and_names_its_file() {
    let dir = std::env::temp_dir().join(format!("bamboo-test-{}-include", std::process::id()));
    std::fs::create_dir_all(&dir).expect("the directory is made");
    let colors = dir.join("colors.conf");
    std::fs::write(&colors, "font-size = big\n").expect("the include is written");
    let main = dir.join("bamboo.conf");
    std::fs::write(&main, "theme = dracula\ninclude = colors.conf\n").expect("the file is written");
    let output = bamboo(&["+validate-config"], Some(&main));
    let shown = colors.display();
    let stderr = text(&output.stderr);
    let stdout = text(&output.stdout);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr.starts_with(&format!("{shown}:1: `font-size` expects")),
        "{stderr}"
    );
    assert!(stdout.ends_with(": 1 error\n"), "{stdout}");
}

#[test]
fn show_config_with_a_theme_prints_its_colors() {
    let path = config_file("theme", "theme = gruvbox-dark\nfont-size = 15\n");
    let output = bamboo(&["+show-config"], Some(&path));
    let _ = std::fs::remove_file(&path);
    assert_eq!(output.status.code(), Some(0));
    let out = text(&output.stdout);
    assert!(out.contains("background = #282828\n"), "{out}");
    assert!(out.contains("font-size = 15\n"), "{out}");
}
