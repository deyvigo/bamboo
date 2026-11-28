//! `bamboo-bench latency`: the trip Bamboo makes for each typed key, without a window
//! (H12.1). A character goes to a terminal running `cat`; its echo is read, parsed into a
//! `Terminal`, and the grid is built and drawn into a texture, waiting for the GPU.

use std::process::ExitCode;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use bamboo_bench::summary;
use bamboo_pty::{Pty, Size, SpawnOptions};
use bamboo_render::OffscreenGrid;
use bamboo_term::{Processor, Terminal};

const ROWS: usize = 24;
const COLS: usize = 80;
const WARMUP: usize = 50;
const SAMPLES: usize = 1000;
/// Characters typed on a line before it is sent, well within a line of the terminal.
const LINE: usize = 60;
const TIMEOUT: Duration = Duration::from_secs(2);

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some("latency") => match latency() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("bamboo-bench: {error}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("usage: bamboo-bench latency");
            ExitCode::from(2)
        }
    }
}

fn latency() -> Result<(), String> {
    let shared = Arc::new(Mutex::new((Terminal::new(ROWS, COLS), Processor::new())));
    let (sender, receiver) = mpsc::channel();
    let reader = Arc::clone(&shared);
    let options = SpawnOptions {
        program: "/bin/cat".into(),
        args: Vec::new(),
        env: Vec::new(),
        env_remove: Vec::new(),
        cwd: None,
        size: Size {
            rows: ROWS as u16,
            cols: COLS as u16,
        },
    };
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
