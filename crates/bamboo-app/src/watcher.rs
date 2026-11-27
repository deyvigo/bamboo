//! What tells the application that the configuration should be read again: a watch on
//! the directories where the file may be, and the `SIGUSR2` signal.
//!
//! Neither polls. `notify` brings its own thread, blocked until the system reports a
//! change, and the signal thread is blocked until a signal arrives; the application adds
//! no timer.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use signal_hook::consts::SIGUSR2;
use signal_hook::iterator::Signals;

/// Turns a burst of events into one reload: it is due once `quiet` has passed since the
/// last event. A save usually makes several (write, rename, attributes).
///
/// It knows nothing about the clock: the caller passes the instants, as with the blink.
#[derive(Debug)]
pub struct Debounce {
    quiet: Duration,
    last_event: Option<Instant>,
}

impl Debounce {
    pub fn new(quiet: Duration) -> Self {
        Self {
            quiet,
            last_event: None,
        }
    }

    /// A change happened at `now`.
    pub fn event(&mut self, now: Instant) {
        self.last_event = Some(now);
    }

    /// Forgets the pending change, because it is being handled some other way.
    pub fn clear(&mut self) {
        self.last_event = None;
    }

    /// When the reload is due, or `None` with nothing pending: the event loop sleeps
    /// until then, or without a deadline.
    pub fn deadline(&self) -> Option<Instant> {
        self.last_event.map(|last| last + self.quiet)
    }

    /// Whether the reload is due at `now`. It answers `true` once per burst.
    pub fn due(&mut self, now: Instant) -> bool {
        match self.deadline() {
            Some(deadline) if now >= deadline => {
                self.last_event = None;
                true
            }
            _ => false,
        }
    }
}

/// The directories to watch: the ones the candidate files live in that exist, without
/// repeats. A directory that does not exist yet is not watched.
fn watched_dirs(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    for path in paths {
        let dir = match path.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
            _ => PathBuf::from("."),
        };
        if dir.is_dir() && !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs
}

/// The file names that count: a change to any other file of the directory does not.
fn file_names(paths: &[PathBuf]) -> Vec<OsString> {
    let mut names: Vec<OsString> = Vec::new();
    for name in paths.iter().filter_map(|path| path.file_name()) {
        if !names.iter().any(|known| known == name) {
            names.push(name.to_os_string());
        }
    }
    names
}

/// Whether the event is a change to one of the files: reading is not.
fn relevant(event: &Event, names: &[OsString]) -> bool {
    !matches!(event.kind, EventKind::Access(_))
        && event
            .paths
            .iter()
            .filter_map(|path| path.file_name())
            .any(|name| names.iter().any(|known| known == name))
}

/// Keeps the watch alive: dropping it stops it.
pub struct ConfigWatcher {
    watcher: RecommendedWatcher,
    /// The directories being watched.
    dirs: Vec<PathBuf>,
    /// The names of the files that count, shared with the callback of the watcher.
    names: Arc<Mutex<Vec<OsString>>>,
}

impl ConfigWatcher {
    /// Points the watch at `paths`: the directories that now matter are watched, the ones
    /// that no longer do are let go, and the file names that count change. The
    /// configuration asks for it after each reload, since an `include` may have come or
    /// gone. A directory that does not exist is not watched.
    pub fn retarget(&mut self, paths: &[PathBuf]) {
        let wanted = watched_dirs(paths);
        for dir in self.dirs.clone() {
            if !wanted.contains(&dir) {
                if let Err(error) = self.watcher.unwatch(&dir) {
                    tracing::debug!(%error, dir = %dir.display(), "cannot stop watching");
                }
                self.dirs.retain(|known| *known != dir);
            }
        }
        for dir in wanted {
            if self.dirs.contains(&dir) {
                continue;
            }
            match self.watcher.watch(&dir, RecursiveMode::NonRecursive) {
                Ok(()) => self.dirs.push(dir),
                Err(error) => tracing::warn!(%error, dir = %dir.display(), "cannot watch"),
            }
        }
        *self.names.lock().unwrap_or_else(PoisonError::into_inner) = file_names(paths);
    }
}

/// Watches the directories of `paths` (without descending into them, so a save that
/// writes a new file and renames it over the old one is seen, and so is creating the
/// file), and calls `on_change` for each change to a file with one of their names.
///
/// `on_change` runs on the thread of the watcher: it must be quick and never wait.
/// It fails when no directory exists or the system refuses to watch.
pub fn watch(
    paths: &[PathBuf],
    on_change: impl Fn() + Send + 'static,
) -> anyhow::Result<ConfigWatcher> {
    let dirs = watched_dirs(paths);
    if dirs.is_empty() {
        bail!("none of the directories where the configuration file may be exists");
    }
    let names = Arc::new(Mutex::new(file_names(paths)));
    let shared = Arc::clone(&names);
    let mut watcher =
        notify::recommended_watcher(move |result: notify::Result<Event>| match result {
            Ok(event) => {
                let names = shared.lock().unwrap_or_else(PoisonError::into_inner);
                if relevant(&event, &names) {
                    drop(names);
                    on_change();
                }
            }
            Err(error) => tracing::warn!(%error, "the configuration watcher reported an error"),
        })
        .context("failed to create the file watcher")?;
    let mut watching = Vec::new();
    for dir in dirs {
        match watcher.watch(&dir, RecursiveMode::NonRecursive) {
            Ok(()) => watching.push(dir),
            Err(error) => tracing::warn!(%error, dir = %dir.display(), "cannot watch"),
        }
    }
    if watching.is_empty() {
        bail!("the system refused to watch every directory");
    }
    Ok(ConfigWatcher {
        watcher,
        dirs: watching,
        names,
    })
}

/// Calls `on_signal` each time the process receives `SIGUSR2`, from a thread of its own
/// that stays blocked until a signal arrives. Without it, `SIGUSR2` would end the process.
pub fn on_reload_signal(on_signal: impl Fn() + Send + 'static) -> std::io::Result<()> {
    let mut signals = Signals::new([SIGUSR2])?;
    std::thread::Builder::new()
        .name("bamboo-signals".into())
        .spawn(move || {
            for _ in signals.forever() {
                on_signal();
            }
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::sync::mpsc::{self, Receiver};

    use super::*;

    const QUIET: Duration = Duration::from_millis(50);

    fn ms(base: Instant, millis: u64) -> Instant {
        base + Duration::from_millis(millis)
    }

    // --- the debounce (R2) ---

    #[test]
    fn nothing_is_pending_at_first() {
        let mut debounce = Debounce::new(QUIET);
        assert_eq!(debounce.deadline(), None);
        assert!(!debounce.due(Instant::now()));
    }

    #[test]
    fn an_event_is_due_after_the_quiet_time() {
        let base = Instant::now();
        let mut debounce = Debounce::new(QUIET);
        debounce.event(base);
        assert_eq!(debounce.deadline(), Some(ms(base, 50)));
        assert!(!debounce.due(ms(base, 49)));
        assert!(debounce.due(ms(base, 50)));
    }

    #[test]
    fn a_burst_gives_one_reload_after_the_last_event() {
        let base = Instant::now();
        let mut debounce = Debounce::new(QUIET);
        for at in [0, 10, 20, 40] {
            debounce.event(ms(base, at));
        }
        assert_eq!(debounce.deadline(), Some(ms(base, 90)));
        assert!(!debounce.due(ms(base, 89)));
        assert!(debounce.due(ms(base, 90)));
        assert!(!debounce.due(ms(base, 500)), "once per burst");
        assert_eq!(debounce.deadline(), None);
    }

    #[test]
    fn an_event_while_waiting_pushes_the_deadline_back() {
        let base = Instant::now();
        let mut debounce = Debounce::new(QUIET);
        debounce.event(base);
        debounce.event(ms(base, 45));
        assert!(!debounce.due(ms(base, 60)));
        assert!(debounce.due(ms(base, 95)));
    }

    #[test]
    fn a_new_burst_after_a_reload_starts_again() {
        let base = Instant::now();
        let mut debounce = Debounce::new(QUIET);
        debounce.event(base);
        assert!(debounce.due(ms(base, 60)));
        debounce.event(ms(base, 1000));
        assert!(!debounce.due(ms(base, 1010)));
        assert!(debounce.due(ms(base, 1050)));
    }

    #[test]
    fn clearing_forgets_the_pending_reload() {
        let base = Instant::now();
        let mut debounce = Debounce::new(QUIET);
        debounce.event(base);
        debounce.clear();
        assert_eq!(debounce.deadline(), None);
        assert!(!debounce.due(ms(base, 500)));
    }

    // --- which directories and events count (R1) ---

    fn unique_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bamboo-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // FSEvents reports the real path of the directory.
        fs::canonicalize(&dir).unwrap()
    }

    #[test]
    fn only_the_directories_that_exist_are_watched_once_each() {
        let dir = unique_dir("dirs");
        let paths = [
            dir.join("a.conf"),
            dir.join("b.conf"),
            dir.join("missing/bamboo.conf"),
        ];
        assert_eq!(watched_dirs(&paths), std::slice::from_ref(&dir));
        assert!(watched_dirs(&[dir.join("missing/bamboo.conf")]).is_empty());
        assert!(watched_dirs(&[]).is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_bare_file_name_is_looked_for_in_the_current_directory() {
        assert_eq!(
            watched_dirs(&[PathBuf::from("bamboo.conf")]),
            [PathBuf::from(".")]
        );
    }

    #[test]
    fn the_file_names_are_the_ones_of_the_candidates() {
        let paths = [
            PathBuf::from("/custom/my.conf"),
            PathBuf::from("/xdg/bamboo/bamboo.conf"),
            PathBuf::from("/home/me/.config/bamboo/bamboo.conf"),
        ];
        assert_eq!(
            file_names(&paths),
            [OsString::from("my.conf"), OsString::from("bamboo.conf")]
        );
    }

    fn event(kind: EventKind, path: &str) -> Event {
        Event::new(kind).add_path(PathBuf::from(path))
    }

    #[test]
    fn writes_renames_creations_and_removals_of_the_file_count() {
        use notify::event::{CreateKind, ModifyKind, RemoveKind, RenameMode};
        let names = [OsString::from("bamboo.conf")];
        for kind in [
            EventKind::Create(CreateKind::File),
            EventKind::Modify(ModifyKind::Data(notify::event::DataChange::Any)),
            EventKind::Modify(ModifyKind::Name(RenameMode::To)),
            EventKind::Remove(RemoveKind::File),
            EventKind::Any,
        ] {
            assert!(relevant(&event(kind, "/x/bamboo.conf"), &names), "{kind:?}");
        }
    }

    #[test]
    fn reading_the_file_or_changing_another_one_does_not_count() {
        use notify::event::{AccessKind, CreateKind};
        let names = [OsString::from("bamboo.conf")];
        assert!(!relevant(
            &event(EventKind::Access(AccessKind::Any), "/x/bamboo.conf"),
            &names
        ));
        assert!(!relevant(
            &event(EventKind::Create(CreateKind::File), "/x/other.conf"),
            &names
        ));
        assert!(!relevant(&Event::new(EventKind::Any), &names));
    }

    #[test]
    fn a_rename_over_the_file_counts_when_either_path_is_it() {
        use notify::event::{ModifyKind, RenameMode};
        let names = [OsString::from("bamboo.conf")];
        let rename = Event::new(EventKind::Modify(ModifyKind::Name(RenameMode::Both)))
            .add_path(PathBuf::from("/x/.bamboo.conf.swp"))
            .add_path(PathBuf::from("/x/bamboo.conf"));
        assert!(relevant(&rename, &names));
    }

    // --- the real watcher (R1, R3) ---

    /// Waits for a notification and then for things to settle, so one save is one check.
    fn heard(receiver: &Receiver<()>) -> bool {
        receiver.recv_timeout(Duration::from_secs(5)).is_ok()
    }

    fn quiet(receiver: &Receiver<()>) {
        while receiver.recv_timeout(Duration::from_millis(400)).is_ok() {}
    }

    fn watcher_for(dir: &Path) -> (ConfigWatcher, Receiver<()>) {
        let (sender, receiver) = mpsc::channel();
        let watcher = watch(&[dir.join("bamboo.conf")], move || {
            let _ = sender.send(());
        })
        .expect("watch");
        // Let the watch settle and drop what it reports about the directory itself.
        std::thread::sleep(Duration::from_millis(300));
        quiet(&receiver);
        (watcher, receiver)
    }

    #[test]
    fn creating_writing_and_replacing_the_file_are_all_heard() {
        let dir = unique_dir("save");
        let (_watcher, heard_by) = watcher_for(&dir);
        let file = dir.join("bamboo.conf");

        fs::write(&file, "font-size = 10\n").unwrap();
        assert!(heard(&heard_by), "creating the file");
        quiet(&heard_by);

        fs::write(&file, "font-size = 11\n").unwrap();
        assert!(heard(&heard_by), "writing it");
        quiet(&heard_by);

        // What `vim` and most editors do: write a new file and rename it over the old.
        let temporary = dir.join(".bamboo.conf.tmp");
        fs::write(&temporary, "font-size = 12\n").unwrap();
        fs::rename(&temporary, &file).unwrap();
        assert!(heard(&heard_by), "an atomic save");
        quiet(&heard_by);

        fs::remove_file(&file).unwrap();
        assert!(heard(&heard_by), "removing it");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn another_file_in_the_directory_is_not_heard() {
        let dir = unique_dir("other");
        let (_watcher, heard_by) = watcher_for(&dir);
        fs::write(dir.join("notes.txt"), "hello").unwrap();
        assert!(
            heard_by.recv_timeout(Duration::from_millis(800)).is_err(),
            "a file with another name is ignored"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn without_any_directory_the_watch_fails_and_the_application_goes_on() {
        let dir = unique_dir("none");
        let missing = dir.join("nothing/here/bamboo.conf");
        let result = watch(&[missing], || {});
        assert!(result.is_err());
        assert!(watch(&[], || {}).is_err());
        let _ = fs::remove_dir_all(dir);
    }

    // --- the signal (R16) ---

    #[test]
    fn sigusr2_calls_the_handler_instead_of_ending_the_process() {
        let (sender, receiver) = mpsc::channel();
        on_reload_signal(move || {
            let _ = sender.send(());
        })
        .expect("register the signal");
        signal_hook::low_level::raise(SIGUSR2).expect("raise");
        assert!(heard(&receiver));
    }

    // --- following the files the configuration includes (H4.4: R12) ---

    #[test]
    fn retargeting_watches_the_files_of_a_new_include_and_lets_go_of_the_old_ones() {
        let main_dir = unique_dir("retarget-main");
        let other = unique_dir("retarget-other");
        let (mut watcher, heard_by) = watcher_for(&main_dir);
        let included = other.join("colors.conf");

        // Before: a file of another directory is not heard.
        fs::write(&included, "background = #000001\n").unwrap();
        assert!(heard_by.recv_timeout(Duration::from_millis(800)).is_err());

        // The configuration now includes it.
        watcher.retarget(&[main_dir.join("bamboo.conf"), included.clone()]);
        std::thread::sleep(Duration::from_millis(300));
        quiet(&heard_by);
        fs::write(&included, "background = #000002\n").unwrap();
        assert!(heard(&heard_by), "the included file is heard");
        quiet(&heard_by);
        fs::write(main_dir.join("bamboo.conf"), "font-size = 9\n").unwrap();
        assert!(heard(&heard_by), "the main file still is");
        quiet(&heard_by);

        // It does not any more.
        watcher.retarget(&[main_dir.join("bamboo.conf")]);
        std::thread::sleep(Duration::from_millis(300));
        quiet(&heard_by);
        fs::write(&included, "background = #000003\n").unwrap();
        assert!(heard_by.recv_timeout(Duration::from_millis(800)).is_err());
        assert_eq!(watcher.dirs, std::slice::from_ref(&main_dir));
        let _ = fs::remove_dir_all(main_dir);
        let _ = fs::remove_dir_all(other);
    }

    #[test]
    fn retargeting_changes_which_names_in_a_directory_count() {
        let dir = unique_dir("retarget-names");
        let (mut watcher, heard_by) = watcher_for(&dir);
        fs::write(dir.join("theme.conf"), "x").unwrap();
        assert!(heard_by.recv_timeout(Duration::from_millis(800)).is_err());
        watcher.retarget(&[dir.join("bamboo.conf"), dir.join("theme.conf")]);
        fs::write(dir.join("theme.conf"), "y").unwrap();
        assert!(heard(&heard_by));
        assert_eq!(watcher.dirs.len(), 1, "one directory, watched once");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn retargeting_to_a_directory_that_does_not_exist_keeps_the_rest() {
        let dir = unique_dir("retarget-missing");
        let (mut watcher, _heard_by) = watcher_for(&dir);
        watcher.retarget(&[dir.join("bamboo.conf"), dir.join("nothing/theme.conf")]);
        assert_eq!(watcher.dirs, std::slice::from_ref(&dir));
        let _ = fs::remove_dir_all(dir);
    }
}
