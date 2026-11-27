//! The title of a tab: `tab-title-format` with its variables, and the title a program
//! asks for with `OSC 0` or `OSC 2`.

use std::fmt;
use std::path::Path;

/// The format of `tab-title-format` when the file does not set it.
pub const DEFAULT_TITLE_FORMAT: &str = "{process} · {cwd}";

/// A variable of the format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Var {
    Process,
    Cwd,
    Title,
    Index,
}

const VARS: &[(&str, Var)] = &[
    ("process", Var::Process),
    ("cwd", Var::Cwd),
    ("title", Var::Title),
    ("index", Var::Index),
];

#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece {
    Text(String),
    Var(Var),
}

/// A `{word}` of the format that is not one of its variables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownVariable(pub String);

impl fmt::Display for UnknownVariable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unknown variable `{{{}}}`; use {{process}}, {{cwd}}, {{title}} or {{index}}",
            self.0
        )
    }
}

impl std::error::Error for UnknownVariable {}

/// What the variables of a tab are worth when its title is made.
#[derive(Clone, Copy, Debug, Default)]
pub struct TitleVars<'a> {
    /// The name of the program in the foreground; `None` while the shell waits at its
    /// prompt.
    pub process: Option<&'a str>,
    /// Its working directory.
    pub cwd: Option<&'a Path>,
    /// The home directory, written `~` at the start of `cwd`.
    pub home: Option<&'a Path>,
    /// The title set with `OSC 0`, `1` or `2`, for `{title}`.
    pub title: Option<&'a str>,
    /// The title the running program set, shown instead of the format: see
    /// [`ProgramTitle`].
    pub program_title: Option<&'a str>,
    /// The position of the tab, from 1.
    pub index: usize,
    /// The name of the shell, when nothing else gives a title.
    pub shell: &'a str,
}

/// The text of `tab-title-format`, read once: text with `{process}`, `{cwd}`, `{title}`
/// and `{index}` in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TitleFormat {
    pieces: Vec<Piece>,
}

impl Default for TitleFormat {
    fn default() -> Self {
        Self::parse(DEFAULT_TITLE_FORMAT).unwrap_or(Self { pieces: Vec::new() })
    }
}

impl TitleFormat {
    /// Reads a format. A `{word}` that is not a variable is an error; any other `{` or
    /// `}` is text.
    pub fn parse(text: &str) -> Result<Self, UnknownVariable> {
        let mut pieces = Vec::new();
        let mut literal = String::new();
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            literal.push_str(&rest[..open]);
            let after = &rest[open + 1..];
            let word = after
                .find('}')
                .map(|close| &after[..close])
                .filter(|word| is_word(word));
            match word {
                Some(word) => {
                    let var = VARS
                        .iter()
                        .find(|(name, _)| *name == word)
                        .map(|(_, var)| *var)
                        .ok_or_else(|| UnknownVariable(word.to_string()))?;
                    if !literal.is_empty() {
                        pieces.push(Piece::Text(std::mem::take(&mut literal)));
                    }
                    pieces.push(Piece::Var(var));
                    rest = &after[word.len() + 1..];
                }
                None => {
                    literal.push('{');
                    rest = after;
                }
            }
        }
        literal.push_str(rest);
        if !literal.is_empty() {
            pieces.push(Piece::Text(literal));
        }
        Ok(Self { pieces })
    }

    /// Whether the format shows the title of the program itself.
    pub fn has_title(&self) -> bool {
        self.pieces.contains(&Piece::Var(Var::Title))
    }

    /// The format with its variables replaced. The blanks and separators of the format
    /// left at the ends by empty variables go (`{process} · {cwd}` at the prompt is the
    /// directory alone). When nothing is left, the process, and without it the shell.
    pub fn expand(&self, vars: &TitleVars<'_>) -> String {
        // Each part, and whether it is text of the format.
        let mut parts: Vec<(String, bool)> = self
            .pieces
            .iter()
            .map(|piece| match piece {
                Piece::Text(text) => (text.clone(), true),
                Piece::Var(var) => (value(*var, vars), false),
            })
            .collect();
        for part in parts.iter_mut().filter(|part| !part.0.is_empty()) {
            if !part.1 {
                break;
            }
            part.0 = part.0.trim_start_matches(is_separator).to_string();
            if !part.0.is_empty() {
                break;
            }
        }
        for part in parts.iter_mut().rev().filter(|part| !part.0.is_empty()) {
            if !part.1 {
                break;
            }
            part.0 = part.0.trim_end_matches(is_separator).to_string();
            if !part.0.is_empty() {
                break;
            }
        }
        let out: String = parts.into_iter().map(|part| part.0).collect();
        let trimmed = out.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
        vars.process
            .filter(|process| !process.is_empty())
            .unwrap_or(vars.shell)
            .to_string()
    }

    /// The title the tab shows: the one the running program set, unless the format
    /// places titles itself with `{title}`; otherwise the format.
    pub fn tab_title(&self, vars: &TitleVars<'_>) -> String {
        match vars.program_title {
            Some(title) if !self.has_title() && !title.trim().is_empty() => {
                title.trim().to_string()
            }
            _ => self.expand(vars),
        }
    }
}

/// What `var` is worth in `vars`.
fn value(var: Var, vars: &TitleVars<'_>) -> String {
    match var {
        Var::Process => vars.process.unwrap_or_default().to_string(),
        Var::Cwd => vars
            .cwd
            .map(|cwd| home_relative(cwd, vars.home))
            .unwrap_or_default(),
        Var::Title => vars.title.unwrap_or_default().trim().to_string(),
        Var::Index => vars.index.to_string(),
    }
}

/// What the text of a format may have between two variables to separate them.
fn is_separator(ch: char) -> bool {
    ch.is_whitespace() || matches!(ch, '·' | '•' | '|' | '-' | '–' | '—' | ':' | ',')
}

/// Which title of the program a tab shows, as the shell sets them too.
///
/// Shells such as oh-my-zsh set a title at every prompt (`user@host: ~`) and another
/// when a command starts (the whole command line). At the first prompt of a tab, before
/// any command, the tab shows the title of the shell, as Ghostty does; at the prompts
/// after it, its format. While a program runs, it shows the title, unless it is the one
/// that was there at the prompt, which says nothing of the program (it may even be what
/// the last program left, such as vim's).
#[derive(Clone, Debug, Default)]
pub struct ProgramTitle {
    at_prompt: Option<String>,
}

impl ProgramTitle {
    /// Takes in the title now, with the shell at its prompt or not, and gives the one
    /// to show over the format. `entered` says whether a command was entered in the tab
    /// (a line ended with `enter`).
    pub fn observe<'a>(
        &mut self,
        at_prompt: bool,
        entered: bool,
        title: Option<&'a str>,
    ) -> Option<&'a str> {
        if at_prompt {
            if self.at_prompt.as_deref() != title {
                self.at_prompt = title.map(str::to_owned);
            }
            return title.filter(|_| !entered);
        }
        title.filter(|title| Some(*title) != self.at_prompt.as_deref())
    }
}

/// The name inside `{}`: letters, digits and `_`, at least one.
fn is_word(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

/// `path` with the home directory at its start written `~`.
/// The last folder of `path`, as the sidebar shows it: `~` for the home directory, `/`
/// for the root, and the name of the folder otherwise (`/Users/ana/dev` is `dev`).
pub fn folder_name(path: &Path, home: Option<&Path>) -> String {
    if home.is_some_and(|home| home.parent().is_some() && home == path) {
        return "~".to_string();
    }
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

pub fn home_relative(path: &Path, home: Option<&Path>) -> String {
    if let Some(rest) = home
        .filter(|home| home.parent().is_some())
        .and_then(|home| path.strip_prefix(home).ok())
    {
        return if rest.as_os_str().is_empty() {
            "~".to_string()
        } else {
            format!("~/{}", rest.display())
        };
    }
    path.display().to_string()
}

#[cfg(test)]
mod folder_tests {
    use super::*;

    #[test]
    fn the_folder_is_the_last_name_of_the_path_or_a_tilde_at_home() {
        let home = Some(Path::new("/Users/ana"));
        assert_eq!(folder_name(Path::new("/Users/ana"), home), "~");
        assert_eq!(folder_name(Path::new("/Users/ana/dev"), home), "dev");
        assert_eq!(
            folder_name(Path::new("/Users/ana/dev/ondesanmarcos"), home),
            "ondesanmarcos"
        );
        assert_eq!(folder_name(Path::new("/srv/app/"), home), "app");
        assert_eq!(folder_name(Path::new("/"), home), "/");
        assert_eq!(folder_name(Path::new("/Users/ana"), None), "ana");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars<'a>() -> TitleVars<'a> {
        TitleVars {
            process: Some("vim"),
            cwd: Some(Path::new("/Users/ana/dev/Bamboo")),
            home: Some(Path::new("/Users/ana")),
            title: None,
            program_title: None,
            index: 3,
            shell: "zsh",
        }
    }

    fn expand(format: &str, vars: &TitleVars<'_>) -> String {
        TitleFormat::parse(format).unwrap().expand(vars)
    }

    #[test]
    fn the_default_format_is_the_process_and_the_directory() {
        assert_eq!(TitleFormat::default().expand(&vars()), "vim · ~/dev/Bamboo");
        assert!(!TitleFormat::default().has_title());
    }

    #[test]
    fn every_variable_is_replaced() {
        let vars = TitleVars {
            title: Some("main.rs"),
            ..vars()
        };
        assert_eq!(
            expand("{index}: {process} in {cwd} ({title})", &vars),
            "3: vim in ~/dev/Bamboo (main.rs)"
        );
        assert_eq!(expand("{process}{process}", &vars), "vimvim");
    }

    #[test]
    fn a_word_that_is_not_a_variable_is_an_error() {
        assert_eq!(
            TitleFormat::parse("{process} {pid}"),
            Err(UnknownVariable("pid".into()))
        );
        assert_eq!(
            TitleFormat::parse("{Process}"),
            Err(UnknownVariable("Process".into()))
        );
        assert_eq!(
            UnknownVariable("pid".into()).to_string(),
            "unknown variable `{pid}`; use {process}, {cwd}, {title} or {index}"
        );
    }

    #[test]
    fn other_braces_are_text() {
        assert_eq!(expand("{ {process} }", &vars()), "{ vim }");
        assert_eq!(expand("}{", &vars()), "}{");
        assert_eq!(expand("{a b}", &vars()), "{a b}");
        assert_eq!(expand("{}", &vars()), "{}");
        assert_eq!(expand("{{index}}", &vars()), "{3}");
        assert_eq!(expand("{process", &vars()), "{process");
    }

    #[test]
    fn the_home_is_written_as_a_tilde() {
        let home = Some(Path::new("/Users/ana"));
        assert_eq!(home_relative(Path::new("/Users/ana"), home), "~");
        assert_eq!(home_relative(Path::new("/Users/ana/x"), home), "~/x");
        assert_eq!(
            home_relative(Path::new("/Users/anabel"), home),
            "/Users/anabel"
        );
        assert_eq!(home_relative(Path::new("/tmp"), home), "/tmp");
        assert_eq!(home_relative(Path::new("/tmp"), None), "/tmp");
        assert_eq!(
            home_relative(Path::new("/etc"), Some(Path::new("/"))),
            "/etc",
            "a home at the root is not abbreviated"
        );
    }

    #[test]
    fn what_is_unknown_is_empty_and_the_separators_it_leaves_at_the_ends_go() {
        let vars = TitleVars {
            cwd: None,
            ..vars()
        };
        assert_eq!(expand("{process} · {cwd}", &vars), "vim");
        assert_eq!(expand("  {title}  {process} ", &vars), "vim");
        let at_prompt = TitleVars {
            process: None,
            ..self::vars()
        };
        assert_eq!(expand("{process} · {cwd}", &at_prompt), "~/dev/Bamboo");
        assert_eq!(expand("{index}: {process}", &at_prompt), "3");
        assert_eq!(expand("{process} — {cwd} |", &at_prompt), "~/dev/Bamboo");
    }

    #[test]
    fn separators_inside_values_and_between_full_variables_stay() {
        let vars = TitleVars {
            cwd: Some(Path::new("/srv/a-")),
            ..vars()
        };
        assert_eq!(expand("{process} · {cwd}", &vars), "vim · /srv/a-");
        assert_eq!(expand("- {process} -", &vars), "vim");
        let dashed = TitleVars {
            process: Some("-zsh"),
            ..self::vars()
        };
        assert_eq!(expand("{process}", &dashed), "-zsh");
    }

    #[test]
    fn at_the_prompt_the_format_alone_is_the_shell() {
        let at_prompt = TitleVars {
            process: None,
            cwd: None,
            ..vars()
        };
        assert_eq!(expand("{process}", &at_prompt), "zsh");
        assert_eq!(TitleFormat::default().expand(&at_prompt), "zsh");
    }

    #[test]
    fn an_empty_title_falls_back_to_the_process_then_the_shell() {
        let some = vars();
        assert_eq!(expand("{title}", &some), "vim");
        assert_eq!(expand("", &some), "vim");
        let none = TitleVars {
            process: None,
            ..vars()
        };
        assert_eq!(expand("{title}", &none), "zsh");
    }

    #[test]
    fn the_title_of_the_program_wins_unless_the_format_places_it() {
        let with_title = TitleVars {
            title: Some("  user@host: ~  "),
            program_title: Some("  user@host: ~  "),
            ..vars()
        };
        let default = TitleFormat::default();
        assert_eq!(default.tab_title(&with_title), "user@host: ~");
        assert_eq!(default.tab_title(&vars()), "vim · ~/dev/Bamboo");
        let blank = TitleVars {
            program_title: Some("  "),
            ..vars()
        };
        assert_eq!(default.tab_title(&blank), "vim · ~/dev/Bamboo");
        let placed = TitleFormat::parse("{title} ({process})").unwrap();
        assert!(placed.has_title());
        assert_eq!(placed.tab_title(&with_title), "user@host: ~ (vim)");
    }

    #[test]
    fn the_first_prompt_shows_the_title_of_the_shell_and_the_next_ones_do_not() {
        let mut program = ProgramTitle::default();
        assert_eq!(
            program.observe(true, false, Some("user@host: ~")),
            Some("user@host: ~")
        );
        assert_eq!(program.observe(true, false, None), None);
        assert_eq!(program.observe(true, true, Some("user@host: ~/dev")), None);
    }

    #[test]
    fn a_command_shows_the_title_it_set_and_not_the_one_of_the_prompt() {
        let mut program = ProgramTitle::default();
        program.observe(true, true, Some("user@host: ~"));
        assert_eq!(program.observe(false, true, Some("user@host: ~")), None);
        assert_eq!(
            program.observe(false, true, Some("caffeinate -d")),
            Some("caffeinate -d")
        );
        assert_eq!(program.observe(false, true, None), None);
    }

    #[test]
    fn what_a_program_leaves_at_the_prompt_is_not_shown_for_the_next() {
        let mut program = ProgramTitle::default();
        assert_eq!(program.observe(false, true, Some("vim")), Some("vim"));
        program.observe(true, true, Some("Thanks for flying Vim"));
        assert_eq!(
            program.observe(false, true, Some("Thanks for flying Vim")),
            None
        );
        assert_eq!(program.observe(false, true, Some("vim")), Some("vim"));
    }
}
