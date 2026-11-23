//! Integration tests that run real programs inside a PTY.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use utrr_pty::{Pty, Size, SpawnOptions};

const TIMEOUT: Duration = Duration::from_secs(10);

enum Event {
    Data(Vec<u8>),
    Exit,
}

struct Session {
    pty: Pty,
    events: Receiver<Event>,
    output: Vec<u8>,
    exited: bool,
}

fn options(program: &str, args: &[&str]) -> SpawnOptions {
    SpawnOptions {
        program: PathBuf::from(program),
        args: args.iter().map(OsString::from).collect(),
        env: vec![("TERM".into(), "xterm-256color".into())],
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
            move || {
                let _ = sender.send(Event::Exit);
            },
        )
        .expect("spawn PTY");
        Self {
            pty,
            events,
            output: Vec::new(),
            exited: false,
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
                Ok(Event::Exit) => {
                    self.exited = true;
                    return self.count(needle.as_bytes()) >= times;
                }
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return false,
            }
        }
        true
    }

    fn wait_for_exit(&mut self) -> bool {
        let deadline = Instant::now() + TIMEOUT;
        while !self.exited {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match self.events.recv_timeout(remaining) {
                Ok(Event::Data(bytes)) => self.output.extend_from_slice(&bytes),
                Ok(Event::Exit) => self.exited = true,
                Err(_) => return false,
            }
        }
        true
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.output).into_owned()
    }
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
fn environment_identifies_utrr() {
    let mut spawn = options("/bin/sh", &[]);
    spawn.env.push(("TERM_PROGRAM".into(), "utrr".into()));
    let mut session = Session::start(&spawn);
    session.send(b"echo \"$TERM:$TERM_PROGRAM\"\n");
    assert!(
        session.wait_for("xterm-256color:utrr", 1),
        "output: {}",
        session.text()
    );
}

#[test]
fn initial_size_is_visible_to_the_shell() {
    let mut session = Session::start(&options("/bin/sh", &[]));
    session.send(b"stty size\n");
    assert!(session.wait_for("24 80", 1), "output: {}", session.text());
}

#[test]
fn resize_is_visible_to_the_shell() {
    let mut session = Session::start(&options("/bin/sh", &[]));
    session.send(b"stty size\n");
    assert!(session.wait_for("24 80", 1), "output: {}", session.text());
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
    let mut session = Session::start(&options("/bin/sh", &[]));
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
    let mut session = Session::start(&options("/bin/sh", &[]));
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
    let mut session = Session::start(&options("/bin/sh", &[]));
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
    assert!(session.wait_for_exit());
    assert!(session.text().contains("bye"), "output: {}", session.text());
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
