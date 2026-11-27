//! Where the shell of a new session starts (`working-directory`, H10.3), apart from winit
//! so it can be tested.

use std::path::{Path, PathBuf};

use bamboo_config::WorkingDirectory;
use bamboo_term::CurrentDirectory;

/// What the active tab tells of its directory, for `inherit`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Inherited<'a> {
    /// The last directory its program said with `OSC 7`.
    pub osc: Option<&'a CurrentDirectory>,
    /// The directory of its shell, as the system tells it.
    pub system: Option<&'a Path>,
}

/// What does not depend on the tab.
#[derive(Clone, Copy, Debug)]
pub struct Env<'a> {
    pub home: Option<&'a Path>,
    /// The directory Bamboo itself runs in.
    pub own: Option<&'a Path>,
    /// The name of this machine.
    pub hostname: &'a str,
}

/// What [`Env`] borrows, read once at startup.
#[derive(Clone, Debug)]
pub struct Places {
    pub home: Option<PathBuf>,
    pub own: Option<PathBuf>,
    pub hostname: String,
}

impl Places {
    pub fn current() -> Self {
        Self {
            home: std::env::var_os("HOME")
                .filter(|home| !home.is_empty())
                .map(PathBuf::from),
            own: std::env::current_dir().ok(),
            hostname: bamboo_pty::hostname(),
        }
    }

    pub fn env(&self) -> Env<'_> {
        Env {
            home: self.home.as_deref(),
            own: self.own.as_deref(),
            hostname: &self.hostname,
        }
    }
}

/// Whether `path` is a folder on disk.
pub fn is_dir(path: &Path) -> bool {
    path.is_dir()
}

/// Whether a directory told by `OSC 7` with `host` is on this machine: no host,
/// `localhost` or the name of this machine, in any case.
pub fn is_local(host: &str, hostname: &str) -> bool {
    host.is_empty() || host.eq_ignore_ascii_case("localhost") || host.eq_ignore_ascii_case(hostname)
}

/// Where a new shell starts. `inherited` is `None` when there is no tab to inherit from:
/// the first one, and a new window of the sidebar. `None` leaves it where Bamboo is.
pub fn choose(
    setting: &WorkingDirectory,
    inherited: Option<Inherited>,
    env: &Env,
    is_dir: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let wanted = match setting {
        WorkingDirectory::Inherit => match inherited {
            Some(tab) => tab
                .osc
                .filter(|dir| is_local(&dir.host, env.hostname))
                .map(|dir| dir.path.clone())
                .or_else(|| tab.system.map(Path::to_path_buf))
                .or_else(|| env.home.map(Path::to_path_buf)),
            None => fresh(env),
        },
        WorkingDirectory::Home => env.home.map(Path::to_path_buf),
        WorkingDirectory::Path(path) => expand(path, env.home),
    };
    match wanted {
        Some(dir) if is_dir(&dir) => return Some(dir),
        Some(dir) => tracing::warn!(?dir, "not a folder: the shell starts in the home directory"),
        None => tracing::warn!(
            ?setting,
            "no directory: the shell starts in the home directory"
        ),
    }
    env.home.filter(|home| is_dir(home)).map(Path::to_path_buf)
}

/// Where a session with nothing to inherit from starts: where Bamboo was started, unless
/// that is `/` (the Finder, the Dock), then the home directory.
fn fresh(env: &Env) -> Option<PathBuf> {
    match env.own {
        Some(own) if own != Path::new("/") => Some(own.to_path_buf()),
        _ => env.home.map(Path::to_path_buf),
    }
}

/// `path` with a leading `~` made the home directory.
fn expand(path: &Path, home: Option<&Path>) -> Option<PathBuf> {
    match path.strip_prefix("~") {
        Ok(rest) => home.map(|home| home.join(rest)),
        Err(_) => Some(path.to_path_buf()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/Users/me";

    fn env(own: &'static str) -> Env<'static> {
        Env {
            home: Some(Path::new(HOME)),
            own: Some(Path::new(own)),
            hostname: "Mac.local",
        }
    }

    /// Every path is a folder except those with `gone` in them.
    fn exists(path: &Path) -> bool {
        !path.to_string_lossy().contains("gone")
    }

    fn osc(host: &str, path: &str) -> CurrentDirectory {
        CurrentDirectory {
            host: host.into(),
            path: path.into(),
        }
    }

    fn inherit(tab: Inherited) -> Option<PathBuf> {
        choose(&WorkingDirectory::Inherit, Some(tab), &env("/"), &exists)
    }

    #[test]
    fn local_hosts() {
        for host in ["", "localhost", "LOCALHOST", "Mac.local", "mac.LOCAL"] {
            assert!(is_local(host, "Mac.local"), "{host}");
        }
        for host in ["server", "Mac", "mac.local.other"] {
            assert!(!is_local(host, "Mac.local"), "{host}");
        }
    }

    #[test]
    fn inherit_prefers_osc_7_then_the_system_then_home() {
        let told = osc("Mac.local", "/told");
        let system = Path::new("/system");
        let both = Inherited {
            osc: Some(&told),
            system: Some(system),
        };
        assert_eq!(inherit(both), Some("/told".into()));
        let no_osc = Inherited {
            osc: None,
            system: Some(system),
        };
        assert_eq!(inherit(no_osc), Some("/system".into()));
        assert_eq!(inherit(Inherited::default()), Some(HOME.into()));
    }

    #[test]
    fn a_remote_directory_is_not_inherited() {
        let remote = osc("server", "/srv/app");
        let tab = Inherited {
            osc: Some(&remote),
            system: Some(Path::new("/system")),
        };
        assert_eq!(inherit(tab), Some("/system".into()));
    }

    #[test]
    fn home_and_paths() {
        let tab = Some(Inherited {
            system: Some(Path::new("/system")),
            ..Inherited::default()
        });
        let choose = |setting: WorkingDirectory| choose(&setting, tab, &env("/"), &exists);
        assert_eq!(choose(WorkingDirectory::Home), Some(HOME.into()));
        assert_eq!(
            choose(WorkingDirectory::Path("/tmp".into())),
            Some("/tmp".into())
        );
        assert_eq!(
            choose(WorkingDirectory::Path("~".into())),
            Some(HOME.into())
        );
        assert_eq!(
            choose(WorkingDirectory::Path("~/dev".into())),
            Some(format!("{HOME}/dev").into())
        );
    }

    #[test]
    fn a_missing_folder_falls_back_to_home() {
        let gone = osc("", "/gone");
        let tab = Inherited {
            osc: Some(&gone),
            ..Inherited::default()
        };
        assert_eq!(inherit(tab), Some(HOME.into()));
        let setting = WorkingDirectory::Path("/also/gone".into());
        assert_eq!(
            choose(&setting, None, &env("/"), &exists),
            Some(HOME.into())
        );
        // Without a home either, the shell stays where Bamboo is.
        let no_home = Env {
            home: None,
            ..env("/")
        };
        assert_eq!(choose(&setting, None, &no_home, &exists), None);
        assert_eq!(
            choose(
                &WorkingDirectory::Path("~/x".into()),
                None,
                &no_home,
                &exists
            ),
            None
        );
        let gone_home = Env {
            home: Some(Path::new("/gone/home")),
            ..env("/")
        };
        assert_eq!(choose(&setting, None, &gone_home, &exists), None);
    }

    #[test]
    fn nothing_to_inherit_starts_where_bamboo_was_started() {
        let inherit = WorkingDirectory::Inherit;
        // From a terminal.
        assert_eq!(
            choose(&inherit, None, &env("/Users/me/dev/bamboo"), &exists),
            Some("/Users/me/dev/bamboo".into())
        );
        // From the Finder or the Dock.
        assert_eq!(
            choose(&inherit, None, &env("/"), &exists),
            Some(HOME.into())
        );
        // `home` and a path do not care.
        assert_eq!(
            choose(
                &WorkingDirectory::Home,
                None,
                &env("/Users/me/dev"),
                &exists
            ),
            Some(HOME.into())
        );
        assert_eq!(
            choose(
                &WorkingDirectory::Path("/tmp".into()),
                None,
                &env("/x"),
                &exists
            ),
            Some("/tmp".into())
        );
    }
}
