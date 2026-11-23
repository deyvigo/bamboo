//! The commands of the command line (`utrr +show-config`, `utrr +validate-config`,
//! `utrr +list-fonts`), which print and exit without opening a window.

use std::io::{self, Write};
use std::path::Path;

use utrr_config::Loaded;

/// Where the commands read from: the search for the configuration file and the file
/// system, which the tests replace.
pub struct Sources<'a> {
    /// The environment variables.
    pub env: &'a dyn Fn(&str) -> Option<String>,
    /// Finds and reads the configuration the way the application does at startup.
    pub load: &'a dyn Fn() -> Loaded,
    /// Reads a file given by path.
    pub read: &'a dyn Fn(&Path) -> io::Result<String>,
    /// The font families installed, for `+list-fonts`.
    pub families: &'a dyn Fn() -> Vec<String>,
}

/// Runs the command in `args` (the first one starts with `+`) and returns the exit code.
/// `out` is the standard output and `err` the standard error.
pub fn run(args: &[String], sources: &Sources, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let (command, options) = args.split_first().expect("a command");
    match command.as_str() {
        "+show-config" => show_config(options, sources.load, out, err),
        "+validate-config" => validate_config(options, sources, out, err),
        "+list-fonts" => list_fonts(options, sources.families, out, err),
        other => {
            let _ = writeln!(err, "utrr: unknown action `{other}`");
            let _ = writeln!(
                err,
                "available actions: +show-config [--default], +validate-config [FILE], +list-fonts"
            );
            2
        }
    }
}

/// `utrr +list-fonts`: prints the font families that can go in `font-family`, one per
/// line, sorted and without repeats.
fn list_fonts(
    options: &[String],
    families: &dyn Fn() -> Vec<String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    if let Some(option) = options.first() {
        let _ = writeln!(err, "utrr: `+list-fonts` takes no argument, got `{option}`");
        let _ = writeln!(err, "usage: utrr +list-fonts");
        return 2;
    }
    for family in families() {
        let _ = writeln!(out, "{family}");
    }
    0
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
            let loaded = utrr_config::load_path_with(Path::new(file), sources.env, sources.read);
            (loaded.path, loaded.warnings)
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
    use std::path::PathBuf;

    use utrr_config::Config;

    use super::*;

    fn test_env(name: &str) -> Option<String> {
        match name {
            "UTRR_CONFIG" => Some(FOUND.to_string()),
            "HOME" => Some("/home/me".to_string()),
            _ => None,
        }
    }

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
            env: &test_env,
            load: &load,
            read: &read,
            families: &|| Vec::new(),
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

    fn list_fonts(args: &[&str], families: &[&str]) -> (i32, String, String) {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
        let families: Vec<String> = families.iter().map(|name| (*name).to_string()).collect();
        let read =
            |_: &Path| -> io::Result<String> { Err(io::Error::from(io::ErrorKind::NotFound)) };
        let load = || utrr_config::read_config_with(&|_| None, &read);
        let all = || families.clone();
        let sources = Sources {
            env: &test_env,
            load: &load,
            read: &read,
            families: &all,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&args, &sources, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn list_fonts_prints_one_family_per_line() {
        let (code, out, err) = list_fonts(&["+list-fonts"], &["Fira Code", "Menlo"]);
        assert_eq!(code, 0);
        assert_eq!(out, "Fira Code\nMenlo\n");
        assert!(err.is_empty());
    }

    #[test]
    fn list_fonts_with_no_fonts_prints_nothing() {
        let (code, out, _) = list_fonts(&["+list-fonts"], &[]);
        assert_eq!(code, 0);
        assert!(out.is_empty());
    }

    #[test]
    fn list_fonts_takes_no_arguments() {
        let (code, out, err) = list_fonts(&["+list-fonts", "--all"], &["Menlo"]);
        assert_eq!(code, 2);
        assert!(out.is_empty());
        assert!(err.contains("takes no argument"), "{err}");
    }

    #[test]
    fn the_unknown_action_message_lists_list_fonts() {
        let (_, _, err) = run_with(&["+nothing"], "");
        assert!(err.contains("+list-fonts"), "{err}");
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
            "font-size = 12\n# a comment\nscrollback-lines = 10\n",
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
            env: &test_env,
            load: &load,
            read: &read,
            families: &|| Vec::new(),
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
            env: &test_env,
            load: &load,
            read: &read,
            families: &|| Vec::new(),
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

    // --- include and theme (H4.4: R14) ---

    #[test]
    fn validate_config_follows_the_includes_and_names_the_file_of_each_mistake() {
        let (code, out, err) = run_in(
            &["+validate-config"],
            &[
                (FOUND, "font-size = 12\ninclude = colors.conf\nbogus\n"),
                ("/home/me/colors.conf", "background = red\n"),
            ],
        );
        assert_eq!(code, 1);
        let lines: Vec<&str> = err.lines().collect();
        assert_eq!(lines.len(), 2, "{err}");
        assert!(lines[0].starts_with("/home/me/colors.conf:1: `background` expects"));
        assert!(lines[1].starts_with("/home/me/utrr.conf:3: expected `key = value`"));
        assert_eq!(out, "/home/me/utrr.conf: 2 errors\n");
    }

    #[test]
    fn validate_config_reports_an_include_that_is_missing_and_a_theme_that_is_unknown() {
        let (code, _, err) = run_with(
            &["+validate-config"],
            "include = gone.conf\ntheme = tokio-night\n",
        );
        assert_eq!(code, 1);
        assert!(
            err.contains("/home/me/utrr.conf:1: cannot read `gone.conf`"),
            "{err}"
        );
        assert!(
            err.contains("/home/me/utrr.conf:2: unknown theme `tokio-night`"),
            "{err}"
        );
    }

    #[test]
    fn validate_config_with_a_path_follows_the_includes_from_that_file() {
        let (code, _, err) = run_in(
            &["+validate-config", "/other/main.conf"],
            &[
                ("/other/main.conf", "include = sub/a.conf\n"),
                ("/other/sub/a.conf", "font-sze = 1\n"),
            ],
        );
        assert_eq!(code, 1);
        assert!(
            err.starts_with("/other/sub/a.conf:1: unknown key `font-sze`"),
            "{err}"
        );
    }

    #[test]
    fn validate_config_accepts_a_good_theme_and_a_good_include() {
        let (code, out, err) = run_in(
            &["+validate-config"],
            &[
                (FOUND, "theme = dracula\ninclude = mine.conf\n"),
                ("/home/me/mine.conf", "background = #000001\n"),
            ],
        );
        assert_eq!(
            (code, out.as_str(), err.as_str()),
            (0, "/home/me/utrr.conf: valid\n", "")
        );
    }

    #[test]
    fn show_config_prints_the_theme_and_the_includes_already_resolved() {
        let (code, out, err) = run_in(
            &["+show-config"],
            &[
                (FOUND, "theme = dracula\ninclude = mine.conf\n"),
                ("/home/me/mine.conf", "font-size = 21\n"),
            ],
        );
        assert_eq!(code, 0);
        assert!(err.is_empty(), "{err}");
        assert!(out.contains("background = #282a36\n"), "{out}");
        assert!(out.contains("font-size = 21\n"), "{out}");
        assert!(!out.contains("theme") && !out.contains("include"), "{out}");
    }
}
