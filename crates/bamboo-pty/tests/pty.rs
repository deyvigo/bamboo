//! Integration tests that run real programs inside a PTY.

use std::ffi::OsString;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use bamboo_pty::{Pty, Size, SpawnOptions};

const TIMEOUT: Duration = Duration::from_secs(10);

enum Event {
    Data(Vec<u8>),
    Exit(Option<ExitStatus>),
}

struct Session {
    pty: Pty,
    events: Receiver<Event>,
    output: Vec<u8>,
    exited: bool,
    exit_count: usize,
    status: Option<ExitStatus>,
}

fn options(program: &str, args: &[&str]) -> SpawnOptions {
    SpawnOptions {
        program: PathBuf::from(program),
        args: args.iter().map(OsString::from).collect(),
        env: vec![("TERM".into(), "xterm-256color".into())],
        env_remove: Vec::new(),
        cwd: None,
        size: Size::default(),
    }
}

impl Session {
    fn start(options: &SpawnOptions) -> Self {
        let (sender, events) = mpsc::channel();
        let data_sender = sender.clone();
        let pty = Pty::spawn(
            options,
            move |bytes| {
                let _ = data_sender.send(Event::Data(bytes.to_vec()));
            },
            move |status| {
                let _ = sender.send(Event::Exit(status));
            },
        )
        .expect("spawn PTY");
        Self {
            pty,
            events,
            output: Vec::new(),
            exited: false,
            exit_count: 0,
            status: None,
        }
    }

    fn send(&self, bytes: &[u8]) {
        self.pty.write_all(bytes).expect("write to PTY");
    }

    fn count(&self, needle: &[u8]) -> usize {
        self.output
            .windows(needle.len())
            .filter(|window| *window == needle)
            .count()
    }

    /// Reads until `needle` appears `times` times in the output, or the timeout expires.
    fn wait_for(&mut self, needle: &str, times: usize) -> bool {
        let deadline = Instant::now() + TIMEOUT;
        while self.count(needle.as_bytes()) < times {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match self.events.recv_timeout(remaining) {
                Ok(Event::Data(bytes)) => self.output.extend_from_slice(&bytes),
                // The exit report can overtake the last output, so keep reading.
                Ok(Event::Exit(status)) => self.record_exit(status),
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return false,
            }
        }
        true
    }

    fn record_exit(&mut self, status: Option<ExitStatus>) {
        self.exited = true;
        self.exit_count += 1;
        self.status = status;
    }

    fn wait_for_exit(&mut self) -> bool {
        let deadline = Instant::now() + TIMEOUT;
        while !self.exited {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match self.events.recv_timeout(remaining) {
                Ok(Event::Data(bytes)) => self.output.extend_from_slice(&bytes),
                Ok(Event::Exit(status)) => self.record_exit(status),
                Err(_) => return false,
            }
        }
        true
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.output).into_owned()
    }
}

/// An interactive `sh` that is waiting at its prompt. Input typed before that can be
/// discarded while the shell starts up, so tests that type wait for it first.
fn ready_sh() -> Session {
    let mut spawn = options("/bin/sh", &[]);
    spawn.env.push(("PS1".into(), "READY> ".into()));
    let mut session = Session::start(&spawn);
    assert!(
        session.wait_for("READY> ", 1),
        "no prompt: {}",
        session.text()
    );
    session
}

#[test]
fn zsh_starts_as_a_login_shell() {
    if !Path::new("/bin/zsh").exists() {
        eprintln!("skipping: /bin/zsh not found");
        return;
    }
    // `-f` skips the user's startup files so the test does not depend on them.
    let mut session = Session::start(&options("/bin/zsh", &["-l", "-f"]));
    session.send(b"[[ -o login ]] && echo LOGIN_$((6*7))\n");
    assert!(
        session.wait_for("LOGIN_42", 1),
        "output: {}",
        session.text()
    );
}

#[test]
fn environment_identifies_bamboo() {
    let mut spawn = options("/bin/sh", &[]);
    spawn.env.push(("TERM_PROGRAM".into(), "bamboo".into()));
    let mut session = Session::start(&spawn);
    session.send(b"echo \"$TERM:$TERM_PROGRAM\"\n");
    assert!(
        session.wait_for("xterm-256color:bamboo", 1),
        "output: {}",
        session.text()
    );
}

#[test]
fn removed_variables_do_not_reach_the_program() {
    let mut spawn = options("/bin/sh", &[]);
    // HOME is inherited from the test; TERM is removed and then set again.
    spawn.env_remove = vec!["HOME".into(), "TERM".into()];
    let mut session = Session::start(&spawn);
    session.send(b"echo \"[${HOME-unset}:$TERM]\"\n");
    assert!(
        session.wait_for("[unset:xterm-256color]", 1),
        "output: {}",
        session.text()
    );
}

#[test]
fn the_program_starts_in_the_directory_given_and_tells_it() {
    let dir = std::env::temp_dir().canonicalize().unwrap();
    let mut spawn = options("/bin/sh", &[]);
    spawn.env.push(("PS1".into(), "READY> ".into()));
    spawn.cwd = Some(dir.clone());
    let mut session = Session::start(&spawn);
    assert!(session.wait_for("READY> ", 1), "output: {}", session.text());
    assert_eq!(session.pty.cwd().as_deref(), Some(dir.as_path()));
    // The shell's own directory, even while another program runs in the foreground.
    session.send(b"cd / && sleep 5\n");
    let deadline = Instant::now() + TIMEOUT;
    while session.pty.cwd().as_deref() != Some(Path::new("/")) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(session.pty.cwd().as_deref(), Some(Path::new("/")));
    assert!(
        session.pty.foreground_process().is_some(),
        "sleep is in the foreground"
    );
}

#[test]
fn initial_size_is_visible_to_the_shell() {
    let mut session = ready_sh();
    session.send(b"stty size\n");
    assert!(session.wait_for("24 80", 1), "output: {}", session.text());
}

#[test]
fn resize_is_visible_to_the_shell() {
    let mut session = ready_sh();
    session.send(b"stty size\n");
    assert!(session.wait_for("24 80", 1), "output: {}", session.text());
    // Wait for the prompt to come back before typing again.
    assert!(session.wait_for("READY> ", 2), "output: {}", session.text());
    session
        .pty
        .resize(Size {
            rows: 31,
            cols: 101,
        })
        .expect("resize");
    session.send(b"stty size\n");
    assert!(session.wait_for("31 101", 1), "output: {}", session.text());
}

#[test]
fn tput_reports_the_new_size() {
    let mut session = ready_sh();
    session
        .pty
        .resize(Size { rows: 17, cols: 93 })
        .expect("resize");
    session.send(b"echo SIZE_$(tput cols)x$(tput lines)\n");
    assert!(
        session.wait_for("SIZE_93x17", 1),
        "output: {}",
        session.text()
    );
}

#[test]
fn the_shell_receives_sigwinch_on_resize() {
    // The program is passed as an argument, so the terminal never echoes the marker.
    let script = "trap 'echo GOT_WINCH' WINCH; echo READY; while :; do sleep 0.05; done";
    let mut session = Session::start(&options("/bin/sh", &["-c", script]));
    assert!(session.wait_for("READY", 1), "output: {}", session.text());
    session
        .pty
        .resize(Size { rows: 30, cols: 90 })
        .expect("resize");
    assert!(
        session.wait_for("GOT_WINCH", 1),
        "output: {}",
        session.text()
    );
}

#[test]
fn typed_text_and_enter_run_a_command() {
    let mut session = ready_sh();
    session.send(b"echo $((20+22))\r");
    assert!(session.wait_for("42", 1), "output: {}", session.text());
}

#[test]
fn backspace_erases_one_character() {
    let mut session = Session::start(&options("/bin/cat", &[]));
    session.send(b"abX\x7fc\r");
    assert!(
        session.wait_for("abc\r\n", 1),
        "output: {:?}",
        session.text()
    );
}

#[test]
fn ctrl_c_interrupts_the_foreground_command() {
    let mut session = ready_sh();
    session.send(b"sleep 60\r");
    assert!(
        session.wait_for("sleep 60", 1),
        "output: {}",
        session.text()
    );
    // Give the shell time to start `sleep` so it is the foreground process.
    std::thread::sleep(Duration::from_millis(500));
    session.send(&[0x03]);
    session.send(b"echo $((20+22))\r");
    assert!(session.wait_for("42", 1), "output: {}", session.text());
}

#[test]
fn unicode_text_round_trips() {
    let mut session = Session::start(&options("/bin/cat", &[]));
    session.send("áéñ€日本\r".as_bytes());
    // Once from the terminal echo and once from `cat`.
    assert!(
        session.wait_for("áéñ€日本\r\n", 2),
        "output: {:?}",
        session.text()
    );
}

#[test]
fn reports_when_the_program_exits() {
    let mut session = Session::start(&options("/bin/sh", &["-c", "echo bye"]));
    // The exit report can arrive before the last output, so wait for both.
    assert!(session.wait_for("bye", 1), "output: {}", session.text());
    assert!(session.wait_for_exit());
}

#[test]
fn dropping_the_pty_reaps_the_child() {
    let session = Session::start(&options("/bin/sh", &["-c", "sleep 60"]));
    let pid = rustix::process::Pid::from_raw(i32::try_from(session.pty.pid()).unwrap())
        .expect("valid pid");
    assert!(rustix::process::test_kill_process(pid).is_ok());
    drop(session);
    assert_eq!(
        rustix::process::test_kill_process(pid),
        Err(rustix::io::Errno::SRCH),
        "child process still exists"
    );
}

// ---- Shell exit and cleanup (H1.4) ----

impl Session {
    /// Collects events for `duration`, to check that nothing else arrives.
    fn drain(&mut self, duration: Duration) {
        let deadline = Instant::now() + duration;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match self.events.recv_timeout(remaining) {
                Ok(Event::Data(bytes)) => self.output.extend_from_slice(&bytes),
                Ok(Event::Exit(status)) => self.record_exit(status),
                Err(_) => return,
            }
        }
    }
}

/// The last `<marker><digits>-END` in `text`. Requiring the terminator means a number
/// cut short by a chunk boundary, or the shell echoing the typed command (which has no
/// digits), is never mistaken for the real output.
fn number_after(text: &str, marker: &str) -> Option<i32> {
    text.match_indices(marker)
        .filter_map(|(start, _)| {
            let rest = &text[start + marker.len()..];
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            let terminated = rest[digits.len()..].starts_with("-END");
            terminated.then(|| digits.parse().ok()).flatten()
        })
        .last()
}

impl Session {
    /// Reads until `needle` appears after the last `anchor` in the output.
    fn wait_for_after(&mut self, anchor: &str, needle: &str) {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let text = self.text();
            if let Some(start) = text.rfind(anchor)
                && text[start..].contains(needle)
            {
                return;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            match self.events.recv_timeout(remaining) {
                Ok(Event::Data(bytes)) => self.output.extend_from_slice(&bytes),
                Ok(Event::Exit(status)) => self.record_exit(status),
                Err(_) => panic!("no `{needle}` after `{anchor}`: {}", self.text()),
            }
        }
    }

    /// Reads until `<marker><digits>-END` shows up, and returns the number.
    fn wait_for_number(&mut self, marker: &str) -> i32 {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            if let Some(number) = number_after(&self.text(), marker) {
                return number;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            match self.events.recv_timeout(remaining) {
                Ok(Event::Data(bytes)) => self.output.extend_from_slice(&bytes),
                Ok(Event::Exit(status)) => self.record_exit(status),
                Err(_) => panic!("no `{marker}<pid>-END` in the output: {}", self.text()),
            }
        }
    }
}

fn process_exists(pid: i32) -> bool {
    let pid = rustix::process::Pid::from_raw(pid).expect("valid pid");
    rustix::process::test_kill_process(pid).is_ok()
}

/// Waits for a process to disappear; it may take a moment to be reaped by `launchd`.
fn wait_until_gone(pid: i32) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while process_exists(pid) {
        if Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

#[test]
fn exit_reports_the_exit_code() {
    let mut session = Session::start(&options("/bin/sh", &["-c", "exit 3"]));
    assert!(session.wait_for_exit());
    assert_eq!(session.status.and_then(|status| status.code()), Some(3));
}

#[test]
fn a_clean_exit_reports_code_zero() {
    let mut session = Session::start(&options("/bin/sh", &["-c", "true"]));
    assert!(session.wait_for_exit());
    assert_eq!(session.status.and_then(|status| status.code()), Some(0));
}

#[test]
fn a_killed_shell_reports_the_signal() {
    let mut session = Session::start(&options("/bin/sh", &["-c", "kill -9 $$"]));
    assert!(session.wait_for_exit());
    assert_eq!(session.status.and_then(|status| status.signal()), Some(9));
}

#[test]
fn exit_is_reported_exactly_once() {
    let mut session = Session::start(&options("/bin/sh", &["-c", "echo done"]));
    assert!(session.wait_for_exit());
    session.drain(Duration::from_millis(300));
    assert_eq!(session.exit_count, 1);
}

#[test]
fn typing_exit_ends_the_session() {
    let mut session = ready_sh();
    session.send(b"exit 7\r");
    assert!(session.wait_for_exit(), "output: {}", session.text());
    assert_eq!(session.status.and_then(|status| status.code()), Some(7));
}

#[test]
fn a_background_process_does_not_delay_the_exit_report() {
    // `sleep` inherits the terminal, so it stays open long after the shell is gone.
    let started = Instant::now();
    let mut session = Session::start(&options("/bin/sh", &["-c", "sleep 30 & exit 0"]));
    assert!(session.wait_for_exit());
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "took {:?}",
        started.elapsed()
    );
}

#[test]
fn dropping_kills_what_the_shell_left_in_its_group() {
    let mut session = Session::start(&options(
        "/bin/sh",
        // `trap '' HUP` is inherited by `sleep`, so the kernel's hangup when the shell
        // exits cannot end it early: only the `SIGKILL` from dropping the `Pty` can.
        &["-c", "trap '' HUP; sleep 60 & echo BG_$!-END; exit 0"],
    ));
    let sleep = session.wait_for_number("BG_");
    assert!(session.wait_for_exit());
    assert!(
        process_exists(sleep),
        "the background process should be running"
    );
    drop(session);
    assert!(wait_until_gone(sleep), "the background process survived");
}

#[test]
fn dropping_ends_a_command_the_shell_is_waiting_for() {
    let mut session = Session::start(&options(
        "/bin/sh",
        &["-c", "sleep 60 & echo BG_$!-END; wait"],
    ));
    let sleep = session.wait_for_number("BG_");
    let shell = i32::try_from(session.pty.pid()).unwrap();
    drop(session);
    assert!(wait_until_gone(shell), "the shell survived");
    assert!(wait_until_gone(sleep), "the child command survived");
}

#[test]
fn dropping_ends_the_jobs_of_an_interactive_zsh() {
    if !Path::new("/bin/zsh").exists() {
        eprintln!("skipping: /bin/zsh not found");
        return;
    }
    // `-f` skips the startup files; `-i` enables job control, so the job gets a process
    // group of its own and only the shell's own `SIGHUP` handling can reach it.
    let mut session = Session::start(&options("/bin/zsh", &["-f", "-i"]));
    session.send(b"PS1='IDLE> '\r");
    session.send(b"sleep 60 &\r");
    // `${!}` rather than `$!-END`: interactive zsh would read `!-` as history expansion.
    session.send(b"echo JOB_${!}-END\r");
    let job = session.wait_for_number("JOB_");
    // Close once zsh has been idle at its prompt for a moment, as a user would. In the
    // few milliseconds right after a command finishes, zsh can exit on `SIGHUP` without
    // hanging up its jobs: that is zsh's own timing, not something the terminal controls.
    session.wait_for_after("-END", "IDLE> ");
    session.drain(Duration::from_millis(300));
    assert!(process_exists(job), "the job should be running");
    let shell = i32::try_from(session.pty.pid()).unwrap();
    drop(session);
    assert!(wait_until_gone(shell), "zsh survived");
    assert!(wait_until_gone(job), "the background job was orphaned");
}

#[test]
fn a_shell_that_ignores_sighup_is_killed() {
    let script = "trap '' HUP; echo READY; while :; do sleep 1; done";
    let mut session = Session::start(&options("/bin/sh", &["-c", script]));
    assert!(session.wait_for("READY", 1), "output: {}", session.text());
    let shell = i32::try_from(session.pty.pid()).unwrap();
    let started = Instant::now();
    drop(session);
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "dropping took {:?}",
        started.elapsed()
    );
    assert!(wait_until_gone(shell), "the shell survived SIGKILL");
}

// --- the program in the foreground (H8.2: R2) ---

/// Waits until `check` holds for the foreground of `session`, or the timeout expires.
fn foreground_becomes(
    session: &Session,
    check: impl Fn(Option<&bamboo_pty::ForegroundProcess>) -> bool,
) -> Option<bamboo_pty::ForegroundProcess> {
    let deadline = Instant::now() + TIMEOUT;
    loop {
        let foreground = session.pty.foreground_process();
        if check(foreground.as_ref()) || Instant::now() > deadline {
            return foreground;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_shell_at_its_prompt_has_nothing_in_the_foreground() {
    let session = ready_sh();
    assert_eq!(session.pty.foreground_process(), None);
}

#[test]
fn a_running_command_is_in_the_foreground_until_it_ends() {
    let mut session = ready_sh();
    session.send(b"sleep 30\r");
    let running = foreground_becomes(&session, |foreground| foreground.is_some())
        .expect("sleep is in the foreground");
    assert_ne!(running.pid, session.pty.pid());
    assert_eq!(running.name.as_deref(), Some("sleep"));
    session.send(&[0x03]);
    assert_eq!(
        foreground_becomes(&session, |foreground| foreground.is_none()),
        None,
        "back at the prompt: {}",
        session.text()
    );
    // The prompt is back as well.
    assert!(session.wait_for("READY> ", 2), "output: {}", session.text());
}

#[test]
fn a_job_in_the_background_does_not_count() {
    let mut session = ready_sh();
    session.send(b"sleep 30 &\r");
    assert!(session.wait_for("READY> ", 2), "output: {}", session.text());
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(session.pty.foreground_process(), None);
}

#[test]
fn an_exited_shell_has_nothing_in_the_foreground() {
    let mut session = ready_sh();
    session.send(b"exit\r");
    assert!(session.wait_for_exit(), "output: {}", session.text());
    assert_eq!(session.pty.foreground_process(), None);
}

// --- the foreground with its directory (H8.4: R2) ---

/// Waits until the foreground passes `check`, and gives it.
fn foreground_info_becomes(
    session: &Session,
    check: impl Fn(&bamboo_pty::ProcessInfo) -> bool,
) -> Option<bamboo_pty::ProcessInfo> {
    let deadline = Instant::now() + TIMEOUT;
    loop {
        let foreground = session.pty.foreground();
        if foreground.as_ref().is_some_and(&check) || Instant::now() > deadline {
            return foreground;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn canonical(path: &Path) -> std::path::PathBuf {
    path.canonicalize().unwrap()
}

#[test]
fn a_shell_at_its_prompt_is_the_foreground_with_its_directory() {
    let session = ready_sh();
    let shell = session.pty.foreground().expect("the shell answers");
    // `/bin/sh` is `bash` on macOS and often `dash` on Linux.
    assert!(
        matches!(shell.name.as_deref(), Some("sh" | "bash" | "dash")),
        "{:?}",
        shell.name
    );
    let here = std::env::current_dir().unwrap();
    assert_eq!(shell.cwd.map(|cwd| canonical(&cwd)), Some(canonical(&here)));
}

#[test]
fn the_directory_follows_cd() {
    let session = ready_sh();
    let target = canonical(&std::env::temp_dir());
    session.send(format!("cd '{}'\r", target.display()).as_bytes());
    let moved = foreground_info_becomes(&session, |info| {
        info.cwd.as_deref().map(canonical).as_deref() == Some(target.as_path())
    });
    assert_eq!(
        moved.and_then(|info| info.cwd).map(|cwd| canonical(&cwd)),
        Some(target)
    );
}

#[test]
fn a_running_command_is_the_foreground_by_name() {
    let session = ready_sh();
    session.send(b"sleep 30\r");
    let running = foreground_info_becomes(&session, |info| info.name.as_deref() == Some("sleep"));
    assert_eq!(running.and_then(|info| info.name).as_deref(), Some("sleep"));
    session.send(b"\x03");
    let back = foreground_info_becomes(&session, |info| info.name.as_deref() != Some("sleep"));
    assert_ne!(back.and_then(|info| info.name).as_deref(), Some("sleep"));
}

#[test]
fn an_exited_shell_has_no_foreground() {
    let session = ready_sh();
    session.send(b"exit\r");
    let deadline = Instant::now() + TIMEOUT;
    while session.pty.foreground().is_some() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(session.pty.foreground(), None);
}

#[test]
fn the_hostname_is_the_one_zsh_sees() {
    let output = std::process::Command::new("/bin/zsh")
        .args(["-f", "-c", "print -r -- $HOST"])
        .output()
        .unwrap();
    let host = String::from_utf8(output.stdout).unwrap();
    assert_eq!(bamboo_pty::hostname(), host.trim_end());
}
