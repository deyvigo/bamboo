use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

/// Terminal size in character cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub rows: u16,
    pub cols: u16,
}

impl Default for Size {
    fn default() -> Self {
        Self { rows: 24, cols: 80 }
    }
}

/// What to run inside the PTY and how.
#[derive(Clone, Debug)]
pub struct SpawnOptions {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// Variables added to, or replacing, the inherited environment.
    pub env: Vec<(OsString, OsString)>,
    /// Inherited variables the program must not get. `env` is applied after them.
    pub env_remove: Vec<OsString>,
    /// The directory it starts in; `None` is Bamboo's own.
    pub cwd: Option<PathBuf>,
    pub size: Size,
}

impl SpawnOptions {
    /// The user's login shell: `$SHELL` or `/bin/zsh`, run with `-l`.
    pub fn default_shell() -> Self {
        let program = env::var_os("SHELL")
            .filter(|shell| !shell.is_empty())
            .map_or_else(|| PathBuf::from("/bin/zsh"), PathBuf::from);
        Self {
            program,
            args: vec![OsString::from("-l")],
            env: terminal_env(env::var_os("LANG").is_some()),
            env_remove: Vec::new(),
            cwd: None,
            size: Size::default(),
        }
    }
}

/// The variables that identify Bamboo to programs running inside it.
fn terminal_env(has_lang: bool) -> Vec<(OsString, OsString)> {
    let mut vars = vec![
        ("TERM".into(), "xterm-256color".into()),
        ("COLORTERM".into(), "truecolor".into()),
        ("TERM_PROGRAM".into(), "bamboo".into()),
        (
            "TERM_PROGRAM_VERSION".into(),
            env!("CARGO_PKG_VERSION").into(),
        ),
    ];
    if !has_lang {
        vars.push(("LANG".into(), "en_US.UTF-8".into()));
    }
    vars
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value<'a>(vars: &'a [(OsString, OsString)], name: &str) -> Option<&'a OsString> {
        vars.iter().find(|(key, _)| key == name).map(|(_, v)| v)
    }

    #[test]
    fn env_identifies_the_terminal() {
        let vars = terminal_env(true);
        assert_eq!(value(&vars, "TERM").unwrap(), "xterm-256color");
        assert_eq!(value(&vars, "COLORTERM").unwrap(), "truecolor");
        assert_eq!(value(&vars, "TERM_PROGRAM").unwrap(), "bamboo");
        assert_eq!(
            value(&vars, "TERM_PROGRAM_VERSION").unwrap(),
            env!("CARGO_PKG_VERSION")
        );
    }

    #[test]
    fn lang_is_only_set_when_missing() {
        assert!(value(&terminal_env(true), "LANG").is_none());
        assert_eq!(value(&terminal_env(false), "LANG").unwrap(), "en_US.UTF-8");
    }

    #[test]
    fn default_shell_is_a_login_shell() {
        let options = SpawnOptions::default_shell();
        assert_eq!(options.args, [OsString::from("-l")]);
        assert_eq!(options.size, Size { rows: 24, cols: 80 });
    }
}
