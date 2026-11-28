//! Measures of Bamboo without a window.
//!
//! - `bamboo-bench latency`: the trip Bamboo makes for each typed key (H12.1). A
//!   character goes to a terminal running `cat`; its echo is read, parsed into a
//!   `Terminal`, and the grid is built and drawn into a texture, waiting for the GPU.
//! - `bamboo-bench memory [--check FILE | --write FILE]`: the memory of the process with
//!   sessions open, with a long history, and after opening and closing many (H12.2).

use std::process::ExitCode;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use bamboo_bench::memory::{self, PHASES};
use bamboo_bench::summary;
use bamboo_pty::{Pty, Size, SpawnOptions};
use bamboo_render::OffscreenGrid;
use bamboo_term::{Processor, Terminal};

#[cfg(feature = "mimalloc")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

const ROWS: usize = 24;
const COLS: usize = 80;
const WARMUP: usize = 50;
const SAMPLES: usize = 1000;
/// Characters typed on a line before it is sent, well within a line of the terminal.
const LINE: usize = 60;
const TIMEOUT: Duration = Duration::from_secs(2);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["latency"] => latency(),
        ["memory"] => memory_phases().map(|_| ()),
        ["memory", "--check", file] => memory_check(file),
        ["memory-phase", name] => memory_phase(name),
        ["memory", "--write", file] => memory_phases().and_then(|values| {
            std::fs::write(file, memory::format(&values)).map_err(|error| error.to_string())
        }),
        _ => {
            eprintln!("usage: bamboo-bench latency | memory [--check FILE | --write FILE]");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("bamboo-bench: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The size of the terminal of a session: a large window.
const SESSION_ROWS: usize = 50;
const SESSION_COLS: usize = 200;
/// Time for the threads of closed sessions to end before measuring.
const SETTLE: Duration = Duration::from_millis(300);

/// A session as Bamboo keeps one: a terminal fed by `cat` on a PTY.
struct Session {
    _terminal: Arc<Mutex<(Terminal, Processor)>>,
    _pty: Pty,
}

fn open_session() -> Result<Session, String> {
    let terminal = Arc::new(Mutex::new((
        Terminal::new(SESSION_ROWS, SESSION_COLS),
        Processor::new(),
    )));
    let reader = Arc::clone(&terminal);
    let pty = Pty::spawn(
        &cat_options(SESSION_ROWS, SESSION_COLS),
        move |bytes| {
            let mut guard = reader.lock().unwrap_or_else(PoisonError::into_inner);
            let (terminal, processor) = &mut *guard;
            processor.advance(terminal, bytes);
        },
        |_| {},
    )
    .map_err(|error| format!("cannot start cat: {error}"))?;
    Ok(Session {
        _terminal: terminal,
        _pty: pty,
    })
}

fn cat_options(rows: usize, cols: usize) -> SpawnOptions {
    SpawnOptions {
        program: "/bin/cat".into(),
        args: Vec::new(),
        env: Vec::new(),
        env_remove: Vec::new(),
        cwd: None,
        size: Size {
            rows: rows as u16,
            cols: cols as u16,
        },
    }
}

/// The footprint in MB once the threads of closed sessions ended.
fn settled_mb() -> Result<f64, String> {
    std::thread::sleep(SETTLE);
    memory::footprint()
        .map(memory::mb)
        .ok_or_else(|| "the footprint of the process is not available".to_string())
}

/// 10 000 lines of 200 random letters, as in H6.3.
fn history_text() -> Vec<u8> {
    let mut seed: u32 = 0x2545_f491;
    let mut text = Vec::with_capacity(10_000 * 202);
    for _ in 0..10_000 {
        for _ in 0..SESSION_COLS {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            text.push(b'a' + (seed % 26) as u8);
        }
        text.extend_from_slice(b"\r\n");
    }
    text
}

/// Runs each phase in a process of its own, so one does not reuse the memory another
/// freed, printing each one, and gives their values.
fn memory_phases() -> Result<Vec<(&'static str, f64)>, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let mut values = Vec::new();
    for (name, what) in PHASES {
        let output = std::process::Command::new(&exe)
            .args(["memory-phase", name])
            .output()
            .map_err(|error| error.to_string())?;
        let text = String::from_utf8_lossy(&output.stdout);
        if !output.status.success() {
            return Err(format!(
                "{name}: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        let mut words = text.split_whitespace();
        let value: f64 = words
            .next()
            .and_then(|word| word.parse().ok())
            .ok_or_else(|| format!("{name}: unexpected output `{}`", text.trim()))?;
        let detail = words.collect::<Vec<_>>().join(" ");
        let detail = if detail.is_empty() {
            detail
        } else {
            format!(" {detail}")
        };
        println!("{name:<12} {value:>7.2} MB  {what}{detail}");
        values.push((name, value));
    }
    Ok(values)
}

/// Runs one phase in this process and prints its value in MB, then what it adds.
fn memory_phase(name: &str) -> Result<(), String> {
    let base = settled_mb()?;
    let (value, detail) = match name {
        "base" => (base, String::new()),
        "one-session" => {
            let _session = open_session()?;
            let one = settled_mb()?;
            (one, format!(" (+{:.2})", one - base))
        }
        "per-session" => {
            let _first = open_session()?;
            let one = settled_mb()?;
            let _more: Vec<Session> = (0..50).map(|_| open_session()).collect::<Result<_, _>>()?;
            let all = settled_mb()?;
            ((all - one) / 50.0, format!(" ({all:.2} MB in all)"))
        }
        "history" => {
            let _session = open_session()?;
            let before = settled_mb()?;
            let mut terminal = Terminal::new(SESSION_ROWS, SESSION_COLS);
            let mut processor = Processor::new();
            for slice in history_text().chunks(8 * 1024) {
                processor.advance(&mut terminal, slice);
            }
            (settled_mb()? - before, String::new())
        }
        "open-close" => {
            let _session = open_session()?;
            let one = settled_mb()?;
            for _ in 0..3 {
                let sessions: Vec<Session> =
                    (0..100).map(|_| open_session()).collect::<Result<_, _>>()?;
                drop(sessions);
            }
            let after = settled_mb()?;
            (
                after,
                format!(" ({:+.1} % from one session)", (after / one - 1.0) * 100.0),
            )
        }
        _ => return Err(format!("no phase `{name}`")),
    };
    println!("{value:.4}{detail}");
    Ok(())
}

fn memory_check(file: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))?;
    let baseline = memory::parse(&text).map_err(|error| format!("{file}: {error}"))?;
    let failures = memory::check(&memory_phases()?, &baseline);
    if failures.is_empty() {
        println!("within {:.0} % of {file}", memory::TOLERANCE * 100.0);
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

fn latency() -> Result<(), String> {
    let shared = Arc::new(Mutex::new((Terminal::new(ROWS, COLS), Processor::new())));
    let (sender, receiver) = mpsc::channel();
    let reader = Arc::clone(&shared);
    let options = cat_options(ROWS, COLS);
    let pty = Pty::spawn(
        &options,
        move |bytes| {
            let mut guard = reader.lock().unwrap_or_else(PoisonError::into_inner);
            let (terminal, processor) = &mut *guard;
            processor.advance(terminal, bytes);
            let _ = sender.send(());
        },
        |_| {},
    )
    .map_err(|error| format!("cannot start cat: {error}"))?;
    let mut grid = OffscreenGrid::new(ROWS, COLS);
    if grid.is_none() {
        eprintln!("no GPU: the frame is not drawn, only the echo is measured");
    }

    let mut echo = Vec::with_capacity(SAMPLES);
    let mut total = Vec::with_capacity(SAMPLES);
    let mut typed = 0;
    for sample in 0..WARMUP + SAMPLES {
        if typed == LINE {
            // `cat` gets the line and writes it back; that output is not measured.
            pty.write_all(b"\n").map_err(|error| error.to_string())?;
            std::thread::sleep(Duration::from_millis(20));
            while receiver.try_recv().is_ok() {}
            typed = 0;
        }
        let before = cursor(&shared);
        let start = Instant::now();
        pty.write_all(b"x").map_err(|error| error.to_string())?;
        // Waits until the echo moved the cursor: it is parsed.
        loop {
            receiver
                .recv_timeout(TIMEOUT)
                .map_err(|_| "no echo from the terminal".to_string())?;
            if cursor(&shared) != before {
                break;
            }
        }
        let echoed = start.elapsed();
        if let Some(grid) = grid.as_mut() {
            let mut guard = shared.lock().unwrap_or_else(PoisonError::into_inner);
            grid.frame(&mut guard.0);
        }
        let done = start.elapsed();
        typed += 1;
        if sample >= WARMUP {
            echo.push(echoed);
            total.push(done);
        }
    }
    println!("samples: {SAMPLES} ({ROWS}x{COLS}, cat in a terminal)");
    println!("echo (pty + parse):        {}", summary(&mut echo));
    println!("total (echo + frame, GPU): {}", summary(&mut total));
    Ok(())
}

fn cursor(shared: &Mutex<(Terminal, Processor)>) -> (usize, usize) {
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .0
        .cursor()
}
