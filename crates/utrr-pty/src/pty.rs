use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::thread;

use rustix::fs::OFlags;
use rustix::io::{FdFlags, fcntl_setfd};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{Winsize, tcsetwinsize};

use crate::{Size, SpawnOptions};

/// Size of the single buffer the reader thread reuses for every read.
const READ_BUFFER_SIZE: usize = 64 * 1024;
/// Stack of the reader thread. The buffer lives on the heap to leave room for parsers.
const READER_STACK_SIZE: usize = 256 * 1024;

/// A child process attached to a pseudo-terminal.
///
/// Dropping it closes the terminal, terminates the child and reaps it.
pub struct Pty {
    master: File,
    child: Child,
}

impl Pty {
    /// Runs `options.program` in a new PTY.
    ///
    /// `on_data` receives every chunk read from the terminal, on the reader thread.
    /// `on_exit` runs once when the terminal closes, after the last chunk.
    pub fn spawn(
        options: &SpawnOptions,
        mut on_data: impl FnMut(&[u8]) + Send + 'static,
        on_exit: impl FnOnce() + Send + 'static,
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
        let child = command.spawn()?;
        // The parent must not keep the slave open or it would never see EOF.
        drop(command);

        let mut reader_file = File::from(master.try_clone()?);
        thread::Builder::new()
            .name("utrr-pty-reader".into())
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
                on_exit();
            })?;

        Ok(Self {
            master: File::from(master),
            child,
        })
    }

    /// The process id of the child.
    pub fn pid(&self) -> u32 {
        self.child.id()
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

    /// Writes all of `bytes` to the terminal.
    pub fn write_all(&self, bytes: &[u8]) -> io::Result<()> {
        // `Write` is implemented for `&File`, so a shared reference is enough.
        (&self.master).write_all(bytes)
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        // The reader thread is detached on purpose: a background job that outlives the
        // shell can keep the terminal open, and waiting for it here would hang. The
        // thread ends by itself when the last user of the terminal goes away.
        if let Err(error) = self.child.kill()
            && error.kind() != io::ErrorKind::InvalidInput
        {
            tracing::warn!(%error, "failed to terminate the child process");
        }
        if let Err(error) = self.child.wait() {
            tracing::warn!(%error, "failed to reap the child process");
        }
    }
}
