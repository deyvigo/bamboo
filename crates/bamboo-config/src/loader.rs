//! Reads a configuration file and the files it brings in with `include` and `theme`.

use std::io;
use std::path::{Component, Path, PathBuf};

use bamboo_input::{Action, Directive, KeybindEntry, Steps, Trigger, parse_keybind};

use crate::keys::{PENDING, find, suggest, suggest_among};
use crate::themes;
use crate::{Config, Warning};

/// How many files may be open at once, one inside another. It backs up the detection of
/// cycles, which compares paths and does not see through symbolic links.
const MAX_DEPTH: usize = 10;
/// How many files one configuration may read in all.
const MAX_FILES: usize = 64;

/// Cuts a comment off a line: a `#` that starts the line, or one that follows a space
/// and is followed by a space or the end of the line. That keeps `#1a1b26` a color.
pub(crate) fn strip_comment(line: &str) -> &str {
    let mut previous = None;
    let mut chars = line.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        if ch == '#' {
            let after_space = previous.is_none_or(|p: char| p.is_whitespace());
            let before_space = chars.peek().is_none_or(|(_, next)| next.is_whitespace());
            if previous.is_none() || (after_space && before_space) {
                return &line[..index];
            }
        }
        previous = Some(ch);
    }
    line
}

/// Writes `path` without the `.` and `..` parts, without touching the disk, so two ways
/// of writing the same file compare equal.
pub(crate) fn normalize(path: &Path) -> PathBuf {
    let mut parts: Vec<Component> = Vec::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => match parts.last() {
                Some(Component::Normal(_)) => {
                    parts.pop();
                }
                // `/..` is `/`.
                Some(Component::RootDir | Component::Prefix(_)) => {}
                _ => parts.push(component),
            },
            _ => parts.push(component),
        }
    }
    parts.iter().collect()
}

/// The directory a relative path inside the file at `path` is from.
pub(crate) fn directory_of(path: &Path) -> PathBuf {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

/// Where a path written in a file points: `~/` is the home directory, an absolute path
/// stays as it is and a relative one is from `base`. `None` when it cannot be known.
fn resolve(
    value: &str,
    base: Option<&Path>,
    env: &dyn Fn(&str) -> Option<String>,
) -> Option<PathBuf> {
    let path = if let Some(rest) = value.strip_prefix("~/") {
        let home = env("HOME").filter(|home| !home.is_empty())?;
        Path::new(&home).join(rest)
    } else if Path::new(value).is_absolute() {
        PathBuf::from(value)
    } else {
        base?.join(value)
    };
    Some(normalize(&path))
}

/// The lines of a text that say something, with their numbers from 1.
fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines()
        .enumerate()
        .map(|(index, raw)| (index + 1, strip_comment(raw).trim()))
        .filter(|(_, line)| !line.is_empty())
}

/// A sequence a line of `keybind` bound, and where, to tell when a later line clashes.
struct BoundSequence {
    steps: Vec<Trigger>,
    file: Option<PathBuf>,
    line: usize,
    action: Action,
}

pub(crate) struct Loader<'a> {
    env: &'a dyn Fn(&str) -> Option<String>,
    read: &'a dyn Fn(&Path) -> io::Result<String>,
    /// Whether `include` and `theme` do anything. Without a file system they are ignored.
    files_enabled: bool,
    pub warnings: Vec<Warning>,
    /// The files being read, one inside another, to catch a cycle.
    stack: Vec<PathBuf>,
    /// Every file the configuration asked for, read or not, in order.
    pub files: Vec<PathBuf>,
    /// What the lines of `keybind` since the last `clear` bound, and where, to tell when
    /// a later line binds the same shortcut to another action.
    keybinds: Vec<BoundSequence>,
}

impl<'a> Loader<'a> {
    /// A loader for text that has no files around it: `include` and `theme` are ignored.
    pub fn without_files() -> Loader<'static> {
        Loader {
            env: &|_| None,
            read: &|_| Err(io::Error::from(io::ErrorKind::NotFound)),
            files_enabled: false,
            warnings: Vec::new(),
            stack: Vec::new(),
            files: Vec::new(),
            keybinds: Vec::new(),
        }
    }

    pub fn new(
        env: &'a dyn Fn(&str) -> Option<String>,
        read: &'a dyn Fn(&Path) -> io::Result<String>,
    ) -> Self {
        Self {
            env,
            read,
            files_enabled: true,
            warnings: Vec::new(),
            stack: Vec::new(),
            files: Vec::new(),
            keybinds: Vec::new(),
        }
    }

    /// Applies the text of the file at `path`, which the caller has read.
    pub fn apply_main(&mut self, config: &mut Config, text: &str, path: &Path) {
        self.files.push(path.to_path_buf());
        self.stack.push(normalize(path));
        self.apply_text(config, text, Some(path), false);
        self.stack.pop();
    }

    fn warn(&mut self, file: Option<&Path>, line: usize, message: String) {
        self.warnings.push(Warning {
            file: file.map(Path::to_path_buf),
            line: Some(line),
            message,
        });
    }

    /// Applies a text line by line. The theme, if the text has one, goes first: it is the
    /// base of the text, and what the text says wins over it wherever the line is.
    /// `is_theme` is set while reading a theme, which cannot choose another one.
    pub fn apply_text(
        &mut self,
        config: &mut Config,
        text: &str,
        file: Option<&Path>,
        is_theme: bool,
    ) {
        let base = file.map(directory_of);
        if self.files_enabled && !is_theme {
            let theme = lines(text)
                .filter_map(|(number, line)| {
                    let (name, value) = line.split_once('=')?;
                    (name.trim() == "theme").then_some((number, value.trim()))
                })
                .last();
            if let Some((number, value)) = theme.filter(|(_, value)| !value.is_empty()) {
                self.apply_theme(config, value, base.as_deref(), number, file);
            }
        }
        for (number, line) in lines(text) {
            let Some((name, value)) = line.split_once('=') else {
                let hint = if line.contains(':') {
                    ": use `=` between the key and the value"
                } else {
                    ""
                };
                self.warn(
                    file,
                    number,
                    format!("expected `key = value`, found `{line}`{hint}"),
                );
                continue;
            };
            let (name, value) = (name.trim(), value.trim());
            match name {
                "theme" if !self.files_enabled => continue,
                "theme" if is_theme => {
                    self.warn(file, number, "a theme cannot choose another theme".into());
                    continue;
                }
                // Applied before the other lines.
                "theme" => continue,
                "include" if !self.files_enabled => continue,
                "include" if value.is_empty() => {
                    self.warn(
                        file,
                        number,
                        "`include` expects a path to a file, found ``".into(),
                    );
                    continue;
                }
                "include" => {
                    self.include(config, value, base.as_deref(), number, file, is_theme);
                    continue;
                }
                _ => {}
            }
            let Some(key) = find(name) else {
                if !PENDING.contains(&name) {
                    let message = match suggest(name) {
                        Some(close) => format!("unknown key `{name}`; did you mean `{close}`?"),
                        None => format!("unknown key `{name}`"),
                    };
                    self.warn(file, number, message);
                }
                continue;
            };
            if name == "keybind" {
                if value.is_empty() {
                    self.keybinds.clear();
                } else if !self.check_keybind(value, file, number) {
                    continue;
                }
            }
            if value.is_empty() {
                (key.reset)(config);
            } else if (key.apply)(config, value).is_err() {
                self.warn(
                    file,
                    number,
                    format!("`{name}` expects {}, found `{value}`", key.values),
                );
            }
        }
    }

    /// Looks at a line of `keybind` before it is applied. Says whether it can be applied:
    /// a value that is not understood warns with the reason and says no. A sequence that
    /// an earlier line bound to another action, or that starts or continues one of them,
    /// warns too, and the line still applies: the last one wins.
    fn check_keybind(&mut self, value: &str, file: Option<&Path>, number: usize) -> bool {
        let entry = match parse_keybind(value) {
            Ok(entry) => entry,
            Err(error) => {
                self.warn(file, number, format!("`keybind`: {error} in `{value}`"));
                return false;
            }
        };
        match entry {
            Some(KeybindEntry::Clear) => self.keybinds.clear(),
            Some(KeybindEntry::Directive(Directive::Unbind(steps))) => {
                self.keybinds
                    .retain(|bound| !bound.steps.starts_with(&steps));
            }
            Some(KeybindEntry::Directive(Directive::Bind(steps, action))) => {
                let related = |bound: &BoundSequence| {
                    bound.steps.starts_with(&steps) || steps.starts_with(&bound.steps)
                };
                if let Some(old) = self.keybinds.iter().find(|bound| related(bound)) {
                    let place = match &old.file {
                        Some(file) => format!("{}:{}", file.display(), old.line),
                        None => format!("line {}", old.line),
                    };
                    let (new_text, old_text) = (Steps(&steps), Steps(&old.steps));
                    let message = if old.steps == steps {
                        (old.action != action).then(|| {
                            format!(
                                "`keybind`: `{new_text}` is already bound to `{}` at {place}; `{action}` replaces it",
                                old.action
                            )
                        })
                    } else {
                        Some(format!(
                            "`keybind`: `{new_text}` conflicts with `{old_text}`, bound to `{}` at {place}; the last one wins",
                            old.action
                        ))
                    };
                    if let Some(message) = message {
                        self.warn(file, number, message);
                    }
                }
                // What the new line replaces in the table is not there any more.
                self.keybinds.retain(|bound| !related(bound));
                self.keybinds.push(BoundSequence {
                    steps,
                    file: file.map(Path::to_path_buf),
                    line: number,
                    action,
                });
            }
            None => {}
        }
        true
    }

    /// `theme = value`: a theme that comes with Bamboo, or the file at a path.
    fn apply_theme(
        &mut self,
        config: &mut Config,
        value: &str,
        base: Option<&Path>,
        number: usize,
        file: Option<&Path>,
    ) {
        if themes::is_path(value) {
            self.include(config, value, base, number, file, true);
        } else if let Some(text) = themes::theme(value) {
            self.apply_text(config, text, None, true);
        } else {
            let hint = suggest_among(value, themes::names())
                .map(|close| format!("; did you mean `{close}`?"))
                .unwrap_or_default();
            let known: Vec<&str> = themes::names().collect();
            self.warn(
                file,
                number,
                format!(
                    "unknown theme `{value}`{hint} (themes: {})",
                    known.join(", ")
                ),
            );
        }
    }

    /// Reads the file `value` points to and applies it here.
    fn include(
        &mut self,
        config: &mut Config,
        value: &str,
        base: Option<&Path>,
        number: usize,
        file: Option<&Path>,
        is_theme: bool,
    ) {
        let Some(path) = resolve(value, base, self.env) else {
            self.warn(file, number, format!("cannot tell where `{value}` is"));
            return;
        };
        if let Some(start) = self.stack.iter().position(|open| *open == path) {
            let chain: Vec<String> = self.stack[start..]
                .iter()
                .chain(std::iter::once(&path))
                .map(|path| {
                    path.file_name().map_or_else(
                        || path.display().to_string(),
                        |name| name.to_string_lossy().into_owned(),
                    )
                })
                .collect();
            self.warn(
                file,
                number,
                format!("include cycle: {}", chain.join(" -> ")),
            );
            return;
        }
        if self.stack.len() >= MAX_DEPTH {
            self.warn(
                file,
                number,
                format!("`{value}` is more than {MAX_DEPTH} files deep, not read"),
            );
            return;
        }
        if self.files.len() >= MAX_FILES {
            self.warn(
                file,
                number,
                format!("more than {MAX_FILES} files, `{value}` not read"),
            );
            return;
        }
        if !self.files.contains(&path) {
            self.files.push(path.clone());
        }
        match (self.read)(&path) {
            Ok(text) => {
                self.stack.push(path.clone());
                self.apply_text(config, &text, Some(&path), is_theme);
                self.stack.pop();
            }
            Err(error) => {
                let why = if error.kind() == io::ErrorKind::NotFound {
                    "it does not exist".to_string()
                } else {
                    error.to_string()
                };
                self.warn(file, number, format!("cannot read `{value}`: {why}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::{Color, Loaded, read_config_with};

    const MAIN: &str = "/cfg/bamboo.conf";

    /// Reads the configuration with `$BAMBOO_CONFIG` at [`MAIN`] and `files` as the disk.
    fn load(files: &[(&str, &str)]) -> Loaded {
        let map: HashMap<PathBuf, String> = files
            .iter()
            .map(|(path, text)| (PathBuf::from(path), (*text).to_string()))
            .collect();
        let read = move |path: &Path| {
            map.get(path)
                .cloned()
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
        };
        read_config_with(
            &|name| match name {
                "BAMBOO_CONFIG" => Some(MAIN.to_string()),
                "HOME" => Some("/home/me".to_string()),
                _ => None,
            },
            &read,
        )
    }

    fn config(files: &[(&str, &str)]) -> Config {
        let loaded = load(files);
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
        loaded.config.expect("a configuration")
    }

    fn warnings(files: &[(&str, &str)]) -> Vec<String> {
        load(files)
            .warnings
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    // --- paths (R2) ---

    #[test]
    fn dots_in_a_path_are_resolved_without_the_disk() {
        assert_eq!(normalize(Path::new("/a/./b/../c")), Path::new("/a/c"));
        assert_eq!(normalize(Path::new("/a/b/../../..")), Path::new("/"));
        assert_eq!(normalize(Path::new("a/../../b")), Path::new("../b"));
        assert_eq!(normalize(Path::new("./x.conf")), Path::new("x.conf"));
    }

    #[test]
    fn a_relative_include_is_from_the_directory_of_the_file_that_has_it() {
        let loaded = config(&[
            (MAIN, "include = sub/one.conf\n"),
            ("/cfg/sub/one.conf", "font-size = 10\ninclude = two.conf\n"),
            ("/cfg/sub/two.conf", "background = #000002\n"),
            // Not where the nested include would look if it were from the main file.
            ("/cfg/two.conf", "background = #000009\n"),
        ]);
        assert_eq!(loaded.font_size, 10.0);
        assert_eq!(loaded.background, Color::from_hex(2));
    }

    #[test]
    fn an_include_can_go_up_a_directory() {
        let loaded = config(&[
            (MAIN, "include = sub/one.conf\n"),
            ("/cfg/sub/one.conf", "include = ../shared.conf\n"),
            ("/cfg/shared.conf", "font-size = 11\n"),
        ]);
        assert_eq!(loaded.font_size, 11.0);
    }

    #[test]
    fn an_absolute_path_and_the_home_directory_work() {
        let loaded = config(&[
            (
                MAIN,
                "include = /other/abs.conf\ninclude = ~/colors/home.conf\n",
            ),
            ("/other/abs.conf", "font-size = 12\n"),
            ("/home/me/colors/home.conf", "background = #000003\n"),
        ]);
        assert_eq!(loaded.font_size, 12.0);
        assert_eq!(loaded.background, Color::from_hex(3));
    }

    #[test]
    fn an_empty_include_is_a_mistake_of_its_line() {
        assert_eq!(
            warnings(&[(MAIN, "font-size = 9\ninclude =\n")]),
            ["/cfg/bamboo.conf:2: `include` expects a path to a file, found ``"]
        );
    }

    // --- include in its place (R1) ---

    #[test]
    fn the_included_lines_apply_where_the_include_is() {
        let loaded = config(&[
            (
                MAIN,
                "font-size = 9\nbackground = #000001\ninclude = a.conf\nforeground = #000005\n",
            ),
            ("/cfg/a.conf", "font-size = 10\nforeground = #000004\n"),
        ]);
        assert_eq!(
            loaded.font_size, 10.0,
            "the include changes what came before"
        );
        assert_eq!(loaded.background, Color::from_hex(1), "and leaves the rest");
        assert_eq!(loaded.foreground, Color::from_hex(5), "the lines after win");
    }

    #[test]
    fn repeatable_keys_pile_up_across_files() {
        let loaded = config(&[
            (
                MAIN,
                "palette = 1=#000001\ninclude = a.conf\npalette = 3=#000003\n",
            ),
            ("/cfg/a.conf", "palette = 2=#000002\nfont-family = One\n"),
        ]);
        let palette = (loaded.palette[1], loaded.palette[2], loaded.palette[3]);
        assert_eq!(
            palette,
            (Color::from_hex(1), Color::from_hex(2), Color::from_hex(3))
        );
        assert_eq!(loaded.font_family, ["One"]);
    }

    #[test]
    fn a_key_without_a_value_brings_the_default_back_inside_an_include() {
        let loaded = config(&[
            (MAIN, "font-size = 20\ninclude = a.conf\n"),
            ("/cfg/a.conf", "font-size =\n"),
        ]);
        assert_eq!(loaded.font_size, Config::default().font_size);
    }

    #[test]
    fn the_same_file_may_be_included_twice() {
        let loaded = config(&[
            (
                MAIN,
                "include = a.conf\nbackground = #000001\ninclude = a.conf\n",
            ),
            ("/cfg/a.conf", "background = #000002\n"),
        ]);
        assert_eq!(loaded.background, Color::from_hex(2));
    }

    // --- cycles and limits (R3) ---

    #[test]
    fn a_file_that_includes_itself_is_a_cycle() {
        let all = [(MAIN, "font-size = 9\ninclude = bamboo.conf\n")];
        assert_eq!(
            warnings(&all),
            ["/cfg/bamboo.conf:2: include cycle: bamboo.conf -> bamboo.conf"]
        );
        assert_eq!(
            load(&all).config.unwrap().font_size,
            9.0,
            "the rest applies"
        );
    }

    #[test]
    fn a_cycle_through_other_files_names_the_whole_chain() {
        assert_eq!(
            warnings(&[
                (MAIN, "include = b.conf\n"),
                ("/cfg/b.conf", "include = bamboo.conf\n"),
            ]),
            ["/cfg/b.conf:1: include cycle: bamboo.conf -> b.conf -> bamboo.conf"]
        );
        assert_eq!(
            warnings(&[
                (MAIN, "include = b.conf\n"),
                ("/cfg/b.conf", "include = c.conf\n"),
                ("/cfg/c.conf", "include = b.conf\n"),
            ]),
            ["/cfg/c.conf:1: include cycle: b.conf -> c.conf -> b.conf"]
        );
    }

    #[test]
    fn a_cycle_written_with_dots_is_still_a_cycle() {
        let found = warnings(&[
            (MAIN, "include = sub/a.conf\n"),
            ("/cfg/sub/a.conf", "include = ../sub/./a.conf\n"),
        ]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("include cycle"), "{found:?}");
    }

    #[test]
    fn nesting_too_deep_stops_with_a_warning() {
        let mut files = vec![(MAIN.to_string(), "include = f1.conf\n".to_string())];
        for n in 1..=12 {
            files.push((
                format!("/cfg/f{n}.conf"),
                format!("include = f{}.conf\n", n + 1),
            ));
        }
        let borrowed: Vec<(&str, &str)> = files
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str()))
            .collect();
        let found = warnings(&borrowed);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("files deep"), "{found:?}");
    }

    #[test]
    fn reading_more_than_the_limit_of_files_stops_with_a_warning() {
        let mut main = String::new();
        let mut files = vec![];
        for n in 0..70 {
            main.push_str(&format!("include = f{n}.conf\n"));
            files.push((format!("/cfg/f{n}.conf"), "font-size = 9\n".to_string()));
        }
        files.push((MAIN.to_string(), main));
        let borrowed: Vec<(&str, &str)> = files
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str()))
            .collect();
        let found = warnings(&borrowed);
        assert!(!found.is_empty());
        assert!(found[0].contains("more than 64 files"), "{found:?}");
        assert!(load(&borrowed).files.len() <= 64);
    }

    // --- failures (R4, R5) ---

    #[test]
    fn an_include_that_does_not_exist_warns_on_its_line_and_the_rest_applies() {
        let files = [(
            MAIN,
            "font-size = 9\ninclude = gone.conf\nbackground = #000001\n",
        )];
        assert_eq!(
            warnings(&files),
            ["/cfg/bamboo.conf:2: cannot read `gone.conf`: it does not exist"]
        );
        let loaded = load(&files).config.unwrap();
        assert_eq!(loaded.font_size, 9.0);
        assert_eq!(loaded.background, Color::from_hex(1));
    }

    #[test]
    fn an_include_that_cannot_be_read_warns() {
        let read = |path: &Path| -> io::Result<String> {
            if path == Path::new(MAIN) {
                Ok("include = bad.conf\n".to_string())
            } else {
                Err(io::Error::from(io::ErrorKind::InvalidData))
            }
        };
        let loaded = read_config_with(
            &|name| (name == "BAMBOO_CONFIG").then(|| MAIN.to_string()),
            &read,
        );
        assert_eq!(loaded.warnings.len(), 1);
        assert!(
            loaded.warnings[0]
                .message
                .starts_with("cannot read `bad.conf`: ")
        );
        assert!(loaded.config.is_some());
    }

    #[test]
    fn a_mistake_inside_an_include_carries_the_file_and_line_of_the_include() {
        let found = load(&[
            (MAIN, "font-size = 9\ninclude = colors.conf\n"),
            (
                "/cfg/colors.conf",
                "\n# a comment\nbackground = red\nfont-sze = 3\n",
            ),
        ])
        .warnings;
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].file, Some(PathBuf::from("/cfg/colors.conf")));
        assert_eq!(found[0].line, Some(3));
        assert_eq!(found[1].line, Some(4));
        assert!(
            found[1]
                .to_string()
                .starts_with("/cfg/colors.conf:4: unknown key")
        );
    }

    #[test]
    fn the_files_that_were_asked_for_are_listed_in_order_even_if_missing() {
        let loaded = load(&[
            (
                MAIN,
                "include = a.conf\ninclude = missing.conf\ntheme = ~/t.conf\n",
            ),
            ("/cfg/a.conf", "include = b.conf\n"),
            ("/cfg/b.conf", ""),
            ("/home/me/t.conf", ""),
        ]);
        let files: Vec<&str> = loaded
            .files
            .iter()
            .map(|path| path.to_str().unwrap())
            .collect();
        assert_eq!(
            files,
            [
                "/cfg/bamboo.conf",
                "/home/me/t.conf",
                "/cfg/a.conf",
                "/cfg/b.conf",
                "/cfg/missing.conf",
            ]
        );
    }

    #[test]
    fn a_text_without_a_file_system_ignores_include_and_theme() {
        let (config, found) = crate::parse("include = a.conf\ntheme = dracula\nfont-size = 9\n");
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(config.font_size, 9.0);
        assert_eq!(config.background, Config::default().background);
    }

    // --- themes (R6, R7, R8, R9, R10) ---

    #[test]
    fn there_are_at_least_three_themes_and_they_read_without_warnings() {
        assert!(crate::themes::THEMES.len() >= 3);
        let mut seen = Vec::new();
        for (name, _) in crate::themes::THEMES {
            let loaded = config(&[(MAIN, &format!("theme = {name}\n"))]);
            let look = (loaded.background, loaded.foreground, loaded.cursor_color());
            assert_ne!(look.0, loaded.foreground, "{name}");
            assert!(
                !seen.contains(&(look, loaded.palette)),
                "{name} repeats another"
            );
            seen.push((look, loaded.palette));
        }
    }

    #[test]
    fn each_theme_sets_the_colors_the_cursor_and_the_first_sixteen_entries() {
        for (name, _) in crate::themes::THEMES {
            let loaded = config(&[(MAIN, &format!("theme = {name}\n"))]);
            let default = Config::default();
            assert_ne!(loaded.background, Color::default(), "{name}");
            assert!(loaded.cursor_color.is_some(), "{name} sets the cursor");
            assert_eq!(
                loaded.palette[16..],
                default.palette[16..],
                "{name}: only 0..15"
            );
            assert_eq!(loaded.font_size, default.font_size, "{name}: nothing else");
            assert_eq!(loaded.padding, default.padding, "{name}");
        }
    }

    #[test]
    fn tokyo_night_looks_the_way_uttr_does_without_a_configuration() {
        let themed = config(&[(MAIN, "theme = tokyo-night\n")]);
        let default = Config::default();
        assert_eq!(themed.background, default.background);
        assert_eq!(themed.foreground, default.foreground);
        assert_eq!(themed.cursor_color(), default.cursor_color());
        assert_eq!(themed.palette, default.palette);
    }

    #[test]
    fn the_names_in_the_template_are_the_ones_that_exist() {
        let key = crate::keys::find("theme").unwrap();
        for name in crate::themes::names() {
            assert!(key.description.contains(name), "{name}");
        }
    }

    #[test]
    fn a_value_is_a_path_with_a_slash_a_tilde_or_the_extension() {
        for value in ["a/b", "./x", "~/t", "~", "dracula.conf", "/abs"] {
            assert!(crate::themes::is_path(value), "{value}");
        }
        for value in ["dracula", "tokyo-night", "mine"] {
            assert!(!crate::themes::is_path(value), "{value}");
        }
    }

    #[test]
    fn a_name_that_looks_like_a_file_next_to_the_config_is_still_the_theme() {
        // A file called `dracula` does not change what `theme = dracula` means.
        let loaded = config(&[
            (MAIN, "theme = dracula\n"),
            ("/cfg/dracula", "font-size = 40\n"),
        ]);
        assert_eq!(loaded.font_size, Config::default().font_size);
        assert_eq!(loaded.background, Color::from_hex(0x282a36));
    }

    #[test]
    fn a_theme_by_path_is_from_the_file_and_may_be_absolute_or_in_the_home() {
        let theme = "background = #000007\npalette = 1=#000008\n";
        for (value, path) in [
            ("themes/mine.conf", "/cfg/themes/mine.conf"),
            ("/abs/mine.conf", "/abs/mine.conf"),
            ("~/mine.conf", "/home/me/mine.conf"),
            ("mine.conf", "/cfg/mine.conf"),
        ] {
            let loaded = config(&[(MAIN, &format!("theme = {value}\n")), (path, theme)]);
            assert_eq!(loaded.background, Color::from_hex(7), "{value}");
            assert_eq!(loaded.palette[1], Color::from_hex(8), "{value}");
        }
    }

    #[test]
    fn what_the_file_says_wins_over_the_theme_before_or_after_the_line() {
        for text in [
            "theme = dracula\nbackground = #000001\n",
            "background = #000001\ntheme = dracula\n",
        ] {
            let loaded = config(&[(MAIN, text)]);
            assert_eq!(loaded.background, Color::from_hex(1), "{text:?}");
            assert_eq!(
                loaded.foreground,
                Color::from_hex(0xf8f8f2),
                "the theme gives the rest"
            );
        }
    }

    #[test]
    fn a_theme_repeated_keeps_the_last_and_an_empty_one_takes_it_off() {
        let loaded = config(&[(MAIN, "theme = dracula\ntheme = gruvbox-dark\n")]);
        assert_eq!(loaded.background, Color::from_hex(0x282828));
        let loaded = config(&[(MAIN, "theme = dracula\ntheme =\n")]);
        assert_eq!(loaded.background, Config::default().background);
    }

    #[test]
    fn a_theme_in_an_included_file_is_the_base_of_that_file() {
        let loaded = config(&[
            (MAIN, "include = a.conf\nforeground = #000002\n"),
            ("/cfg/a.conf", "background = #000001\ntheme = dracula\n"),
        ]);
        assert_eq!(
            loaded.background,
            Color::from_hex(1),
            "the include wins over its theme"
        );
        assert_eq!(
            loaded.palette[1],
            Color::from_hex(0xff5555),
            "the theme is there"
        );
        assert_eq!(loaded.foreground, Color::from_hex(2), "the main file wins");
    }

    #[test]
    fn a_theme_of_the_main_file_is_under_everything_it_includes() {
        let loaded = config(&[
            (MAIN, "include = a.conf\ntheme = dracula\n"),
            ("/cfg/a.conf", "background = #000001\n"),
        ]);
        assert_eq!(loaded.background, Color::from_hex(1));
    }

    #[test]
    fn an_unknown_theme_lists_the_ones_there_are_and_proposes_a_close_one() {
        assert_eq!(
            warnings(&[(MAIN, "font-size = 9\ntheme = tokio-night\n")]),
            [
                "/cfg/bamboo.conf:2: unknown theme `tokio-night`; did you mean `tokyo-night`? \
              (themes: dracula, gruvbox-dark, solarized-dark, tokyo-night)"
            ]
        );
        assert_eq!(
            warnings(&[(MAIN, "theme = zzz\n")]),
            ["/cfg/bamboo.conf:1: unknown theme `zzz` \
              (themes: dracula, gruvbox-dark, solarized-dark, tokyo-night)"]
        );
    }

    #[test]
    fn a_theme_by_path_that_does_not_exist_warns_like_an_include() {
        assert_eq!(
            warnings(&[(MAIN, "theme = gone.conf\n")]),
            ["/cfg/bamboo.conf:1: cannot read `gone.conf`: it does not exist"]
        );
    }

    #[test]
    fn a_theme_cannot_choose_another_theme_but_may_include_a_file() {
        let found = warnings(&[
            (MAIN, "theme = mine.conf\n"),
            ("/cfg/mine.conf", "theme = dracula\ninclude = more.conf\n"),
            ("/cfg/more.conf", "background = #000001\n"),
        ]);
        assert_eq!(
            found,
            ["/cfg/mine.conf:1: a theme cannot choose another theme"]
        );
        let loaded = load(&[
            (MAIN, "theme = mine.conf\n"),
            ("/cfg/mine.conf", "include = more.conf\n"),
            ("/cfg/more.conf", "background = #000001\n"),
        ]);
        assert_eq!(loaded.config.unwrap().background, Color::from_hex(1));
    }

    #[test]
    fn effective_does_not_print_include_or_theme() {
        let loaded = config(&[(MAIN, "theme = dracula\n")]);
        let shown = crate::effective(&loaded);
        assert!(!shown.contains("theme"), "{shown}");
        assert!(!shown.contains("include"), "{shown}");
        assert!(shown.contains("background = #282a36"));
    }

    #[test]
    fn the_template_describes_theme_and_include_and_reads_back_clean() {
        let template = crate::default_template();
        assert!(template.contains("# theme = tokyo-night"));
        assert!(template.contains("# include = colors.conf"));
        let (config, warnings) = crate::parse(&template);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(config, Config::default());
    }
}
