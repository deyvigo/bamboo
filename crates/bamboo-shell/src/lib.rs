//! zsh integration: the scripts Bamboo injects through `ZDOTDIR`, where they are put on
//! disk and the variables that make zsh load them. See `docs/integracion-zsh.md`.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The `.zshenv` zsh reads first: it puts `ZDOTDIR` back and loads the user's files.
pub const ZSHENV: &str = include_str!("../../../shell-integration/zsh/.zshenv");
/// The hooks, loaded by [`ZSHENV`] in interactive shells.
pub const BAMBOO_ZSH: &str = include_str!("../../../shell-integration/zsh/bamboo.zsh");

/// The files of the zsh integration, by name.
const FILES: [(&str, &str); 2] = [(".zshenv", ZSHENV), ("bamboo.zsh", BAMBOO_ZSH)];

/// Where the user's `ZDOTDIR` travels while zsh starts.
pub const ORIGINAL_ZDOTDIR: &str = "BAMBOO_ZSH_ZDOTDIR";

/// Where Bamboo keeps its resources: `$XDG_DATA_HOME/bamboo`, or `~/.local/share/bamboo`.
pub fn resources_dir_with(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let set = |name: &str| env(name).filter(|value| !value.is_empty());
    if let Some(dir) = set("XDG_DATA_HOME") {
        return Some(Path::new(&dir).join("bamboo"));
    }
    set("HOME").map(|home| Path::new(&home).join(".local/share/bamboo"))
}

/// [`resources_dir_with`] on the real environment.
pub fn resources_dir() -> Option<PathBuf> {
    resources_dir_with(&|name| std::env::var(name).ok())
}

/// Puts the zsh integration in `resources/shell-integration/zsh` and returns that folder.
/// A file is only written when it is missing or different, and then at once: a file
/// beside it, renamed over it.
pub fn install(resources: &Path) -> io::Result<PathBuf> {
    let dir = resources.join("shell-integration/zsh");
    fs::create_dir_all(&dir)?;
    for (name, content) in FILES {
        let path = dir.join(name);
        if fs::read(&path).is_ok_and(|old| old == content.as_bytes()) {
            continue;
        }
        let temporary = dir.join(format!("{name}.tmp-{}", std::process::id()));
        fs::write(&temporary, content)?;
        if let Err(error) = fs::rename(&temporary, &path) {
            let _ = fs::remove_file(&temporary);
            return Err(error);
        }
    }
    Ok(dir)
}

/// The changes to the environment of a shell that inject the integration.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Injection {
    /// Variables to add or replace.
    pub set: Vec<(OsString, OsString)>,
    /// Variables the shell must not get.
    pub remove: Vec<OsString>,
}

/// Whether `program` is zsh: its file is named `zsh`.
pub fn is_zsh(program: &Path) -> bool {
    program.file_name() == Some(OsStr::new("zsh"))
}

/// What makes `program` load the integration in `dir` when it is zsh, given the
/// `ZDOTDIR` Bamboo was started with. `None` for any other shell.
pub fn zsh_env(program: &Path, zdotdir: Option<OsString>, dir: &Path) -> Option<Injection> {
    if !is_zsh(program) {
        return None;
    }
    let mut injection = Injection {
        set: vec![("ZDOTDIR".into(), dir.into())],
        remove: Vec::new(),
    };
    match zdotdir {
        Some(value) => injection.set.push((ORIGINAL_ZDOTDIR.into(), value)),
        None => injection.remove.push(ORIGINAL_ZDOTDIR.into()),
    }
    Some(injection)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        |name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        }
    }

    #[test]
    fn resources_follow_xdg_then_home() {
        let dir = resources_dir_with(&env(&[("XDG_DATA_HOME", "/data"), ("HOME", "/h")]));
        assert_eq!(dir.unwrap(), Path::new("/data/bamboo"));
        let dir = resources_dir_with(&env(&[("XDG_DATA_HOME", ""), ("HOME", "/h")]));
        assert_eq!(dir.unwrap(), Path::new("/h/.local/share/bamboo"));
        assert_eq!(resources_dir_with(&env(&[("HOME", "")])), None);
    }

    fn temporary(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bamboo-shell-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn install_writes_the_files_once() {
        let resources = temporary("install");
        let dir = install(&resources).unwrap();
        assert_eq!(dir, resources.join("shell-integration/zsh"));
        assert_eq!(fs::read_to_string(dir.join(".zshenv")).unwrap(), ZSHENV);
        assert_eq!(
            fs::read_to_string(dir.join("bamboo.zsh")).unwrap(),
            BAMBOO_ZSH
        );
        let written = fs::metadata(dir.join(".zshenv"))
            .unwrap()
            .modified()
            .unwrap();

        std::thread::sleep(std::time::Duration::from_millis(20));
        install(&resources).unwrap();
        let again = fs::metadata(dir.join(".zshenv"))
            .unwrap()
            .modified()
            .unwrap();
        assert_eq!(written, again, "an equal file is not written again");

        fs::write(dir.join("bamboo.zsh"), "changed").unwrap();
        install(&resources).unwrap();
        assert_eq!(
            fs::read_to_string(dir.join("bamboo.zsh")).unwrap(),
            BAMBOO_ZSH
        );
        let names: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 2, "no temporary file is left: {names:?}");
        fs::remove_dir_all(&resources).unwrap();
    }

    #[test]
    fn install_fails_where_it_cannot_write() {
        let resources = temporary("blocked");
        fs::create_dir_all(resources.parent().unwrap()).unwrap();
        // A file where the folder should be.
        fs::write(&resources, "").unwrap();
        assert!(install(&resources).is_err());
        fs::remove_file(&resources).unwrap();
    }

    #[test]
    fn only_zsh_is_injected() {
        let dir = Path::new("/r/shell-integration/zsh");
        for zsh in ["/bin/zsh", "/opt/homebrew/bin/zsh"] {
            assert!(zsh_env(Path::new(zsh), None, dir).is_some(), "{zsh}");
        }
        for other in ["/bin/bash", "/usr/local/bin/fish", "/bin/zsh5"] {
            assert_eq!(zsh_env(Path::new(other), None, dir), None, "{other}");
        }
    }

    #[test]
    fn the_original_zdotdir_travels_apart() {
        let dir = Path::new("/r/zsh");
        let zsh = Path::new("/bin/zsh");
        let zdotdir = ("ZDOTDIR".into(), OsString::from("/r/zsh"));

        let unset = zsh_env(zsh, None, dir).unwrap();
        assert_eq!(unset.set, std::slice::from_ref(&zdotdir));
        assert_eq!(unset.remove, [OsString::from(ORIGINAL_ZDOTDIR)]);

        for value in ["/u/zdot", ""] {
            let set = zsh_env(zsh, Some(value.into()), dir).unwrap();
            assert_eq!(
                set.set,
                [zdotdir.clone(), (ORIGINAL_ZDOTDIR.into(), value.into())]
            );
            assert!(set.remove.is_empty());
        }
    }
}
