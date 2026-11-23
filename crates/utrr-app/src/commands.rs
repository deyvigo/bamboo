//! The commands of the command line (`utrr +show-config`, `utrr +validate-config`), which
//! print and exit without opening a window.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use utrr_config::{Loaded, Warning};

/// Where the commands read from: the search for the configuration file and the file
/// system, which the tests replace.
pub struct Sources<'a> {
    /// Finds and reads the configuration the way the application does at startup.
    pub load: &'a dyn Fn() -> Loaded,
    /// Reads a file given by path.
    pub read: &'a dyn Fn(&Path) -> io::Result<String>,
}

/// Runs the command in `args` (the first one starts with `+`) and returns the exit code.
/// `out` is the standard output and `err` the standard error.
pub fn run(args: &[String], sources: &Sources, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let (command, options) = args.split_first().expect("a command");
    match command.as_str() {
        "+show-config" => show_config(options, sources.load, out, err),
        "+validate-config" => validate_config(options, sources, out, err),
        other => {
            let _ = writeln!(err, "utrr: unknown action `{other}`");
            let _ = writeln!(
                err,
                "available actions: +show-config [--default], +validate-config [FILE]"
            );
            2
        }
    }
}

/// `utrr +validate-config [FILE]`: reads the file in effect, or `FILE`, and reports
/// every mistake as `FILE:LINE: message` on the error output. The standard output gets
/// the verdict. The exit code is 0 with no mistakes, 1 with them.
fn validate_config(
    options: &[String],
    sources: &Sources,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let (path, warnings) = match options {
        [] => {
            let loaded = (sources.load)();
            (loaded.path, loaded.warnings)
        }
        [option] if option.starts_with('-') => return validate_usage(err, option),
        [file] => {
            let path = PathBuf::from(file);
            let warnings = match (sources.read)(&path) {
                Ok(text) => utrr_config::parse(&text)
                    .1
                    .into_iter()
                    .map(|warning| Warning {
                        file: Some(path.clone()),
                        ..warning
                    })
                    .collect(),
                Err(error) => vec![Warning {
                    file: Some(path.clone()),
                    line: None,
                    message: format!("cannot read the file: {error}"),
                }],
            };
            (Some(path), warnings)
        }
        [_, extra, ..] => return validate_usage(err, extra),
    };
    for warning in &warnings {
        let _ = writeln!(err, "{warning}");
    }
    let verdict = match (warnings.len(), &path) {
        (0, Some(path)) => format!("{}: valid", path.display()),
        (0, None) => "no configuration file found; the defaults apply".to_string(),
        (count, path) => {
            // With no file read, the mistake is about the one `$UTRR_CONFIG` names.
            let label = path
                .as_ref()
                .or_else(|| warnings.iter().find_map(|warning| warning.file.as_ref()))
                .map_or_else(
                    || "configuration".to_string(),
                    |path| path.display().to_string(),
                );
            let noun = if count == 1 { "error" } else { "errors" };
            format!("{label}: {count} {noun}")
        }
    };
    let _ = writeln!(out, "{verdict}");
    i32::from(!warnings.is_empty())
}

fn validate_usage(err: &mut dyn Write, argument: &str) -> i32 {
    let _ = writeln!(
        err,
        "utrr: unexpected argument `{argument}` for +validate-config"
    );
    let _ = writeln!(err, "usage: utrr +validate-config [FILE]");
    2
}

fn show_config(
    options: &[String],
    load: &dyn Fn() -> Loaded,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let text = match options {
        [] => {
            let loaded = load();
            for warning in loaded.warnings {
                let _ = writeln!(err, "utrr: warning: {warning}");
            }
            utrr_config::effective(&loaded.config.unwrap_or_default())
        }
        [option] if option == "--default" => utrr_config::default_template(),
        [option, ..] => {
            let _ = writeln!(err, "utrr: unknown option `{option}` for +show-config");
            let _ = writeln!(err, "usage: utrr +show-config [--default]");
            return 2;
        }
    };
    match out.write_all(text.as_bytes()) {
        Ok(()) => 0,
        Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => 0,
        Err(error) => {
            let _ = writeln!(err, "utrr: cannot write the output: {error}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use utrr_config::Config;

    use super::*;

    const FOUND: &str = "/home/me/utrr.conf";

    /// Runs the command with `files` as the file system and `$UTRR_CONFIG` pointing at
    /// [`FOUND`], whether it exists or not.
    fn run_in(args: &[&str], files: &[(&str, &str)]) -> (i32, String, String) {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
        let files: std::collections::HashMap<PathBuf, String> = files
            .iter()
            .map(|(path, text)| (PathBuf::from(path), (*text).to_string()))
            .collect();
        let read = move |path: &Path| {
            files
                .get(path)
                .cloned()
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
        };
        let load = || {
            utrr_config::read_config_with(
                &|name| (name == "UTRR_CONFIG").then(|| FOUND.to_string()),
                &read,
            )
        };
        let sources = Sources {
            load: &load,
            read: &read,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&args, &sources, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn run_with(args: &[&str], config: &str) -> (i32, String, String) {
        run_in(args, &[(FOUND, config)])
    }

    #[test]
    fn show_config_default_prints_the_template_that_reads_back_as_the_default() {
        let (code, out, err) = run_with(&["+show-config", "--default"], "font-size = 30");
        assert_eq!(code, 0);
        assert!(err.is_empty());
        assert!(out.contains("# The font size in points."));
        let (config, warnings) = utrr_config::parse(&out);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            config,
            Config::default(),
            "the file is not read for --default"
        );
    }

    #[test]
    fn show_config_prints_the_effective_configuration() {
        let (code, out, err) =
            run_with(&["+show-config"], "font-size = 30\nbackground = #000000\n");
        assert_eq!(code, 0);
        assert!(err.is_empty());
        let (config, warnings) = utrr_config::parse(&out);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.font_size, 30.0);
        assert_eq!(config.background, utrr_config::Color::from_hex(0));
    }

    #[test]
    fn show_config_reports_the_warnings_on_the_error_output_only() {
        let (code, out, err) = run_with(&["+show-config"], "font-size = big\n");
        assert_eq!(code, 0);
        assert!(err.contains("/home/me/utrr.conf:1:"), "{err}");
        assert!(!out.contains(":1:"));
    }

    #[test]
    fn an_unknown_action_fails_with_code_2() {
        let (code, out, err) = run_with(&["+nothing"], "");
        assert_eq!(code, 2);
        assert!(out.is_empty());
        assert!(err.contains("unknown action `+nothing`"), "{err}");
    }

    #[test]
    fn an_unknown_option_fails_with_code_2() {
        for args in [
            &["+show-config", "--nope"][..],
            &["+show-config", "--default", "extra"],
        ] {
            let (code, out, err) = run_with(args, "");
            assert_eq!(code, 2, "{args:?}");
            assert!(out.is_empty());
            assert!(err.contains("unknown option"), "{err}");
        }
    }

    // --- +validate-config (H4.3: R4, R5, R6, R7) ---

    #[test]
    fn a_valid_file_is_valid_with_code_0() {
        let (code, out, err) = run_with(
            &["+validate-config"],
            "font-size = 12\n# a comment\ntheme = dark\n",
        );
        assert_eq!(
            (code, out.as_str(), err.as_str()),
            (0, "/home/me/utrr.conf: valid\n", "")
        );
    }

    #[test]
    fn a_mistake_is_reported_with_file_and_line_and_the_code_is_1() {
        let (code, out, err) = run_with(&["+validate-config"], "font-sze = 12\nfont-size = 12\n");
        assert_eq!(code, 1);
        assert_eq!(
            err,
            "/home/me/utrr.conf:1: unknown key `font-sze`; did you mean `font-size`?\n"
        );
        assert_eq!(out, "/home/me/utrr.conf: 1 error\n");
    }

    #[test]
    fn several_mistakes_come_in_the_order_of_the_file() {
        let (code, out, err) = run_with(
            &["+validate-config"],
            "font-size = big\nbackground = #000000\ncursor-style = line\nfont-size: 9\n",
        );
        assert_eq!(code, 1);
        let lines: Vec<&str> = err.lines().collect();
        assert_eq!(lines.len(), 3, "{err}");
        assert!(lines[0].starts_with("/home/me/utrr.conf:1: `font-size` expects"));
        assert!(lines[1].starts_with("/home/me/utrr.conf:3: `cursor-style` expects"));
        assert!(lines[2].starts_with("/home/me/utrr.conf:4: expected `key = value`"));
        assert_eq!(out, "/home/me/utrr.conf: 3 errors\n");
    }

    #[test]
    fn the_errors_go_to_the_error_output_and_the_verdict_to_the_standard_one() {
        let (_, out, err) = run_with(&["+validate-config"], "bogus\n");
        assert!(!out.contains(":1:"), "{out}");
        assert!(err.contains(":1:"), "{err}");
    }

    #[test]
    fn without_any_file_the_configuration_is_valid_and_the_defaults_apply() {
        let (code, out, err) = run_in(&["+validate-config"], &[]);
        // `$UTRR_CONFIG` points at nothing, which is a mistake (R7)...
        assert_eq!(code, 1);
        assert_eq!(
            err,
            "/home/me/utrr.conf: $UTRR_CONFIG points to a file that does not exist\n"
        );
        assert_eq!(out, "/home/me/utrr.conf: 1 error\n");
    }

    #[test]
    fn with_no_file_in_the_usual_places_it_is_valid() {
        let args = vec!["+validate-config".to_string()];
        let read =
            |_: &Path| -> io::Result<String> { Err(io::Error::from(io::ErrorKind::NotFound)) };
        let load = || utrr_config::read_config_with(&|_| None, &read);
        let sources = Sources {
            load: &load,
            read: &read,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(run(&args, &sources, &mut out, &mut err), 0);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "no configuration file found; the defaults apply\n"
        );
        assert!(err.is_empty());
    }

    #[test]
    fn a_path_validates_that_file_and_not_the_one_in_effect() {
        let (code, out, err) = run_in(
            &["+validate-config", "/other/my.conf"],
            &[(FOUND, "bogus\n"), ("/other/my.conf", "font-size = 10\n")],
        );
        assert_eq!(
            (code, out.as_str(), err.as_str()),
            (0, "/other/my.conf: valid\n", "")
        );
        let (code, _, err) = run_in(
            &["+validate-config", "/other/my.conf"],
            &[(FOUND, "font-size = 10\n"), ("/other/my.conf", "bogus\n")],
        );
        assert_eq!(code, 1);
        assert!(err.starts_with("/other/my.conf:1:"), "{err}");
    }

    #[test]
    fn a_path_that_does_not_exist_is_an_error() {
        let (code, out, err) = run_in(&["+validate-config", "/missing.conf"], &[]);
        assert_eq!(code, 1);
        assert!(
            err.starts_with("/missing.conf: cannot read the file:"),
            "{err}"
        );
        assert_eq!(out, "/missing.conf: 1 error\n");
    }

    #[test]
    fn an_unreadable_file_in_effect_is_an_error() {
        let args = vec!["+validate-config".to_string()];
        let read =
            |_: &Path| -> io::Result<String> { Err(io::Error::from(io::ErrorKind::InvalidData)) };
        let load = || {
            utrr_config::read_config_with(
                &|name| (name == "UTRR_CONFIG").then(|| FOUND.to_string()),
                &read,
            )
        };
        let sources = Sources {
            load: &load,
            read: &read,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(run(&args, &sources, &mut out, &mut err), 1);
        assert!(
            String::from_utf8(err)
                .unwrap()
                .starts_with("/home/me/utrr.conf: cannot read the file")
        );
    }

    #[test]
    fn a_wrong_use_of_validate_config_fails_with_code_2() {
        for args in [
            &["+validate-config", "--strict"][..],
            &["+validate-config", "a.conf", "b.conf"],
            &["+validate-config", "-"],
        ] {
            let (code, out, err) = run_with(args, "");
            assert_eq!(code, 2, "{args:?}");
            assert!(out.is_empty());
            assert!(err.contains("usage: utrr +validate-config [FILE]"), "{err}");
        }
    }

    #[test]
    fn validate_config_does_not_read_the_file_in_effect_when_given_a_path() {
        let (code, out, _) = run_in(
            &["+validate-config", "/other/my.conf"],
            &[("/other/my.conf", "")],
        );
        assert_eq!((code, out.as_str()), (0, "/other/my.conf: valid\n"));
    }
}
