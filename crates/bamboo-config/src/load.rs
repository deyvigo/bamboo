use std::io;
use std::path::{Path, PathBuf};

use crate::loader::Loader;
use crate::{Config, Warning};

/// Reads the text of a configuration file. Lines with a mistake are skipped and reported
/// with their number; the rest is applied. `include` and `theme` are ignored: there is no
/// file system around the text (see [`read_config_with`]).
pub fn parse(text: &str) -> (Config, Vec<Warning>) {
    let mut config = Config::default();
    let mut loader = Loader::without_files();
    loader.apply_text(&mut config, text, None, false);
    (config, loader.warnings)
}

/// The places a configuration file may be, in order of priority.
fn candidates(env: &dyn Fn(&str) -> Option<String>) -> Vec<(PathBuf, bool)> {
    let set = |name: &str| env(name).filter(|value| !value.is_empty());
    let mut paths = Vec::new();
    if let Some(path) = set("BAMBOO_CONFIG") {
        paths.push((PathBuf::from(path), true));
    }
    if let Some(dir) = set("XDG_CONFIG_HOME") {
        paths.push((Path::new(&dir).join("bamboo/bamboo.conf"), false));
    }
    if let Some(home) = set("HOME") {
        paths.push((Path::new(&home).join(".config/bamboo/bamboo.conf"), false));
    }
    paths
}

/// The places a configuration file may be, in order of priority: what a watcher has to
/// keep an eye on.
pub fn candidate_paths_with(env: &dyn Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    candidates(env).into_iter().map(|(path, _)| path).collect()
}

/// [`candidate_paths_with`] on the real environment.
pub fn candidate_paths() -> Vec<PathBuf> {
    candidate_paths_with(&|name| std::env::var(name).ok())
}

/// What reading the configuration found.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    /// The file that was read, if one was.
    pub path: Option<PathBuf>,
    /// The configuration, or `None` when no file was read: none exists, or the one that
    /// does cannot be read. A caller that already has a configuration keeps it then.
    pub config: Option<Config>,
    pub warnings: Vec<Warning>,
    /// Every file the configuration asked for: the main one, then those it includes and
    /// the themes it names by path, in the order they were met. Those that could not be
    /// read are there too, so that a watcher sees them appear.
    pub files: Vec<PathBuf>,
}

/// Reads the file at `path` and what it includes. `env` and `read` stand for the
/// environment and the file system.
pub fn load_path_with(
    path: &Path,
    env: &dyn Fn(&str) -> Option<String>,
    read: &dyn Fn(&Path) -> io::Result<String>,
) -> Loaded {
    match read(path) {
        Ok(text) => loaded_from(path, &text, env, read, Vec::new()),
        Err(error) => Loaded {
            path: Some(path.to_path_buf()),
            config: None,
            warnings: vec![Warning {
                file: Some(path.to_path_buf()),
                line: None,
                message: format!("cannot read the file: {error}"),
            }],
            files: vec![path.to_path_buf()],
        },
    }
}

fn loaded_from(
    path: &Path,
    text: &str,
    env: &dyn Fn(&str) -> Option<String>,
    read: &dyn Fn(&Path) -> io::Result<String>,
    mut warnings: Vec<Warning>,
) -> Loaded {
    let mut config = Config::default();
    let mut loader = Loader::new(env, read);
    loader.apply_main(&mut config, text, path);
    warnings.append(&mut loader.warnings);
    Loaded {
        path: Some(path.to_path_buf()),
        config: Some(config),
        warnings,
        files: loader.files,
    }
}

/// Finds and reads the configuration, looking at `$BAMBOO_CONFIG`,
/// `$XDG_CONFIG_HOME/bamboo/bamboo.conf` and `~/.config/bamboo/bamboo.conf`, and using the first
/// file that exists, with what it includes. `env` and `read` stand for the environment
/// and the file system.
pub fn read_config_with(
    env: &dyn Fn(&str) -> Option<String>,
    read: &dyn Fn(&Path) -> io::Result<String>,
) -> Loaded {
    let mut warnings = Vec::new();
    for (path, explicit) in candidates(env) {
        match read(&path) {
            Ok(text) => return loaded_from(&path, &text, env, read, warnings),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                if explicit {
                    warnings.push(Warning {
                        file: Some(path),
                        line: None,
                        message: "$BAMBOO_CONFIG points to a file that does not exist".to_string(),
                    });
                }
            }
            Err(error) => {
                warnings.push(Warning {
                    file: Some(path.clone()),
                    line: None,
                    message: format!("cannot read the file: {error}"),
                });
                return Loaded {
                    path: Some(path.clone()),
                    config: None,
                    warnings,
                    files: vec![path],
                };
            }
        }
    }
    Loaded {
        path: None,
        config: None,
        warnings,
        files: Vec::new(),
    }
}

/// Like [`read_config_with`], with the default configuration when no file was read.
pub fn load_with(
    env: &dyn Fn(&str) -> Option<String>,
    read: &dyn Fn(&Path) -> io::Result<String>,
) -> (Config, Vec<Warning>) {
    let loaded = read_config_with(env, read);
    (loaded.config.unwrap_or_default(), loaded.warnings)
}

/// [`read_config_with`] on the real environment and file system.
pub fn read_config() -> Loaded {
    read_config_with(&|name| std::env::var(name).ok(), &|path| {
        std::fs::read_to_string(path)
    })
}

/// [`load_with`] on the real environment and file system.
pub fn load() -> (Config, Vec<Warning>) {
    let loaded = read_config();
    (loaded.config.unwrap_or_default(), loaded.warnings)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::{
        BlinkStyle, Color, CursorShape, KeybindEntry, LigaturesCursor, default_template, effective,
    };

    fn messages(warnings: &[Warning]) -> Vec<String> {
        warnings.iter().map(ToString::to_string).collect()
    }

    // --- comments and syntax (R3, R4, R5) ---

    #[test]
    fn an_empty_file_or_one_with_only_comments_is_the_default() {
        for text in ["", "\n\n", "# a comment\n   # another\n"] {
            let (config, warnings) = parse(text);
            assert_eq!(config, Config::default(), "{text:?}");
            assert!(warnings.is_empty(), "{text:?}");
        }
    }

    #[test]
    fn spaces_around_the_parts_are_ignored() {
        let (config, warnings) = parse("  font-size   =   18  \nbackground=#000000\n");
        assert!(warnings.is_empty());
        assert_eq!(config.font_size, 18.0);
        assert_eq!(config.background, Color::from_hex(0));
    }

    #[test]
    fn a_hash_is_a_comment_at_the_start_or_between_spaces() {
        let (config, warnings) = parse(
            "font-size = 20   # the size\ncursor-blink = false # no blink\n# font-size = 30\n",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.font_size, 20.0);
        assert!(!config.cursor_blink);
    }

    #[test]
    fn a_hash_in_a_color_is_not_a_comment() {
        let (config, warnings) = parse("background = #101010 # dark\nforeground=#ffffff\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.background, Color::from_hex(0x101010));
        assert_eq!(config.foreground, Color::from_hex(0xffffff));
    }

    #[test]
    fn an_empty_value_brings_back_the_default() {
        let (config, warnings) =
            parse("font-size = 30\nfont-size =\ncursor-color = #112233\ncursor-color =\n");
        assert!(warnings.is_empty());
        assert_eq!(config.font_size, 14.0);
        assert_eq!(config.cursor_color, None);
    }

    #[test]
    fn the_last_value_of_a_key_wins() {
        let (config, _) = parse("font-size = 10\nfont-size = 12\n");
        assert_eq!(config.font_size, 12.0);
    }

    #[test]
    fn palette_entries_accumulate_and_the_last_of_each_number_wins() {
        let (config, warnings) =
            parse("palette = 1=#111111\npalette = 2=#222222\npalette = 1=#333333\n");
        assert!(warnings.is_empty());
        assert_eq!(config.palette[1], Color::from_hex(0x333333));
        assert_eq!(config.palette[2], Color::from_hex(0x222222));
        assert_eq!(config.palette[3], Config::default().palette[3]);
    }

    #[test]
    fn an_empty_palette_brings_back_the_whole_default() {
        let (config, _) = parse("palette = 1=#111111\npalette =\n");
        assert_eq!(config.palette, Config::default().palette);
    }

    #[test]
    fn font_families_accumulate_in_order() {
        let (config, warnings) =
            parse("font-family = Fira Code\nfont-family = Symbols Nerd Font # fallback\n");
        assert!(warnings.is_empty());
        assert_eq!(config.font_family, ["Fira Code", "Symbols Nerd Font"]);
        let (config, _) = parse("font-family = A\nfont-family =\nfont-family = B\n");
        assert_eq!(config.font_family, ["B"]);
    }

    #[test]
    fn the_font_of_the_bars_is_the_system_one_unless_a_family_is_named() {
        assert_eq!(Config::default().bar_font_family, None);
        let (config, warnings) = parse("bar-font-family = Inter\n");
        assert!(warnings.is_empty());
        assert_eq!(config.bar_font_family.as_deref(), Some("Inter"));
        for system in [
            "bar-font-family = Inter\nbar-font-family = SYSTEM\n",
            "bar-font-family = Inter\nbar-font-family =\n",
        ] {
            let (config, warnings) = parse(system);
            assert!(warnings.is_empty(), "{warnings:?}");
            assert_eq!(config.bar_font_family, None, "{system}");
        }
    }

    // --- values (R7–R11) ---

    #[test]
    fn every_key_takes_a_valid_value() {
        let (config, warnings) = parse(
            "font-size = 11.5\nbackground = #010203\nforeground = #040506\ncursor-color = #070809\n\
             window-padding-x = 12\nwindow-padding-y = 0\ncursor-style = bar\ncursor-blink = false\n",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.font_size, 11.5);
        assert_eq!(config.background, Color::from_hex(0x010203));
        assert_eq!(config.foreground, Color::from_hex(0x040506));
        assert_eq!(config.cursor_color(), Color::from_hex(0x070809));
        assert_eq!(config.padding, (12, 0));
        assert_eq!(config.cursor_shape, CursorShape::Bar);
        assert!(!config.cursor_blink);
    }

    #[test]
    fn the_limits_are_accepted() {
        let (config, warnings) = parse(
            "font-size = 4\nwindow-padding-x = 256\npalette = 0=#000001\npalette = 255=#000002\n",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.font_size, 4.0);
        assert_eq!(config.padding.0, 256);
        assert_eq!(config.palette[255], Color::from_hex(2));
        let (config, warnings) = parse("font-size = 128\n");
        assert!(warnings.is_empty());
        assert_eq!(config.font_size, 128.0);
    }

    #[test]
    fn values_out_of_range_or_malformed_are_rejected_and_keep_the_default() {
        for text in [
            "font-size = 3.9",
            "font-size = 128.1",
            "font-size = big",
            "font-size = NaN",
            "font-size = inf",
            "background = red",
            "background = #12345",
            "cursor-color = 123456",
            "window-padding-x = 257",
            "window-padding-y = -1",
            "window-padding-x = 1.5",
            "cursor-style = ibeam",
            "cursor-blink = yes",
            "cursor-blink-style = smooth",
            "cursor-blink-style = Expand",
            "cursor-blink-style = true",
            "background-opacity = 1.1",
            "background-opacity = -0.1",
            "background-opacity = NaN",
            "background-opacity = 80%",
            "background-blur = 101",
            "background-blur = -1",
            "background-blur = 1.5",
            "background-blur = yes",
            "palette = 256=#000000",
            "palette = x=#000000",
            "palette = 1=000000",
            "palette = 1",
        ] {
            let (config, warnings) = parse(text);
            assert_eq!(config, Config::default(), "{text}");
            assert_eq!(warnings.len(), 1, "{text}: {warnings:?}");
            assert_eq!(warnings[0].line, Some(1), "{text}");
        }
    }

    // --- errors that do not stop the rest (R6) ---

    #[test]
    fn each_mistake_is_reported_with_its_line_and_the_rest_is_applied() {
        let (config, warnings) = parse(
            "font-size = 16\nthis line has no equals\nunknown-key = 1\nbackground = nope\ncursor-style = bar\n",
        );
        assert_eq!(config.font_size, 16.0);
        assert_eq!(config.cursor_shape, CursorShape::Bar);
        let lines: Vec<_> = warnings.iter().map(|warning| warning.line).collect();
        assert_eq!(lines, [Some(2), Some(3), Some(4)]);
        let text = messages(&warnings);
        assert!(text[0].contains("expected `key = value`"), "{}", text[0]);
        assert!(text[1].contains("unknown key `unknown-key`"), "{}", text[1]);
        assert!(text[2].contains("#rrggbb"), "{}", text[2]);
    }

    #[test]
    fn line_numbers_count_comments_and_blank_lines() {
        let (_, warnings) = parse("# one\n\n# three\nbad line\n");
        assert_eq!(warnings[0].line, Some(4));
    }

    #[test]
    fn documented_keys_that_are_not_applied_yet_do_not_warn() {
        let (config, warnings) = parse(
            "shell = /bin/zsh\nkeybind = cmd+shift+l=move_sidebar:toggle\nsidebar-width = 220\nmacos-option-as-alt = left\n\
             font-features = calt, liga\n",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config, Config::default());
    }

    #[test]
    fn the_example_theme_of_the_documentation_reads_without_warnings() {
        let text = include_str!("../../../docs/ejemplos/tema.conf");
        let (config, warnings) = parse(text);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.background, Color::from_hex(0x1e1e2e));
        assert_eq!(config.palette[15], Color::from_hex(0xa6adc8));
        // It is also a valid theme: it chooses no other theme.
        let loaded = crate::read_config_with(
            &|name| (name == "BAMBOO_CONFIG").then(|| "/c/bamboo.conf".to_string()),
            &|path| {
                if path == Path::new("/c/bamboo.conf") {
                    Ok("theme = t.conf\n".to_string())
                } else {
                    Ok(text.to_string())
                }
            },
        );
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        assert_eq!(loaded.config.unwrap().background, Color::from_hex(0x1e1e2e));
    }

    #[test]
    fn the_example_file_of_the_documentation_reads_without_warnings() {
        let text = include_str!("../../../docs/ejemplos/bamboo.conf");
        let (config, warnings) = parse(text);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            config.font_family,
            ["FantasqueSansM Nerd Font", "Symbols Nerd Font"]
        );
        assert_eq!(config.palette[1], Color::from_hex(0xf7768e));
    }

    // --- location (R1, R2) ---

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_string())
        }
    }

    fn files(files: &[(&str, &str)]) -> impl Fn(&Path) -> io::Result<String> {
        let map: HashMap<PathBuf, String> = files
            .iter()
            .map(|(path, text)| (PathBuf::from(path), (*text).to_string()))
            .collect();
        move |path| {
            map.get(path)
                .cloned()
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
        }
    }

    const ENV: &[(&str, &str)] = &[
        ("BAMBOO_CONFIG", "/custom/my.conf"),
        ("XDG_CONFIG_HOME", "/xdg"),
        ("HOME", "/home/me"),
    ];
    const ALL: &[(&str, &str)] = &[
        ("/custom/my.conf", "font-size = 10"),
        ("/xdg/bamboo/bamboo.conf", "font-size = 11"),
        ("/home/me/.config/bamboo/bamboo.conf", "font-size = 12"),
    ];

    #[test]
    fn bamboo_config_wins_over_the_others() {
        let (config, warnings) = load_with(&env(ENV), &files(ALL));
        assert_eq!(config.font_size, 10.0);
        assert!(warnings.is_empty());
    }

    #[test]
    fn then_xdg_config_home_and_then_the_home_directory() {
        let (config, _) = load_with(&env(&ENV[1..]), &files(ALL));
        assert_eq!(config.font_size, 11.0);
        let (config, _) = load_with(&env(&ENV[2..]), &files(ALL));
        assert_eq!(config.font_size, 12.0);
    }

    #[test]
    fn empty_variables_are_skipped() {
        let vars = [
            ("BAMBOO_CONFIG", ""),
            ("XDG_CONFIG_HOME", ""),
            ("HOME", "/home/me"),
        ];
        let (config, warnings) = load_with(&env(&vars), &files(ALL));
        assert_eq!(config.font_size, 12.0);
        assert!(warnings.is_empty());
    }

    #[test]
    fn a_missing_bamboo_config_warns_and_goes_on() {
        let present = &ALL[1..];
        let (config, warnings) = load_with(&env(ENV), &files(present));
        assert_eq!(config.font_size, 11.0);
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].line, None);
        assert_eq!(warnings[0].file, Some(PathBuf::from("/custom/my.conf")));
        assert!(warnings[0].to_string().starts_with("/custom/my.conf: "));
    }

    #[test]
    fn a_missing_file_in_the_usual_places_is_silent() {
        let (config, warnings) = load_with(&env(&ENV[1..]), &files(&[]));
        assert_eq!(config, Config::default());
        assert!(warnings.is_empty());
        let (config, warnings) = load_with(&env(&[]), &files(ALL));
        assert_eq!(config, Config::default());
        assert!(warnings.is_empty());
    }

    #[test]
    fn an_unreadable_file_warns_and_gives_the_defaults() {
        let read = |path: &Path| -> io::Result<String> {
            if path == Path::new("/custom/my.conf") {
                Err(io::Error::from(io::ErrorKind::InvalidData))
            } else {
                Ok("font-size = 12".to_string())
            }
        };
        let (config, warnings) = load_with(&env(ENV), &read);
        assert_eq!(
            config,
            Config::default(),
            "it does not fall back to another file"
        );
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].file, Some(PathBuf::from("/custom/my.conf")));
        assert!(warnings[0].message.starts_with("cannot read the file"));
    }

    #[test]
    fn warnings_of_the_file_come_after_those_of_the_search() {
        let present = [("/xdg/bamboo/bamboo.conf", "bogus = 1")];
        let (_, warnings) = load_with(&env(ENV), &files(&present));
        assert_eq!(warnings.len(), 2);
        assert_eq!(warnings[0].line, None);
        assert_eq!(warnings[1].line, Some(1));
    }

    // --- the text of the commands (R15, R17) ---

    #[test]
    fn the_default_template_reads_back_as_the_default_without_warnings() {
        let template = default_template();
        let (config, warnings) = parse(&template);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config, Config::default());
    }

    #[test]
    fn the_template_describes_every_key() {
        let template = default_template();
        for key in crate::keys::KEYS {
            assert!(template.contains(key.name), "{}", key.name);
            assert!(template.contains(key.description), "{}", key.name);
            assert!(template.contains(key.template), "{}", key.name);
        }
        assert!(template.starts_with("# Bamboo configuration."));
    }

    #[test]
    fn the_effective_default_reads_back_as_the_default() {
        let text = effective(&Config::default());
        let (config, warnings) = parse(&text);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config, Config::default());
        assert!(text.contains("font-size = 14\n"));
        assert!(text.contains("background = #1a1b26\n"));
        assert!(
            !text.lines().any(|line| line.starts_with("palette =")),
            "an unchanged palette prints no entries"
        );
    }

    #[test]
    fn the_effective_configuration_reads_back_as_the_same_one() {
        let (config, _) = parse(
            "font-size = 13.5\nfont-family = A\nfont-family = B\nbackground = #000000\n\
             cursor-color = #ff00ff\nwindow-padding-x = 20\ncursor-style = underline\n\
             cursor-blink = false\npalette = 4=#123456\npalette = 200=#abcdef\n",
        );
        let text = effective(&config);
        let (again, warnings) = parse(&text);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(again, config);
        assert!(text.contains("palette = 4=#123456\n"));
        assert!(text.contains("palette = 200=#abcdef\n"));
    }

    #[test]
    fn the_transparency_reads_back_and_is_in_the_template() {
        let (config, _) = parse("background-opacity = 0.8\nbackground-blur = true\n");
        let text = effective(&config);
        assert!(text.contains("background-opacity = 0.8\n"), "{text}");
        assert!(text.contains("background-blur = 20\n"), "{text}");
        assert_eq!(parse(&text).0, config);
        let default = effective(&Config::default());
        assert!(default.contains("background-blur = false\n"), "{default}");
        let template = crate::default_template();
        assert!(template.contains("\nbackground-opacity = 1\n"));
        assert!(template.contains("\nbackground-blur = false\n"));
    }

    // --- reload (H4.2: R1, R4, R5) ---

    #[test]
    fn the_candidate_paths_follow_the_order_of_priority() {
        assert_eq!(
            candidate_paths_with(&env(ENV)),
            [
                PathBuf::from("/custom/my.conf"),
                PathBuf::from("/xdg/bamboo/bamboo.conf"),
                PathBuf::from("/home/me/.config/bamboo/bamboo.conf"),
            ]
        );
        assert!(candidate_paths_with(&env(&[])).is_empty());
        let skipped = [("BAMBOO_CONFIG", ""), ("HOME", "/home/me")];
        assert_eq!(
            candidate_paths_with(&env(&skipped)),
            [PathBuf::from("/home/me/.config/bamboo/bamboo.conf")]
        );
    }

    #[test]
    fn reading_gives_the_file_that_exists() {
        let Loaded {
            config, warnings, ..
        } = read_config_with(&env(ENV), &files(ALL));
        assert_eq!(config.map(|config| config.font_size), Some(10.0));
        assert!(warnings.is_empty());
    }

    #[test]
    fn reading_gives_nothing_when_no_file_exists_so_the_caller_keeps_its_configuration() {
        let Loaded {
            config, warnings, ..
        } = read_config_with(&env(&ENV[1..]), &files(&[]));
        assert_eq!(config, None);
        assert!(warnings.is_empty());
        let Loaded {
            config, warnings, ..
        } = read_config_with(&env(ENV), &files(&[]));
        assert_eq!(config, None);
        assert_eq!(warnings.len(), 1, "the missing $BAMBOO_CONFIG is reported");
    }

    #[test]
    fn reading_gives_nothing_for_an_unreadable_file() {
        let read = |_: &Path| -> io::Result<String> {
            Err(io::Error::from(io::ErrorKind::PermissionDenied))
        };
        let Loaded {
            config, warnings, ..
        } = read_config_with(&env(ENV), &read);
        assert_eq!(config, None);
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn a_file_that_appears_with_more_priority_takes_over() {
        let Loaded { config, .. } = read_config_with(&env(ENV), &files(&ALL[1..]));
        assert_eq!(config.map(|config| config.font_size), Some(11.0));
        let Loaded { config, .. } = read_config_with(&env(ENV), &files(ALL));
        assert_eq!(config.map(|config| config.font_size), Some(10.0));
    }

    #[test]
    fn reading_keeps_the_warnings_of_the_lines() {
        let read = |_: &Path| -> io::Result<String> { Ok("font-size = 9\nbogus\n".to_string()) };
        let Loaded {
            config, warnings, ..
        } = read_config_with(&env(&ENV[2..]), &read);
        assert_eq!(config.map(|config| config.font_size), Some(9.0));
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].line, Some(2));
    }

    #[test]
    fn every_key_says_whether_it_applies_live() {
        let template = default_template();
        assert_eq!(
            template
                .matches("# Applied as soon as the file is saved.")
                .count(),
            crate::keys::KEYS.len()
        );
    }

    // --- clear errors (H4.3: R1, R2, R3, R5) ---

    fn only_warning(text: &str) -> String {
        let (_, warnings) = parse(text);
        assert_eq!(warnings.len(), 1, "{text}: {warnings:?}");
        warnings[0].message.clone()
    }

    #[test]
    fn a_wrong_value_names_the_key_the_value_and_what_the_key_accepts() {
        for (text, key, found) in [
            ("font-size = big", "font-size", "big"),
            ("font-size = 3", "font-size", "3"),
            ("background = red", "background", "red"),
            ("foreground = #12345", "foreground", "#12345"),
            ("cursor-color = 123456", "cursor-color", "123456"),
            ("palette = 256=#000000", "palette", "256=#000000"),
            ("palette = 1", "palette", "1"),
            ("palette = 1=blue", "palette", "1=blue"),
            ("window-padding-x = 257", "window-padding-x", "257"),
            ("window-padding-y = -1", "window-padding-y", "-1"),
            ("cursor-style = line", "cursor-style", "line"),
            ("cursor-blink = yes", "cursor-blink", "yes"),
        ] {
            let accepts = crate::keys::find(key).unwrap().values;
            assert_eq!(
                only_warning(text),
                format!("`{key}` expects {accepts}, found `{found}`"),
                "{text}"
            );
        }
    }

    #[test]
    fn the_blink_style_takes_blink_or_expand() {
        for (text, expected) in [
            ("cursor-blink-style = blink", BlinkStyle::Blink),
            ("cursor-blink-style = expand", BlinkStyle::Expand),
        ] {
            let (config, warnings) = parse(text);
            assert!(warnings.is_empty(), "{text}: {warnings:?}");
            assert_eq!(config.cursor_blink_style, expected, "{text}");
        }
        let (config, _) = parse("cursor-blink-style = expand\ncursor-blink-style =\n");
        assert_eq!(config.cursor_blink_style, BlinkStyle::Blink);
        assert_eq!(
            only_warning("cursor-blink-style = smooth"),
            "`cursor-blink-style` expects blink or expand, found `smooth`"
        );
    }

    #[test]
    fn font_features_take_a_list_of_tags() {
        let (config, warnings) = parse("font-features = -liga, +ss01, calt\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        let texts: Vec<_> = config.font_features.iter().map(|f| f.text()).collect();
        assert_eq!(texts, ["-liga", "ss01", "calt"]);
        let (config, _) = parse("font-features = -liga\nfont-features =\n");
        assert_eq!(config.font_features, Config::default().font_features);
        let (config, warnings) = parse("font-features = liga, nop\n");
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert_eq!(config.font_features, Config::default().font_features);
    }

    #[test]
    fn ligatures_at_the_cursor_take_break_or_keep() {
        for (text, expected) in [
            ("", LigaturesCursor::Keep),
            ("font-ligatures-cursor = keep", LigaturesCursor::Keep),
            ("font-ligatures-cursor = break", LigaturesCursor::Break),
        ] {
            let (config, warnings) = parse(text);
            assert!(warnings.is_empty(), "{text}: {warnings:?}");
            assert_eq!(config.font_ligatures_cursor, expected, "{text}");
        }
        let (config, _) = parse("font-ligatures-cursor = break\nfont-ligatures-cursor =\n");
        assert_eq!(config.font_ligatures_cursor, LigaturesCursor::Keep);
        let (config, warnings) = parse("font-ligatures-cursor = break\n");
        assert!(warnings.is_empty());
        assert_eq!(
            only_warning("font-ligatures-cursor = sometimes"),
            "`font-ligatures-cursor` expects break or keep, found `sometimes`"
        );
        assert_eq!(config.font_ligatures_cursor, LigaturesCursor::Break);
    }

    #[test]
    fn ligatures_at_the_cursor_read_back_and_are_in_the_template() {
        let (config, _) = parse("font-ligatures-cursor = break\n");
        let text = effective(&config);
        assert!(text.contains("font-ligatures-cursor = break\n"), "{text}");
        assert_eq!(parse(&text).0, config);
        assert!(effective(&Config::default()).contains("font-ligatures-cursor = keep\n"));
        assert!(crate::default_template().contains("\nfont-ligatures-cursor = keep\n"));
    }

    #[test]
    fn font_features_read_back_and_are_in_the_template() {
        let (config, _) = parse("font-features = -liga, -calt\n");
        let text = effective(&config);
        assert!(text.contains("font-features = -liga, -calt\n"), "{text}");
        assert_eq!(parse(&text).0, config);
        assert!(effective(&Config::default()).contains("font-features = calt, liga\n"));
        assert!(crate::default_template().contains("\nfont-features = calt, liga\n"));
    }

    #[test]
    fn the_blink_style_reads_back_and_is_in_the_template() {
        let (config, _) = parse("cursor-blink-style = expand\n");
        let text = effective(&config);
        assert!(text.contains("cursor-blink-style = expand\n"), "{text}");
        assert_eq!(parse(&text).0, config);
        assert!(effective(&Config::default()).contains("cursor-blink-style = blink\n"));
        assert!(crate::default_template().contains("\ncursor-blink-style = blink\n"));
    }

    #[test]
    fn the_opacity_takes_a_fraction_from_0_to_1() {
        for (text, expected) in [
            ("background-opacity = 0", 0.0),
            ("background-opacity = 0.8", 0.8),
            ("background-opacity = .5", 0.5),
            ("background-opacity = 1", 1.0),
        ] {
            let (config, warnings) = parse(text);
            assert!(warnings.is_empty(), "{text}: {warnings:?}");
            assert_eq!(config.background_opacity, expected, "{text}");
        }
        let (config, _) = parse("background-opacity = 0.5\nbackground-opacity =\n");
        assert_eq!(config.background_opacity, 1.0);
    }

    #[test]
    fn the_blur_takes_true_false_or_an_intensity() {
        for (text, expected) in [
            ("background-blur = false", 0),
            ("background-blur = true", 20),
            ("background-blur = 0", 0),
            ("background-blur = 30", 30),
            ("background-blur = 100", 100),
        ] {
            let (config, warnings) = parse(text);
            assert!(warnings.is_empty(), "{text}: {warnings:?}");
            assert_eq!(config.background_blur, expected, "{text}");
        }
        let (config, _) = parse("background-blur = 30\nbackground-blur =\n");
        assert_eq!(config.background_blur, 0);
    }

    #[test]
    fn the_transparency_keys_are_no_longer_silently_ignored() {
        assert_eq!(
            only_warning("background-opacity = 5"),
            "`background-opacity` expects a number from 0 to 1, found `5`"
        );
        assert_eq!(
            only_warning("background-blur = 500"),
            "`background-blur` expects true, false or a whole number from 0 to 100, found `500`"
        );
    }

    #[test]
    fn the_messages_read_like_the_examples_of_the_spec() {
        assert_eq!(
            only_warning("font-size = big"),
            "`font-size` expects a number from 4 to 128, found `big`"
        );
        assert_eq!(
            only_warning("cursor-style = line"),
            "`cursor-style` expects block, bar or underline, found `line`"
        );
    }

    #[test]
    fn an_unknown_key_close_to_a_real_one_proposes_it() {
        for (typed, key) in [
            ("font-sze", "font-size"),
            ("backgroud", "background"),
            ("cursor-colour", "cursor-color"),
            ("palete", "palette"),
            ("foregound", "foreground"),
            ("cursor-blnk", "cursor-blink"),
            ("window-pading-x", "window-padding-x"),
        ] {
            assert_eq!(
                only_warning(&format!("{typed} = 1")),
                format!("unknown key `{typed}`; did you mean `{key}`?")
            );
        }
    }

    #[test]
    fn an_unknown_key_far_from_all_proposes_nothing() {
        for typed in ["xyz", "fontsize-big-thing", "q", "wallpaper"] {
            assert_eq!(
                only_warning(&format!("{typed} = 1")),
                format!("unknown key `{typed}`")
            );
        }
    }

    #[test]
    fn a_key_that_is_documented_but_not_applied_is_neither_reported_nor_proposed() {
        let (_, warnings) = parse("keybind = cmd+shift+b=toggle_sidebar\nshell = zsh\n");
        assert!(warnings.is_empty());
        // A typo of one of them is not proposed either: only the applied keys are.
        assert_eq!(only_warning("shel = zsh"), "unknown key `shel`".to_string());
    }

    #[test]
    fn the_distance_of_edition_counts_insertions_removals_and_changes() {
        use crate::keys::distance;
        assert_eq!(distance("font-size", "font-size"), 0);
        assert_eq!(distance("font-sze", "font-size"), 1);
        assert_eq!(distance("font-sizee", "font-size"), 1);
        assert_eq!(distance("font-siza", "font-size"), 1);
        assert_eq!(distance("", "abc"), 3);
        assert_eq!(distance("abc", ""), 3);
        assert_eq!(distance("kitten", "sitting"), 3);
    }

    #[test]
    fn a_line_with_a_colon_instead_of_an_equals_sign_says_so() {
        assert_eq!(
            only_warning("font-size: 14"),
            "expected `key = value`, found `font-size: 14`: use `=` between the key and the value"
        );
        assert_eq!(
            only_warning("font-size"),
            "expected `key = value`, found `font-size`"
        );
    }

    #[test]
    fn every_error_carries_its_line_and_the_rest_is_still_applied() {
        let (config, warnings) = parse("font-sze = 12\nbackground = #000001\nfont-size = big\n");
        assert_eq!(config.background, Color::from_hex(1));
        let lines: Vec<_> = warnings.iter().map(|warning| warning.line).collect();
        assert_eq!(lines, [Some(1), Some(3)]);
    }

    #[test]
    fn the_file_is_named_in_the_warnings_of_its_lines() {
        let loaded = read_config_with(&env(ENV), &|_| Ok("font-sze = 1\n".to_string()));
        assert_eq!(loaded.path, Some(PathBuf::from("/custom/my.conf")));
        assert_eq!(loaded.warnings.len(), 1);
        assert_eq!(
            loaded.warnings[0].to_string(),
            "/custom/my.conf:1: unknown key `font-sze`; did you mean `font-size`?"
        );
    }

    #[test]
    fn the_loaded_path_is_the_file_that_was_read_or_nothing() {
        assert_eq!(
            read_config_with(&env(ENV), &files(&ALL[1..])).path,
            Some(PathBuf::from("/xdg/bamboo/bamboo.conf"))
        );
        assert_eq!(read_config_with(&env(ENV), &files(&[])).path, None);
        let unreadable =
            |_: &Path| -> io::Result<String> { Err(io::Error::from(io::ErrorKind::InvalidData)) };
        let loaded = read_config_with(&env(ENV), &unreadable);
        assert_eq!(loaded.path, Some(PathBuf::from("/custom/my.conf")));
        assert_eq!(loaded.config, None);
    }

    #[test]
    fn a_warning_without_a_file_prints_as_before() {
        let (_, warnings) = parse("bogus\n");
        assert!(warnings[0].to_string().starts_with("line 1: "));
    }

    #[test]
    fn the_weights_take_a_name_or_a_number_from_1_to_1000() {
        for (text, expected) in [
            ("thin", 100),
            ("regular", 400),
            ("semibold", 600),
            ("black", 900),
            ("1", 1),
            ("550", 550),
            ("1000", 1000),
        ] {
            let (config, warnings) = parse(&format!(
                "font-weight = {text}\nfont-weight-bold = {text}\n"
            ));
            assert!(warnings.is_empty(), "{text}: {warnings:?}");
            assert_eq!(
                (config.font_weight, config.font_weight_bold),
                (expected, expected)
            );
        }
        let (config, _) = parse(
            "font-weight = light\nfont-weight-bold = 800\nfont-weight =\nfont-weight-bold =\n",
        );
        assert_eq!((config.font_weight, config.font_weight_bold), (400, 700));
    }

    #[test]
    fn a_weight_out_of_range_warns_and_keeps_the_value() {
        for text in ["0", "1001", "-5", "3.5", "heavy", "Bold", "NaN"] {
            let (config, warnings) = parse(&format!("font-weight = light\nfont-weight = {text}\n"));
            assert_eq!(config.font_weight, 300, "{text}");
            assert_eq!(warnings.len(), 1, "{text}");
            assert_eq!(
                warnings[0].message,
                format!(
                    "`font-weight` expects a weight name or a whole number from 1 to 1000, found `{text}`"
                )
            );
        }
    }

    #[test]
    fn the_line_height_and_the_letter_spacing_take_numbers_in_range() {
        let (config, warnings) = parse("line-height = 1.2\nletter-spacing = -1.5\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!((config.line_height, config.letter_spacing), (1.2, -1.5));
        for (text, key) in [
            ("line-height = 0.4", "line-height"),
            ("line-height = 3.1", "line-height"),
            ("line-height = tall", "line-height"),
            ("line-height = NaN", "line-height"),
            ("letter-spacing = -10.1", "letter-spacing"),
            ("letter-spacing = 51", "letter-spacing"),
            ("letter-spacing = inf", "letter-spacing"),
        ] {
            let (config, warnings) = parse(&format!("{text}\n"));
            assert_eq!(warnings.len(), 1, "{text}");
            assert!(
                warnings[0].message.starts_with(&format!("`{key}` expects")),
                "{text}"
            );
            assert_eq!(config, Config::default(), "{text}");
        }
        let (config, _) =
            parse("line-height = 2\nletter-spacing = 3\nline-height =\nletter-spacing =\n");
        assert_eq!((config.line_height, config.letter_spacing), (1.0, 0.0));
    }

    #[test]
    fn the_metrics_and_weights_read_back_and_are_in_the_template() {
        let (config, _) = parse(
            "font-weight = light\nfont-weight-bold = 650\nline-height = 1.25\nletter-spacing = -0.5\n",
        );
        let text = effective(&config);
        for line in [
            "font-weight = light\n",
            "font-weight-bold = 650\n",
            "line-height = 1.25\n",
            "letter-spacing = -0.5\n",
        ] {
            assert!(text.contains(line), "{text}");
        }
        assert_eq!(parse(&text).0, config);
        let template = default_template();
        for line in [
            "\nfont-weight = regular\n",
            "\nfont-weight-bold = bold\n",
            "\nline-height = 1\n",
            "\nletter-spacing = 0\n",
        ] {
            assert!(template.contains(line), "{line}");
        }
    }

    #[test]
    fn the_scrollback_takes_a_whole_number_of_lines() {
        for (text, expected) in [
            ("scrollback-lines = 0", 0),
            ("scrollback-lines = 50", 50),
            ("scrollback-lines = 1000000", 1_000_000),
        ] {
            let (config, warnings) = parse(text);
            assert!(warnings.is_empty(), "{text}: {warnings:?}");
            assert_eq!(config.scrollback_lines, expected, "{text}");
        }
        for text in [
            "scrollback-lines = 1000001",
            "scrollback-lines = -1",
            "scrollback-lines = 2.5",
            "scrollback-lines = lots",
        ] {
            let (config, warnings) = parse(&format!("scrollback-lines = 50\n{text}\n"));
            assert_eq!(warnings.len(), 1, "{text}");
            assert_eq!(
                warnings[0].message,
                format!(
                    "`scrollback-lines` expects a whole number from 0 to 1000000, found `{}`",
                    text.trim_start_matches("scrollback-lines = ")
                )
            );
            assert_eq!(config.scrollback_lines, 50, "the value stays");
        }
        let (config, _) = parse("scrollback-lines = 7\nscrollback-lines =\n");
        assert_eq!(config.scrollback_lines, 10_000);
    }

    #[test]
    fn the_scrollback_limit_takes_a_size() {
        for (text, expected) in [
            ("scrollback-limit = 10MB", 10 << 20),
            ("scrollback-limit = 512kb", 512 << 10),
            ("scrollback-limit = 512Kb", 512 << 10),
            ("scrollback-limit = 1GB", 1 << 30),
            ("scrollback-limit = 4GB", 4 << 30),
            ("scrollback-limit = 1048576", 1 << 20),
            ("scrollback-limit = 100B", 100),
            ("scrollback-limit = 2 MB", 2 << 20),
            ("scrollback-limit = 0", 0),
            ("scrollback-limit = 0MB", 0),
        ] {
            let (config, warnings) = parse(text);
            assert!(warnings.is_empty(), "{text}: {warnings:?}");
            assert_eq!(config.scrollback_limit, expected, "{text}");
        }
        for text in [
            "scrollback-limit = 4097MB",
            "scrollback-limit = 5GB",
            "scrollback-limit = -1",
            "scrollback-limit = 1.5MB",
            "scrollback-limit = MB",
            "scrollback-limit = 10TB",
            "scrollback-limit = lots",
            "scrollback-limit = 99999999999999999999GB",
        ] {
            let (config, warnings) = parse(&format!("scrollback-limit = 1MB\n{text}\n"));
            assert_eq!(warnings.len(), 1, "{text}: {warnings:?}");
            assert!(
                warnings[0]
                    .to_string()
                    .contains("`scrollback-limit` expects a size from 0 to 4GB"),
                "{}",
                warnings[0]
            );
            assert_eq!(config.scrollback_limit, 1 << 20, "the value stays");
        }
        let (config, _) = parse("scrollback-limit = 7\nscrollback-limit =\n");
        assert_eq!(config.scrollback_limit, 10 << 20);
    }

    #[test]
    fn the_scrollback_limit_reads_back_with_its_largest_exact_unit() {
        for (text, shown) in [
            ("10MB", "10MB"),
            ("1024KB", "1MB"),
            ("1048577", "1048577B"),
            ("1536KB", "1536KB"),
            ("4GB", "4GB"),
            ("0", "0"),
        ] {
            let (config, _) = parse(&format!("scrollback-limit = {text}\n"));
            let out = effective(&config);
            assert!(
                out.contains(&format!("scrollback-limit = {shown}\n")),
                "{text}: {out}"
            );
            assert_eq!(parse(&out).0, config, "{text}");
        }
        assert!(default_template().contains("\nscrollback-limit = 10MB\n"));
    }

    #[test]
    fn the_scrollback_reads_back_and_is_in_the_template() {
        let (config, _) = parse("scrollback-lines = 250\n");
        let text = effective(&config);
        assert!(text.contains("scrollback-lines = 250\n"), "{text}");
        assert_eq!(parse(&text).0, config);
        assert!(default_template().contains("\nscrollback-lines = 10000\n"));
    }

    #[test]
    fn the_paste_warning_takes_a_whole_number_of_lines() {
        for (text, expected) in [
            ("paste-warn-lines = 0", 0),
            ("paste-warn-lines = 5", 5),
            ("paste-warn-lines = 1000000", 1_000_000),
        ] {
            let (config, warnings) = parse(text);
            assert!(warnings.is_empty(), "{text}: {warnings:?}");
            assert_eq!(config.paste_warn_lines, expected, "{text}");
        }
        for text in [
            "paste-warn-lines = 1000001",
            "paste-warn-lines = -1",
            "paste-warn-lines = 1.5",
            "paste-warn-lines = yes",
        ] {
            let (config, warnings) = parse(&format!("paste-warn-lines = 5\n{text}\n"));
            assert_eq!(warnings.len(), 1, "{text}");
            assert_eq!(config.paste_warn_lines, 5, "the value stays");
        }
        let (config, _) = parse("paste-warn-lines = 7\npaste-warn-lines =\n");
        assert_eq!(config.paste_warn_lines, 2);
        let (config, _) = parse("paste-warn-lines = 9\n");
        let text = effective(&config);
        assert!(text.contains("paste-warn-lines = 9\n"), "{text}");
        assert_eq!(parse(&text).0, config);
        assert!(default_template().contains("\npaste-warn-lines = 2\n"));
    }

    // --- search colors (H11.1: R13) ---

    #[test]
    fn the_search_colors_have_defaults_and_read_back() {
        let config = Config::default();
        assert_eq!(config.search_background(), config.palette[3]);
        assert_eq!(config.search_current_background, Color::from_hex(0xff9e64));
        let (config, warnings) =
            parse("search-background = #112233\nsearch-current-background = #445566\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.search_background(), Color::from_hex(0x112233));
        assert_eq!(config.search_current_background, Color::from_hex(0x445566));
        let text = effective(&config);
        assert!(text.contains("search-background = #112233\n"), "{text}");
        assert!(
            text.contains("search-current-background = #445566\n"),
            "{text}"
        );
        assert_eq!(parse(&text).0, config);
        assert_eq!(
            only_warning("search-background = yellow"),
            "`search-background` expects #rrggbb, found `yellow`"
        );
        let (config, _) =
            parse("search-current-background = #445566\nsearch-current-background =\n");
        assert_eq!(config.search_current_background, Color::from_hex(0xff9e64));
        let template = default_template();
        assert!(template.contains("# search-background = #e0af68\n"));
        assert!(template.contains("\nsearch-current-background = #ff9e64\n"));
    }

    #[test]
    fn the_selection_background_is_a_color_that_reads_back_and_is_not_pending() {
        let (config, warnings) = parse("selection-background = #33467c\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            config.selection_background(),
            crate::Color::from_hex(0x33467c)
        );
        let text = effective(&config);
        assert!(text.contains("selection-background = #33467c\n"), "{text}");
        assert_eq!(parse(&text).0, config);
        assert!(default_template().contains("# selection-background = #33467c"));

        let (config, warnings) =
            parse("selection-background = #33467c\nselection-background = blue?\n");
        assert_eq!(warnings.len(), 1);
        assert_eq!(
            config.selection_background(),
            crate::Color::from_hex(0x33467c)
        );
        let (config, _) = parse("selection-background = #33467c\nselection-background =\n");
        assert_eq!(config.selection_background, None);
        assert!(!crate::keys::PENDING.contains(&"selection-background"));
    }

    // --- keybind (H7.2) ---

    fn bind_of(text: &str) -> KeybindEntry {
        bamboo_input::parse_keybind(text).unwrap().unwrap()
    }

    #[test]
    fn the_lines_of_keybind_pile_up_in_order() {
        let (config, warnings) = parse(
            "keybind = cmd+j=copy\nkeybind = cmd+k=unbind\nkeybind = clear\nkeybind = cmd+l=paste\n",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            config.keybinds,
            [
                bind_of("cmd+j=copy"),
                bind_of("cmd+k=unbind"),
                KeybindEntry::Clear,
                bind_of("cmd+l=paste"),
            ]
        );
    }

    #[test]
    fn keybind_without_a_value_goes_back_to_the_defaults() {
        let (config, warnings) = parse("keybind = cmd+j=copy\nkeybind =\nkeybind = cmd+l=paste\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.keybinds, [bind_of("cmd+l=paste")]);
    }

    #[test]
    fn a_bad_keybind_warns_with_the_reason_and_the_rest_applies() {
        let (config, warnings) = parse(
            "keybind = cmd+foo=copy\nkeybind = cmd+j=copi\nkeybind = hyper+j=copy\n\
             keybind = cmd+j=copy:1\nkeybind = nonsense\nkeybind = cmd+j=send_text:\\e\n\
             keybind = cmd+j=paste\nfont-size = 20\n",
        );
        assert_eq!(
            messages(&warnings),
            [
                "line 1: `keybind`: unknown key `foo` in `cmd+foo=copy`",
                "line 2: `keybind`: unknown action `copi`; did you mean `copy`? in `cmd+j=copi`",
                "line 3: `keybind`: unknown modifier `hyper` in `hyper+j=copy`",
                "line 4: `keybind`: `copy` takes no argument in `cmd+j=copy:1`",
                "line 5: `keybind`: expected `shortcut=action` in `nonsense`",
                "line 6: `keybind`: unknown escape `\\e` in the text; use `\\xNN`, `\\n`, `\\r`, `\\t` or `\\\\` in `cmd+j=send_text:\\e`",
            ]
        );
        assert_eq!(config.keybinds, [bind_of("cmd+j=paste")]);
        assert_eq!(config.font_size, 20.0);
    }

    #[test]
    fn actions_of_later_increments_and_sequences_are_accepted_and_do_nothing() {
        let (config, warnings) = parse(
            "keybind = cmd+shift+l=move_sidebar:left\nkeybind = ctrl+a>c=select_all\n\
             keybind = cmd+q=quit\nkeybind-sequence-timeout = 500ms\n",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(config.keybinds.is_empty());
    }

    #[test]
    fn two_actions_for_one_shortcut_warn_and_the_last_wins() {
        let (config, warnings) =
            parse("keybind = cmd+j=copy\nfont-size = 14\nkeybind = CMD+J=paste\n");
        assert_eq!(
            messages(&warnings),
            [
                "line 3: `keybind`: `cmd+j` is already bound to `copy` at line 1; `paste` replaces it"
            ]
        );
        assert_eq!(
            config.keybinds,
            [bind_of("cmd+j=copy"), bind_of("cmd+j=paste")]
        );
    }

    #[test]
    fn what_is_not_a_conflict_does_not_warn() {
        for text in [
            // The same action again.
            "keybind = cmd+j=copy\nkeybind = cmd+j=copy\n",
            // A default is replaced: that is what the line is for.
            "keybind = cmd+c=paste\n",
            // An unbind after a bind, and a bind after an unbind.
            "keybind = cmd+j=copy\nkeybind = cmd+j=unbind\nkeybind = cmd+j=paste\n",
            // After a clear nothing was bound before.
            "keybind = cmd+j=copy\nkeybind = clear\nkeybind = cmd+j=paste\n",
            // After the reset line.
            "keybind = cmd+j=copy\nkeybind =\nkeybind = cmd+j=paste\n",
            // Different shortcuts.
            "keybind = cmd+j=copy\nkeybind = cmd+shift+j=paste\n",
        ] {
            let (_, warnings) = parse(text);
            assert!(warnings.is_empty(), "{text:?}: {warnings:?}");
        }
    }

    #[test]
    fn a_conflict_across_files_names_the_file_of_the_first_line() {
        let loaded = load_path_with(
            Path::new("/c/main.conf"),
            &env(&[]),
            &files(&[
                (
                    "/c/main.conf",
                    "keybind = cmd+j=copy\ninclude = more.conf\n",
                ),
                (
                    "/c/more.conf",
                    "\nkeybind = cmd+j=paste\nkeybind = cmd+k=unbind\n",
                ),
            ]),
        );
        assert_eq!(
            messages(&loaded.warnings),
            [
                "/c/more.conf:2: `keybind`: `cmd+j` is already bound to `copy` at /c/main.conf:1; `paste` replaces it"
            ]
        );
        assert_eq!(
            loaded.config.unwrap().keybinds,
            [
                bind_of("cmd+j=copy"),
                bind_of("cmd+j=paste"),
                bind_of("cmd+k=unbind")
            ]
        );
    }

    #[test]
    fn show_config_writes_the_lines_in_order_and_they_read_back_the_same() {
        let (config, _) = parse(
            "keybind = Cmd+Shift+Plus=increase_font_size\nkeybind = clear\nkeybind = alt+return=unbind\n",
        );
        let shown = effective(&config);
        assert!(
            shown.contains(
                "keybind = cmd+shift+plus=increase_font_size\nkeybind = clear\nkeybind = alt+enter=unbind\n"
            ),
            "{shown}"
        );
        let (again, warnings) = parse(&shown);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(again.keybinds, config.keybinds);
        assert!(effective(&Config::default()).contains("# keybind =\n"));
    }

    #[test]
    fn the_template_has_keybind_and_it_reads_as_a_comment() {
        let template = default_template();
        assert!(template.contains("# keybind = cmd+k=unbind"));
        assert!(template.contains("# keybind = cmd+g=send_text:git status\\n\n"));
        let (config, warnings) = parse(&template);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(config.keybinds.is_empty());
        assert!(!crate::keys::PENDING.contains(&"keybind"));
    }

    // --- sequences (H7.3) ---

    fn steps_of(text: &str) -> Vec<bamboo_input::Trigger> {
        bamboo_input::parse_sequence(text).unwrap()
    }

    #[test]
    fn a_sequence_is_kept_with_its_steps() {
        let (config, warnings) = parse("keybind = ctrl+a>c=copy\nkeybind = ctrl+a>b>x=unbind\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            config.keybinds,
            [bind_of("ctrl+a>c=copy"), bind_of("ctrl+a>b>x=unbind")]
        );
        assert_eq!(steps_of("ctrl+a>c").len(), 2);
        assert!(
            effective(&config).contains("keybind = ctrl+a>c=copy\nkeybind = ctrl+a>b>x=unbind\n")
        );
    }

    #[test]
    fn a_sequence_with_a_bad_step_warns() {
        let (config, warnings) = parse("keybind = ctrl+a>nonsense=copy\nkeybind = ctrl+a>=copy\n");
        assert_eq!(
            messages(&warnings),
            [
                "line 1: `keybind`: unknown key `nonsense` in `ctrl+a>nonsense=copy`",
                "line 2: `keybind`: no key after the modifiers in `ctrl+a>=copy`",
            ]
        );
        assert!(config.keybinds.is_empty());
    }

    #[test]
    fn a_shortcut_and_a_sequence_that_start_alike_conflict_both_ways() {
        let (config, warnings) = parse("keybind = ctrl+a=copy\nkeybind = ctrl+a>c=paste\n");
        assert_eq!(
            messages(&warnings),
            [
                "line 2: `keybind`: `ctrl+a>c` conflicts with `ctrl+a`, bound to `copy` at line 1; the last one wins"
            ]
        );
        assert_eq!(
            config.keybinds.len(),
            2,
            "the file keeps both lines; the table keeps the last"
        );
        let (_, warnings) = parse("keybind = ctrl+a>c=paste\nkeybind = ctrl+a=copy\n");
        assert_eq!(
            messages(&warnings),
            [
                "line 2: `keybind`: `ctrl+a` conflicts with `ctrl+a>c`, bound to `paste` at line 1; the last one wins"
            ]
        );
    }

    #[test]
    fn sequences_with_different_starts_or_the_same_action_do_not_conflict() {
        for text in [
            "keybind = ctrl+a>c=copy\nkeybind = ctrl+a>d=paste\n",
            "keybind = ctrl+a>c=copy\nkeybind = ctrl+b>c=paste\n",
            "keybind = ctrl+a>c=copy\nkeybind = ctrl+a>c=copy\n",
            "keybind = ctrl+a>c=copy\nkeybind = ctrl+a>c=unbind\nkeybind = ctrl+a=paste\n",
            "keybind = ctrl+a>c=copy\nkeybind = ctrl+a=unbind\nkeybind = ctrl+a=paste\n",
            "keybind = ctrl+a>c=copy\nkeybind = clear\nkeybind = ctrl+a=paste\n",
        ] {
            let (_, warnings) = parse(text);
            assert!(warnings.is_empty(), "{text:?}: {warnings:?}");
        }
    }

    #[test]
    fn what_a_later_line_replaces_does_not_conflict_again() {
        // The third line clashes with the second only: the first one is gone by then.
        let (_, warnings) =
            parse("keybind = ctrl+a>b=copy\nkeybind = ctrl+a=paste\nkeybind = ctrl+a=search\n");
        assert_eq!(
            messages(&warnings),
            [
                "line 2: `keybind`: `ctrl+a` conflicts with `ctrl+a>b`, bound to `copy` at line 1; the last one wins",
                "line 3: `keybind`: `ctrl+a` is already bound to `paste` at line 2; `search` replaces it",
            ]
        );
    }

    // --- sidebar-animation (H9.2: R7) ---

    #[test]
    fn the_sidebar_animation_reads_a_duration_up_to_two_seconds() {
        assert_eq!(Config::default().sidebar_animation.as_millis(), 150);
        for (text, ms) in [("0", 0), ("300ms", 300), ("1s", 1000), ("2s", 2000)] {
            let (config, warnings) = parse(&format!("sidebar-animation = {text}\n"));
            assert!(warnings.is_empty(), "{text}: {warnings:?}");
            assert_eq!(config.sidebar_animation.as_millis(), ms, "{text}");
        }
        let (config, warnings) = parse("sidebar-animation = 3s\n");
        assert_eq!(warnings.len(), 1);
        assert_eq!(config.sidebar_animation.as_millis(), 150);
    }

    // --- sidebar-visible (H9.8: R1) ---

    #[test]
    fn the_sidebar_can_be_hidden() {
        assert!(Config::default().sidebar_visible);
        let (config, warnings) = parse("sidebar-visible = false\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(!config.sidebar_visible);
        let text = "sidebar-visible = false\nsidebar-visible = hidden";
        assert_eq!(
            only_warning(text),
            "`sidebar-visible` expects true or false, found `hidden`"
        );
        assert!(!parse(text).0.sidebar_visible);
        assert!(
            parse("sidebar-visible = false\nsidebar-visible =\n")
                .0
                .sidebar_visible
        );
        assert!(effective(&config).contains("sidebar-visible = false\n"));
        assert!(default_template().contains("\nsidebar-visible = true\n"));
        assert!(!crate::keys::PENDING.contains(&"sidebar-visible"));
    }

    // --- keybind-sequence-timeout (H7.3: R13) ---

    #[test]
    fn the_sequence_timeout_reads_milliseconds_and_seconds() {
        let timeout = |text: &str| {
            let (config, warnings) = parse(&format!("keybind-sequence-timeout = {text}\n"));
            assert!(warnings.is_empty(), "{text}: {warnings:?}");
            config.keybind_sequence_timeout
        };
        assert_eq!(Config::default().keybind_sequence_timeout.as_millis(), 1000);
        assert_eq!(timeout("500ms").as_millis(), 500);
        assert_eq!(timeout("500").as_millis(), 500);
        assert_eq!(timeout("2s").as_millis(), 2000);
        assert_eq!(timeout("2S").as_millis(), 2000);
        assert_eq!(timeout("1 s").as_millis(), 1000);
        assert_eq!(timeout("0").as_millis(), 0);
        assert_eq!(timeout("60s").as_millis(), 60_000);
        assert_eq!(timeout("60000ms").as_millis(), 60_000);
    }

    #[test]
    fn a_bad_sequence_timeout_warns_and_keeps_the_default() {
        for text in ["61s", "60001ms", "-1s", "1.5s", "fast", "1m", "ms", "s"] {
            let (config, warnings) = parse(&format!("keybind-sequence-timeout = {text}\n"));
            assert_eq!(warnings.len(), 1, "{text}");
            assert!(
                warnings[0]
                    .message
                    .starts_with("`keybind-sequence-timeout` expects a duration"),
                "{}",
                warnings[0].message
            );
            assert_eq!(config.keybind_sequence_timeout.as_millis(), 1000, "{text}");
        }
    }

    #[test]
    fn the_sequence_timeout_shows_in_the_biggest_exact_unit_and_resets() {
        for (text, shown) in [
            ("500ms", "500ms"),
            ("1000ms", "1s"),
            ("2s", "2s"),
            ("1500", "1500ms"),
            ("0", "0"),
        ] {
            let (config, _) = parse(&format!("keybind-sequence-timeout = {text}\n"));
            let output = effective(&config);
            assert!(
                output.contains(&format!("keybind-sequence-timeout = {shown}\n")),
                "{text}: {output}"
            );
            let (again, warnings) = parse(&output);
            assert!(warnings.is_empty(), "{warnings:?}");
            assert_eq!(
                again.keybind_sequence_timeout,
                config.keybind_sequence_timeout
            );
        }
        let (config, warnings) =
            parse("keybind-sequence-timeout = 5s\nkeybind-sequence-timeout =\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.keybind_sequence_timeout.as_millis(), 1000);
        assert!(default_template().contains("keybind-sequence-timeout = 1000ms"));
        assert!(!crate::keys::PENDING.contains(&"keybind-sequence-timeout"));
    }

    // --- send_text (H7.4) ---

    fn text_of(bytes: &[u8]) -> KeybindEntry {
        KeybindEntry::Directive(bamboo_input::Directive::Bind(
            steps_of("cmd+j"),
            bamboo_input::Action::SendText(bytes.into()),
        ))
    }

    #[test]
    fn a_send_text_line_applies_like_any_shortcut() {
        let (config, warnings) = parse(
            "keybind = cmd+j=send_text: ls -la\\n\n\
             keybind = ctrl+a>g=send_text:git status\\n\n\
             keybind = cmd+backspace=send_text:\\x1b[A\n",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            config.keybinds,
            [
                text_of(b" ls -la\n"),
                KeybindEntry::Directive(bamboo_input::Directive::Bind(
                    steps_of("ctrl+a>g"),
                    bamboo_input::Action::SendText(b"git status\n".as_slice().into()),
                )),
                KeybindEntry::Directive(bamboo_input::Directive::Bind(
                    steps_of("cmd+backspace"),
                    bamboo_input::Action::SendText(b"\x1b[A".as_slice().into()),
                )),
            ]
        );
    }

    #[test]
    fn send_text_conflicts_by_its_bytes() {
        let (config, warnings) =
            parse("keybind = cmd+j=send_text:a\\n\nkeybind = cmd+j=send_text:a\\x0a\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.keybinds, [text_of(b"a\n"), text_of(b"a\n")]);
        let (config, warnings) =
            parse("keybind = cmd+j=send_text:a\nkeybind = cmd+j=send_text:b\n");
        assert_eq!(
            messages(&warnings),
            [
                "line 2: `keybind`: `cmd+j` is already bound to `send_text:a` at line 1; `send_text:b` replaces it"
            ]
        );
        assert_eq!(config.keybinds, [text_of(b"a"), text_of(b"b")]);
    }

    #[test]
    fn send_text_mistakes_warn_in_their_line() {
        let (config, warnings) = parse(
            "keybind = cmd+j=send_text:\nkeybind = cmd+j=send_text:\\x1\nkeybind = cmd+j=send_text:a\\\n\
             keybind = cmd+j=send_text:ok\n",
        );
        assert_eq!(
            messages(&warnings),
            [
                "line 1: `keybind`: `send_text` needs some text in `cmd+j=send_text:`",
                "line 2: `keybind`: `\\x` needs two hex digits in `cmd+j=send_text:\\x1`",
                "line 3: `keybind`: the text ends in a lone `\\` in `cmd+j=send_text:a\\`",
            ]
        );
        assert_eq!(config.keybinds, [text_of(b"ok")]);
    }

    #[test]
    fn show_config_writes_send_text_so_it_reads_back_the_same() {
        let texts: [&[u8]; 5] = [
            b"git status\n",
            b"ls ",
            b"echo # not a comment #",
            "año → \x1b\\".as_bytes(),
            b"\xff\x00\t",
        ];
        for bytes in texts {
            let config = Config {
                keybinds: vec![text_of(bytes)],
                ..Config::default()
            };
            let shown = effective(&config);
            let (again, warnings) = parse(&shown);
            assert!(warnings.is_empty(), "{warnings:?}");
            assert_eq!(again.keybinds, config.keybinds, "{shown}");
        }
        let config = Config {
            keybinds: vec![text_of(b"git status\n")],
            ..Config::default()
        };
        assert!(effective(&config).contains("keybind = cmd+j=send_text:git status\\n\n"));
    }

    // --- toggle_fullscreen (H7.7) ---

    #[test]
    fn toggle_fullscreen_is_an_action_like_any_other() {
        let (config, warnings) = parse(
            "keybind = cmd+enter=toggle_fullscreen\nkeybind = cmd+ctrl+f=unbind\n\
             keybind = ctrl+a>f=toggle_fullscreen\n",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            config.keybinds,
            [
                bind_of("cmd+enter=toggle_fullscreen"),
                bind_of("cmd+ctrl+f=unbind"),
                bind_of("ctrl+a>f=toggle_fullscreen"),
            ]
        );
        let (_, warnings) = parse("keybind = cmd+j=toggle_fullscreen:1\n");
        assert_eq!(
            messages(&warnings),
            [
                "line 1: `keybind`: `toggle_fullscreen` takes no argument in `cmd+j=toggle_fullscreen:1`"
            ]
        );
    }

    // --- new_tab (H8.1: R1) ---

    #[test]
    fn new_tab_is_an_action_like_any_other() {
        let (config, warnings) = parse(
            "keybind = cmd+t=unbind\nkeybind = cmd+shift+t=new_tab\nkeybind = ctrl+a>c=new_tab\n",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            config.keybinds,
            [
                bind_of("cmd+t=unbind"),
                bind_of("cmd+shift+t=new_tab"),
                bind_of("ctrl+a>c=new_tab"),
            ]
        );
        let (config, warnings) = parse("keybind = cmd+w=unbind\nkeybind = ctrl+a>x=close_tab\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            config.keybinds,
            [bind_of("cmd+w=unbind"), bind_of("ctrl+a>x=close_tab")]
        );
        let (_, warnings) = parse("keybind = cmd+j=new_tab:2\n");
        assert_eq!(
            messages(&warnings),
            ["line 1: `keybind`: `new_tab` takes no argument in `cmd+j=new_tab:2`"]
        );
    }

    // --- renaming tabs (H8.5: R2) ---

    #[test]
    fn rename_tab_is_an_action_like_any_other() {
        let (config, warnings) =
            parse("keybind = ctrl+a>r=rename_tab\nkeybind = cmd+shift+r=unbind\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            config.keybinds,
            [
                bind_of("ctrl+a>r=rename_tab"),
                bind_of("cmd+shift+r=unbind")
            ]
        );
    }

    // --- switching tabs (H8.3: R1, R2) ---

    #[test]
    fn switching_tabs_are_actions_like_any_other() {
        let (config, warnings) = parse(
            "keybind = ctrl+tab=next_tab\nkeybind = ctrl+shift+tab=previous_tab\n\
             keybind = ctrl+a>3=goto_tab:3\nkeybind = cmd+9=unbind\n",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            config.keybinds,
            [
                bind_of("ctrl+tab=next_tab"),
                bind_of("ctrl+shift+tab=previous_tab"),
                bind_of("ctrl+a>3=goto_tab:3"),
                bind_of("cmd+9=unbind"),
            ]
        );
        let (_, warnings) = parse("keybind = cmd+j=goto_tab:0\nkeybind = cmd+k=next_tab:1\n");
        assert_eq!(
            messages(&warnings),
            [
                "line 1: `keybind`: `goto_tab` needs a tab number from 1, as in `goto_tab:3` in `cmd+j=goto_tab:0`",
                "line 2: `keybind`: `next_tab` takes no argument in `cmd+k=next_tab:1`",
            ]
        );
    }

    // --- peeking at the sidebar (H9.7: R1, R2) ---

    #[test]
    fn peek_sidebar_is_an_action_like_any_other() {
        let (config, warnings) =
            parse("keybind = ctrl+a>p=peek_sidebar\nkeybind = cmd+shift+p=unbind\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            config.keybinds,
            [
                bind_of("ctrl+a>p=peek_sidebar"),
                bind_of("cmd+shift+p=unbind"),
            ]
        );
    }

    // --- switching windows (H9.5: R1, R2) ---

    #[test]
    fn switching_windows_are_actions_like_any_other() {
        let (config, warnings) = parse(
            "keybind = ctrl+a>w=next_workspace\nkeybind = ctrl+a>q=previous_workspace\n\
             keybind = ctrl+a>3=goto_workspace:3\nkeybind = cmd+ctrl+9=unbind\n",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            config.keybinds,
            [
                bind_of("ctrl+a>w=next_workspace"),
                bind_of("ctrl+a>q=previous_workspace"),
                bind_of("ctrl+a>3=goto_workspace:3"),
                bind_of("cmd+ctrl+9=unbind"),
            ]
        );
        let (_, warnings) =
            parse("keybind = cmd+j=goto_workspace:0\nkeybind = cmd+k=next_workspace:1\n");
        assert_eq!(
            messages(&warnings),
            [
                "line 1: `keybind`: `goto_workspace` needs a window number from 1, as in `goto_workspace:3` in `cmd+j=goto_workspace:0`",
                "line 2: `keybind`: `next_workspace` takes no argument in `cmd+k=next_workspace:1`",
            ]
        );
    }

    // --- notice-duration (H7.8: R13) ---

    #[test]
    fn the_notice_duration_reads_its_units_and_its_range() {
        assert_eq!(Config::default().notice_duration.as_millis(), 500);
        for (text, ms) in [
            ("0", 0),
            ("250", 250),
            ("750ms", 750),
            ("2s", 2000),
            ("10s", 10_000),
        ] {
            let (config, warnings) = parse(&format!("notice-duration = {text}\n"));
            assert!(warnings.is_empty(), "{text}: {warnings:?}");
            assert_eq!(config.notice_duration.as_millis(), ms, "{text}");
        }
        for text in ["11s", "10001", "-1", "fast", "1m"] {
            let (config, warnings) = parse(&format!("notice-duration = {text}\n"));
            assert_eq!(warnings.len(), 1, "{text}");
            assert!(
                warnings[0].message.starts_with("`notice-duration` expects"),
                "{text}: {}",
                warnings[0].message
            );
            assert_eq!(config.notice_duration.as_millis(), 500, "{text}");
        }
    }

    #[test]
    fn the_notice_duration_shows_reads_back_and_is_in_the_template() {
        for (text, shown) in [("500", "500ms"), ("2000ms", "2s"), ("0", "0")] {
            let (config, _) = parse(&format!("notice-duration = {text}\n"));
            let output = effective(&config);
            assert!(
                output.contains(&format!("notice-duration = {shown}\n")),
                "{text}: {output}"
            );
            let (again, warnings) = parse(&output);
            assert!(warnings.is_empty(), "{warnings:?}");
            assert_eq!(again.notice_duration, config.notice_duration);
        }
        let (config, warnings) = parse("notice-duration = 3s\nnotice-duration =\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.notice_duration.as_millis(), 500);
        assert!(default_template().contains("notice-duration = 500ms\n"));
        assert!(!crate::keys::PENDING.contains(&"notice-duration"));
    }

    // --- working-directory (H10.3: R5) ---

    // --- pane borders (H13.1: R15) ---

    #[test]
    fn the_border_of_the_panes_has_its_defaults_and_ranges() {
        let config = Config::default();
        assert!(config.pane_border);
        assert_eq!(config.pane_border_color, None);
        assert_eq!(config.pane_border_inactive_color, None);
        assert_eq!(
            (
                config.pane_border_width,
                config.pane_border_radius,
                config.pane_gap
            ),
            (1.0, 8.0, 4.0)
        );
        let (config, warnings) = parse(
            "pane-border = false\npane-border-color = #ff0000\npane-border-inactive-color = #00ff00\npane-border-width = 2.5\npane-border-radius = 0\npane-gap = 12\n",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(!config.pane_border);
        assert!(config.pane_border_color.is_some());
        assert!(config.pane_border_inactive_color.is_some());
        assert_eq!(
            (
                config.pane_border_width,
                config.pane_border_radius,
                config.pane_gap
            ),
            (2.5, 0.0, 12.0)
        );
        for wrong in [
            "pane-border-width = 0",
            "pane-border-width = 9",
            "pane-border-radius = 25",
            "pane-gap = -1",
            "pane-gap = 33",
        ] {
            let (_, warnings) = parse(&format!("{wrong}\n"));
            assert_eq!(warnings.len(), 1, "{wrong}");
        }
        let template = default_template();
        for line in [
            "\npane-border = true\n",
            "\n# pane-border-color = #565f89\n",
            "\npane-border-width = 1\n",
            "\npane-border-radius = 8\n",
            "\npane-gap = 4\n",
        ] {
            assert!(template.contains(line), "{line:?}");
        }
    }

    // --- quit-after-last-window-closed (H12.5: R9) ---

    #[test]
    fn closing_the_window_keeps_bamboo_unless_the_file_says_otherwise() {
        assert!(!Config::default().quit_after_last_window_closed);
        let (config, warnings) = parse("quit-after-last-window-closed = true\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(config.quit_after_last_window_closed);
        assert!(default_template().contains("\nquit-after-last-window-closed = false\n"));
    }

    // --- log-level (H12.4: R2b) ---

    #[test]
    fn the_log_level_takes_levels_and_targets() {
        assert_eq!(Config::default().log_level, "info");
        for value in [
            "debug",
            "OFF",
            "bamboo_term::unsupported=debug",
            "info, bamboo_app::latency=debug",
        ] {
            let (config, warnings) = parse(&format!("log-level = {value}\n"));
            assert!(warnings.is_empty(), "{value}: {warnings:?}");
            assert_eq!(config.log_level, value, "{value}");
        }
        for wrong in [
            "loud", "bamboo=", "=debug", "a::=info", "debug,", "a b=info",
        ] {
            assert_eq!(
                only_warning(&format!("log-level = {wrong}")),
                format!(
                    "`log-level` expects a level, target=level, or several separated by commas, found `{wrong}`"
                ),
                "{wrong}"
            );
        }
        let (config, _) = parse("log-level = debug\nlog-level =\n");
        assert_eq!(config.log_level, "info");
        assert!(default_template().contains("\nlog-level = info\n"));
        assert!(effective(&Config::default()).contains("log-level = info\n"));
    }

    // --- window-save-state (H11.3: R1) ---

    #[test]
    fn saving_the_windows_is_off_unless_the_file_says_always() {
        assert_eq!(Config::default().save_state, crate::SaveState::Never);
        let (config, warnings) = parse("window-save-state = always\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.save_state, crate::SaveState::Always);
        assert!(effective(&config).contains("window-save-state = always\n"));
        assert_eq!(
            only_warning("window-save-state = sometimes"),
            "`window-save-state` expects always or never, found `sometimes`"
        );
        let (config, _) = parse("window-save-state = always\nwindow-save-state =\n");
        assert_eq!(config.save_state, crate::SaveState::Never);
        assert!(default_template().contains("\nwindow-save-state = never\n"));
        assert!(!crate::keys::PENDING.contains(&"window-save-state"));
    }

    #[test]
    fn the_working_directory_takes_inherit_home_or_a_path() {
        use crate::WorkingDirectory;
        for (text, expected) in [
            ("", WorkingDirectory::Inherit),
            ("working-directory = inherit", WorkingDirectory::Inherit),
            ("working-directory = home", WorkingDirectory::Home),
            (
                "working-directory = /tmp",
                WorkingDirectory::Path("/tmp".into()),
            ),
            ("working-directory = ~", WorkingDirectory::Path("~".into())),
            (
                "working-directory = ~/dev/my project",
                WorkingDirectory::Path("~/dev/my project".into()),
            ),
        ] {
            let (config, warnings) = parse(text);
            assert!(warnings.is_empty(), "{text}: {warnings:?}");
            assert_eq!(config.working_directory, expected, "{text}");
        }
        for wrong in ["dev", "~user/dev", "Home", "./here"] {
            assert_eq!(
                only_warning(&format!(
                    "working-directory = home\nworking-directory = {wrong}"
                )),
                format!(
                    "`working-directory` expects inherit, home or a path that starts with / or ~, found `{wrong}`"
                )
            );
            let (config, _) = parse(&format!(
                "working-directory = home\nworking-directory = {wrong}"
            ));
            assert_eq!(config.working_directory, WorkingDirectory::Home, "{wrong}");
        }
        let (config, _) = parse("working-directory = home\nworking-directory =\n");
        assert_eq!(config.working_directory, WorkingDirectory::Inherit);
    }

    #[test]
    fn the_working_directory_reads_back_and_is_in_the_template() {
        for value in ["home", "/tmp/a b", "~/dev"] {
            let (config, _) = parse(&format!("working-directory = {value}\n"));
            let text = effective(&config);
            assert!(
                text.contains(&format!("working-directory = {value}\n")),
                "{text}"
            );
            assert_eq!(parse(&text).0, config);
        }
        assert!(effective(&Config::default()).contains("working-directory = inherit\n"));
        assert!(default_template().contains("\nworking-directory = inherit\n"));
        assert!(!crate::keys::PENDING.contains(&"working-directory"));
    }

    // --- shell-integration (H10.6: R1) ---

    #[test]
    fn the_shell_integration_takes_auto_zsh_or_none() {
        use crate::ShellIntegration;
        for (text, expected) in [
            ("", ShellIntegration::Auto),
            ("shell-integration = auto", ShellIntegration::Auto),
            ("shell-integration = zsh", ShellIntegration::Zsh),
            ("shell-integration = none", ShellIntegration::None),
        ] {
            let (config, warnings) = parse(text);
            assert!(warnings.is_empty(), "{text}: {warnings:?}");
            assert_eq!(config.shell_integration, expected, "{text}");
        }
        for wrong in ["off", "bash", "None", "false"] {
            let text = format!("shell-integration = none\nshell-integration = {wrong}");
            assert_eq!(
                only_warning(&text),
                format!("`shell-integration` expects auto, zsh or none, found `{wrong}`")
            );
            assert_eq!(parse(&text).0.shell_integration, ShellIntegration::None);
        }
        let (config, _) = parse("shell-integration = none\nshell-integration =\n");
        assert_eq!(config.shell_integration, ShellIntegration::Auto);
    }

    #[test]
    fn the_shell_integration_reads_back_and_is_in_the_template() {
        for value in ["zsh", "none"] {
            let (config, _) = parse(&format!("shell-integration = {value}\n"));
            let text = effective(&config);
            assert!(
                text.contains(&format!("shell-integration = {value}\n")),
                "{text}"
            );
            assert_eq!(parse(&text).0, config);
        }
        assert!(effective(&Config::default()).contains("shell-integration = auto\n"));
        assert!(default_template().contains("\nshell-integration = auto\n"));
        assert!(!crate::keys::PENDING.contains(&"shell-integration"));
    }

    // --- tab-title-format (H8.4: R4) ---

    #[test]
    fn the_tab_title_format_is_checked_and_its_default_comes_back() {
        assert_eq!(Config::default().tab_title_format, "{process} · {cwd}");
        let (config, warnings) = parse("tab-title-format = {index}: {title} ({process})\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.tab_title_format, "{index}: {title} ({process})");
        let (config, warnings) = parse("tab-title-format = {pid} {process}\n");
        assert_eq!(
            messages(&warnings),
            [
                "line 1: `tab-title-format` expects text with {process}, {cwd}, {title} and {index}, found `{pid} {process}`"
            ]
        );
        assert_eq!(config.tab_title_format, "{process} · {cwd}");
        let (config, warnings) = parse("tab-title-format = {index}\ntab-title-format =\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.tab_title_format, "{process} · {cwd}");
    }

    #[test]
    fn the_tab_title_format_shows_reads_back_and_is_in_the_template() {
        let (config, _) = parse("tab-title-format = {a b} {index} · {cwd}\n");
        let output = effective(&config);
        assert!(
            output.contains("tab-title-format = {a b} {index} · {cwd}\n"),
            "{output}"
        );
        let (again, warnings) = parse(&output);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(again.tab_title_format, config.tab_title_format);
        assert!(default_template().contains("tab-title-format = {process} · {cwd}\n"));
        assert!(!crate::keys::PENDING.contains(&"tab-title-format"));
    }

    // --- tab-activity-color (H8.6: R1) ---

    #[test]
    fn the_activity_color_reads_shows_back_and_resets() {
        let (config, warnings) = parse("tab-activity-color = #ff0000\n");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.tab_activity_color(), Color::from_hex(0xff0000));
        let output = effective(&config);
        assert!(
            output.contains("tab-activity-color = #ff0000\n"),
            "{output}"
        );
        let (again, _) = parse(&output);
        assert_eq!(again.tab_activity_color, config.tab_activity_color);
        let (config, warnings) = parse("tab-activity-color = red\n");
        assert_eq!(
            messages(&warnings),
            ["line 1: `tab-activity-color` expects #rrggbb, found `red`"]
        );
        assert_eq!(config.tab_activity_color, None);
        let (config, _) = parse("tab-activity-color = #ff0000\ntab-activity-color =\n");
        assert_eq!(config.tab_activity_color, None);
        assert!(default_template().contains("# tab-activity-color = #7aa2f7\n"));
        assert!(effective(&Config::default()).contains("# tab-activity-color =\n"));
    }

    // --- bar-radius, bar-border-width, sidebar-icon-radius, sidebar-icon-border (H8.11) ---

    #[test]
    fn the_borders_of_the_bars_read_show_back_and_reset() {
        let (config, warnings) = parse("");
        assert!(warnings.is_empty());
        assert_eq!(
            (
                config.bar_radius,
                config.bar_border_width,
                config.sidebar_icon_radius,
                config.sidebar_icon_border
            ),
            (6.0, 1.0, 4.0, None),
            "today's look"
        );
        let text = "bar-radius = 0\nbar-border-width = 2.5\nsidebar-icon-radius = 10\nsidebar-icon-border = #445566\n";
        let (config, warnings) = parse(text);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.bar_radius, 0.0);
        assert_eq!(config.bar_border_width, 2.5);
        assert_eq!(config.sidebar_icon_radius, 10.0);
        assert_eq!(config.sidebar_icon_border, Some(Color::from_hex(0x445566)));
        let output = effective(&config);
        for line in text.lines() {
            assert!(output.contains(&format!("{line}\n")), "{output}");
        }
        let (again, _) = parse(&output);
        assert_eq!(again, config);
        let (config, warnings) = parse(
            "bar-radius = 19\nbar-border-width = -1\nsidebar-icon-radius = 13\nsidebar-icon-border = gray\n",
        );
        assert_eq!(warnings.len(), 4, "{warnings:?}");
        assert_eq!(config, Config::default());
        let (config, _) = parse(
            "bar-radius = 3\nbar-radius =\nsidebar-icon-border = #112233\nsidebar-icon-border =\n",
        );
        assert_eq!(config.bar_radius, 6.0);
        assert_eq!(config.sidebar_icon_border, None);
        let template = default_template();
        assert!(template.contains("\nbar-radius = 6\n"));
        assert!(template.contains("\n# sidebar-icon-border = #565f89\n"));
    }

    // --- tab-bar-background, tab-bar-border, tab-bar-opacity (H8.8: R8) ---

    #[test]
    fn the_style_of_the_bar_reads_shows_back_and_resets() {
        let text =
            "tab-bar-background = #112233\ntab-bar-border = #445566\ntab-bar-opacity = 0.75\n";
        let (config, warnings) = parse(text);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config.tab_bar_background, Some(Color::from_hex(0x112233)));
        assert_eq!(config.tab_bar_border, Some(Color::from_hex(0x445566)));
        assert_eq!(config.tab_bar_opacity, Some(0.75));
        let output = effective(&config);
        for line in text.lines() {
            assert!(output.contains(&format!("{line}\n")), "{output}");
        }
        let (again, _) = parse(&output);
        assert_eq!(again, config);
        let (config, warnings) = parse("tab-bar-opacity = 2\ntab-bar-border = gray\n");
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert_eq!(config.tab_bar_opacity, None);
        assert_eq!(config.tab_bar_border, None);
        let (config, _) = parse("tab-bar-opacity = 0.5\ntab-bar-opacity =\n");
        assert_eq!(config.tab_bar_opacity, None);
        let template = default_template();
        assert!(template.contains("# tab-bar-background = #24283b\n"));
        assert!(template.contains("# tab-bar-border = #565f89\n"));
        assert!(template.contains("# tab-bar-opacity = 0.9\n"));
    }

    // --- tab-min-width (H8.7: R1) ---

    #[test]
    fn the_tab_min_width_takes_cells_from_4_to_24() {
        assert_eq!(Config::default().tab_min_width, 12);
        for (text, width) in [("4", 4), ("24", 24), ("16", 16)] {
            let (config, warnings) = parse(&format!("tab-min-width = {text}\n"));
            assert!(warnings.is_empty(), "{warnings:?}");
            assert_eq!(config.tab_min_width, width);
        }
        for text in ["3", "25", "0", "-1", "wide"] {
            let (config, warnings) = parse(&format!("tab-min-width = {text}\n"));
            assert_eq!(
                messages(&warnings),
                [format!(
                    "line 1: `tab-min-width` expects a whole number from 4 to 24, found `{text}`"
                )]
            );
            assert_eq!(config.tab_min_width, 12);
        }
        let (config, _) = parse("tab-min-width = 20\n");
        assert!(effective(&config).contains("tab-min-width = 20\n"));
        assert!(default_template().contains("tab-min-width = 12\n"));
    }
}
