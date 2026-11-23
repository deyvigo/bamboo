//! The commands of the command line (`utrr +show-config`), which print and exit without
//! opening a window.

use std::io::Write;

use utrr_config::{Config, Warning};

/// Runs the command in `args` (the first one starts with `+`) and returns the exit code.
/// `load` reads the configuration, `out` is the standard output and `err` the standard
/// error.
pub fn run(
    args: &[String],
    load: &dyn Fn() -> (Config, Vec<Warning>),
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let (command, options) = args.split_first().expect("a command");
    match command.as_str() {
        "+show-config" => show_config(options, load, out, err),
        other => {
            let _ = writeln!(err, "utrr: unknown action `{other}`");
            let _ = writeln!(err, "available actions: +show-config [--default]");
            2
        }
    }
}

fn show_config(
    options: &[String],
    load: &dyn Fn() -> (Config, Vec<Warning>),
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let text = match options {
        [] => {
            let (config, warnings) = load();
            for warning in warnings {
                let _ = writeln!(err, "utrr: warning: {warning}");
            }
            utrr_config::effective(&config)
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
    use super::*;

    fn run_with(args: &[&str], config: &str) -> (i32, String, String) {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
        let text = config.to_string();
        let load = move || utrr_config::parse(&text);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&args, &load, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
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
        assert!(err.contains("line 1"), "{err}");
        assert!(!out.contains("line 1"));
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
}
