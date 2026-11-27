use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::{Condvar, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use rustix::fs::OFlags;
use rustix::io::{FdFlags, fcntl_setfd};
use rustix::process::{Pid, Signal, kill_process, kill_process_group};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{Winsize, tcgetpgrp, tcsetwinsize};

use crate::{Size, SpawnOptions};

/// Size of the single buffer the reader thread reuses for every read.
const READ_BUFFER_SIZE: usize = 64 * 1024;
/// Stack of the reader thread. The buffer lives on the heap to leave room for parsers.
const READER_STACK_SIZE: usize = 256 * 1024;
const WAITER_STACK_SIZE: usize = 64 * 1024;

/// How long a shell gets to react to `SIGHUP` before it is killed.
const HANGUP_GRACE: Duration = Duration::from_millis(500);
/// How long to wait for a killed shell to be reaped.
const KILL_GRACE: Duration = Duration::from_secs(1);

/// A program that runs in the foreground of the terminal instead of the shell, such as
/// `vim` or `cargo run`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForegroundProcess {
    /// The leader of the foreground process group.
    pub pid: u32,
    /// Its name, when the system tells it.
    pub name: Option<String>,
}

/// The process in the foreground of the terminal, whichever it is: the shell at its
/// prompt, or the program it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProcessInfo {
    /// The leader of the foreground process group.
    pub pid: u32,
    /// Its name, when the system tells it.
    pub name: Option<String>,
    /// Its working directory, when the system tells it.
    pub cwd: Option<PathBuf>,
}

/// Whether the child has exited, shared with the thread that waits for it.
#[derive(Default)]
struct ExitState {
    exited: Mutex<bool>,
    changed: Condvar,
}

impl ExitState {
    fn mark_exited(&self) {
        *self.exited.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.changed.notify_all();
    }

    fn has_exited(&self) -> bool {
        *self.exited.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until the child has exited or `timeout` passes; returns whether it exited.
    fn wait_for_exit(&self, timeout: Duration) -> bool {
        let guard = self.exited.lock().unwrap_or_else(PoisonError::into_inner);
        let (guard, _) = self
            .changed
            .wait_timeout_while(guard, timeout, |exited| !*exited)
            .unwrap_or_else(PoisonError::into_inner);
        *guard
    }
}

/// A child process attached to a pseudo-terminal.
///
/// Dropping it terminates the child and whatever it started, closes the terminal and
/// reaps the child, so nothing is left behind.
pub struct Pty {
    master: File,
    /// The child's pid. The child is a session leader, so this is also its process
    /// group id.
    pid: Pid,
    state: Arc<ExitState>,
}

impl Pty {
    /// Runs `options.program` in a new PTY.
    ///
    /// `on_data` receives every chunk read from the terminal, on the reader thread.
    /// `on_exit` runs once, on its own thread, after the child has exited and been reaped.
    /// It does not wait for the terminal to close, so a background process that keeps it
    /// open does not delay it. The status is `None` if waiting for the child failed.
    pub fn spawn(
        options: &SpawnOptions,
        mut on_data: impl FnMut(&[u8]) + Send + 'static,
        on_exit: impl FnOnce(Option<ExitStatus>) + Send + 'static,
    ) -> io::Result<Self> {
        let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY)?;
        // macOS has no O_CLOEXEC for openpt, so set it right after.
        fcntl_setfd(&master, FdFlags::CLOEXEC)?;
        grantpt(&master)?;
        unlockpt(&master)?;
        let slave_path = ptsname(&master, Vec::new())?;
        let slave: OwnedFd = rustix::fs::open(
            slave_path.as_c_str(),
            OFlags::RDWR | OFlags::NOCTTY | OFlags::CLOEXEC,
            rustix::fs::Mode::empty(),
        )?;

        // macOS rejects TIOCSWINSZ on a master whose slave is still closed, so the
        // size is set through the slave.
        tcsetwinsize(
            &slave,
            Winsize {
                ws_row: options.size.rows,
                ws_col: options.size.cols,
                ws_xpixel: 0,
                ws_ypixel: 0,
            },
        )?;

        let mut command = Command::new(&options.program);
        for name in &options.env_remove {
            command.env_remove(name);
        }
        if let Some(cwd) = &options.cwd {
            command.current_dir(cwd);
        }
        command
            .args(&options.args)
            .envs(options.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::from(slave.try_clone()?))
            .stdout(Stdio::from(slave.try_clone()?))
            .stderr(Stdio::from(slave));
        // SAFETY: the closure only makes async-signal-safe system calls (`setsid`,
        // `ioctl`) through rustix and touches no shared state.
        unsafe {
            command.pre_exec(|| {
                rustix::process::setsid()?;
                rustix::process::ioctl_tiocsctty(rustix::stdio::stdin())?;
                Ok(())
            });
        }
        let mut child = command.spawn()?;
        let pid = i32::try_from(child.id())
            .ok()
            .and_then(Pid::from_raw)
            .ok_or_else(|| io::Error::other("the child has an invalid pid"))?;
        // The parent must not keep the slave open or it would never see EOF.
        drop(command);

        let mut reader_file = File::from(master.try_clone()?);
        thread::Builder::new()
            .name("bamboo-pty-reader".into())
            .stack_size(READER_STACK_SIZE)
            .spawn(move || {
                let mut buffer = vec![0u8; READ_BUFFER_SIZE].into_boxed_slice();
                loop {
                    match reader_file.read(&mut buffer) {
                        // macOS reports a closed terminal as EOF, Linux as EIO.
                        Ok(0) => break,
                        Ok(read) => on_data(&buffer[..read]),
                        Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                        Err(error) => {
                            if error.raw_os_error() != Some(rustix::io::Errno::IO.raw_os_error()) {
                                tracing::warn!(%error, "PTY read failed");
                            }
                            break;
                        }
                    }
                }
            })?;

        let state = Arc::new(ExitState::default());
        let waiter_state = Arc::clone(&state);
        thread::Builder::new()
            .name("bamboo-pty-waiter".into())
            .stack_size(WAITER_STACK_SIZE)
            .spawn(move || {
                let status = match child.wait() {
                    Ok(status) => Some(status),
                    Err(error) => {
                        tracing::warn!(%error, "failed to wait for the child process");
                        None
                    }
                };
                waiter_state.mark_exited();
                on_exit(status);
            })?;

        Ok(Self {
            master: File::from(master),
            pid,
            state,
        })
    }

    /// The process id of the child.
    pub fn pid(&self) -> u32 {
        self.pid.as_raw_nonzero().get().unsigned_abs()
    }

    /// The working directory of the shell itself, not of the program in the foreground,
    /// as the system tells it. `None` once it has exited, or when the system does not
    /// answer.
    pub fn cwd(&self) -> Option<PathBuf> {
        if self.state.has_exited() {
            return None;
        }
        process_cwd(self.pid())
    }

    /// Tells the terminal its new size in cells. The kernel then sends `SIGWINCH` to
    /// the foreground process group, so the shell learns about it.
    pub fn resize(&self, size: Size) -> io::Result<()> {
        // The slave is open now (the shell holds it), so the master accepts the ioctl.
        tcsetwinsize(
            &self.master,
            Winsize {
                ws_row: size.rows,
                ws_col: size.cols,
                ws_xpixel: 0,
                ws_ypixel: 0,
            },
        )?;
        Ok(())
    }

    /// The program in the foreground of the terminal, if it is not the shell: the shell
    /// is the leader of its own process group, and a program it runs as a job gets
    /// another one. `None` while the shell is in the foreground, once it has exited, or
    /// when the system does not answer.
    pub fn foreground_process(&self) -> Option<ForegroundProcess> {
        if self.state.has_exited() {
            return None;
        }
        let group = tcgetpgrp(&self.master).ok()?;
        if group == self.pid {
            return None;
        }
        let pid = group.as_raw_nonzero().get().unsigned_abs();
        Some(ForegroundProcess {
            pid,
            name: process_name(pid),
        })
    }

    /// The process in the foreground of the terminal, with its name and its working
    /// directory: the shell while it waits at its prompt. `None` once the shell has
    /// exited, or when the system does not answer.
    pub fn foreground(&self) -> Option<ProcessInfo> {
        if self.state.has_exited() {
            return None;
        }
        let group = tcgetpgrp(&self.master).ok()?;
        let pid = group.as_raw_nonzero().get().unsigned_abs();
        Some(ProcessInfo {
            pid,
            name: process_name(pid),
            cwd: process_cwd(pid),
        })
    }

    /// Writes all of `bytes` to the terminal.
    pub fn write_all(&self, bytes: &[u8]) -> io::Result<()> {
        // `Write` is implemented for `&File`, so a shared reference is enough.
        (&self.master).write_all(bytes)
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        if !self.state.has_exited() {
            // The shell is a session leader, so its pid is also its group id. An
            // interactive shell forwards `SIGHUP` to its jobs, which sit in groups of
            // their own, and then exits.
            signal_group(self.pid, Signal::HUP);
            if !self.state.wait_for_exit(HANGUP_GRACE) {
                tracing::warn!("the shell ignored SIGHUP, killing it");
                signal_group(self.pid, Signal::KILL);
                if let Err(error) = kill_process(self.pid, Signal::KILL)
                    && error != rustix::io::Errno::SRCH
                {
                    tracing::warn!(%error, "failed to kill the child process");
                }
                if !self.state.wait_for_exit(KILL_GRACE) {
                    tracing::warn!("the child process did not exit after SIGKILL");
                }
            }
        }
        // Anything the shell left in its own group (it has been reaped, so the group
        // id cannot belong to a living process unless it still has members).
        signal_group(self.pid, Signal::KILL);
        // The reader thread is detached on purpose: a background job that outlives the
        // shell can keep the terminal open, and waiting for it here would hang. The
        // thread ends by itself when the last user of the terminal goes away.
    }
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    /// From libproc, part of libSystem: the name of a process, up to 2 × MAXCOMLEN bytes.
    fn proc_name(pid: i32, buffer: *mut std::ffi::c_void, size: u32) -> i32;
    /// From libproc: information of the kind `flavor` about a process, into `buffer`.
    /// Returns how many bytes it wrote, 0 or less on failure.
    fn proc_pidinfo(
        pid: i32,
        flavor: i32,
        arg: u64,
        buffer: *mut std::ffi::c_void,
        size: i32,
    ) -> i32;
}

/// `PROC_PIDVNODEPATHINFO`: the current and root directories of a process.
#[cfg(target_os = "macos")]
const PROC_PIDVNODEPATHINFO: i32 = 9;
/// Size of `struct proc_vnodepathinfo`: two `vnode_info_path`, each a `vnode_info`
/// (152 bytes) followed by a path of `MAXPATHLEN` (1024) bytes.
#[cfg(target_os = "macos")]
const VNODE_PATH_INFO_SIZE: usize = 2 * (VNODE_INFO_SIZE + 1024);
/// Size of `struct vnode_info`, where the path of the current directory starts.
#[cfg(target_os = "macos")]
const VNODE_INFO_SIZE: usize = 152;

/// The name of this machine, as `uname` gives it (`$HOST` in zsh).
pub fn hostname() -> String {
    rustix::system::uname()
        .nodename()
        .to_string_lossy()
        .into_owned()
}

/// The working directory of the process `pid`, or `None` when the system does not tell
/// it.
#[cfg(target_os = "macos")]
fn process_cwd(pid: u32) -> Option<PathBuf> {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let pid = i32::try_from(pid).ok()?;
    // Words, so that the buffer is aligned like the structure it receives.
    let mut buffer = [0u64; VNODE_PATH_INFO_SIZE / 8];
    let size = VNODE_PATH_INFO_SIZE as i32;
    // SAFETY: the buffer is valid for writes of `size` bytes, which is what the call is
    // told, and it is aligned for the structure; the call writes at most that much.
    let written = unsafe {
        proc_pidinfo(
            pid,
            PROC_PIDVNODEPATHINFO,
            0,
            buffer.as_mut_ptr().cast(),
            size,
        )
    };
    if usize::try_from(written).ok()? != VNODE_PATH_INFO_SIZE {
        return None;
    }
    // SAFETY: the words are plain bytes, and the slice covers exactly the buffer.
    let bytes: &[u8] =
        unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast(), VNODE_PATH_INFO_SIZE) };
    let path = &bytes[VNODE_INFO_SIZE..VNODE_INFO_SIZE + 1024];
    let end = path.iter().position(|&byte| byte == 0)?;
    (end > 0).then(|| PathBuf::from(OsStr::from_bytes(&path[..end])))
}

/// The working directory of the process `pid`, or `None` when the system does not tell
/// it.
#[cfg(not(target_os = "macos"))]
fn process_cwd(pid: u32) -> Option<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
}

/// The name of the process `pid`, or `None` when the system does not tell it.
#[cfg(target_os = "macos")]
fn process_name(pid: u32) -> Option<String> {
    let pid = i32::try_from(pid).ok()?;
    let mut buffer = [0u8; 64];
    // SAFETY: the buffer is valid for writes of its whole length, which is what the call
    // is told; it writes at most that many bytes and returns how many.
    let written = unsafe { proc_name(pid, buffer.as_mut_ptr().cast(), buffer.len() as u32) };
    let written = usize::try_from(written).ok().filter(|&len| len > 0)?;
    let name = String::from_utf8_lossy(&buffer[..written.min(buffer.len())]);
    Some(name.trim_end_matches('\0').to_string()).filter(|name| !name.is_empty())
}

/// The name of the process `pid`, or `None` when the system does not tell it.
#[cfg(not(target_os = "macos"))]
fn process_name(pid: u32) -> Option<String> {
    let name = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    Some(name.trim_end().to_string()).filter(|name| !name.is_empty())
}

/// Sends `signal` to the process group `group`, ignoring a group that is already gone.
fn signal_group(group: Pid, signal: Signal) {
    if let Err(error) = kill_process_group(group, signal)
        && error != rustix::io::Errno::SRCH
    {
        tracing::warn!(%error, ?signal, "failed to signal the process group");
    }
}
