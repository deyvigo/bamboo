//! `bamboo-bench memory` (H12.2): the memory of the process in phases, and the baseline
//! a run is checked against.

/// The phases measured, in the order they run, with what each one is.
pub const PHASES: [(&str, &str); 7] = [
    ("base", "the process without sessions"),
    ("one-session", "one session, empty history"),
    ("per-session", "each of 50 more idle sessions"),
    ("history", "10 000 lines x 200 columns of history"),
    (
        "open-close",
        "after opening and closing 100 sessions 3 times",
    ),
    ("per-pane", "each of 7 more panes drawn, 25 x 50 (GPU)"),
    (
        "pane-open-close",
        "after 3 rounds of opening and closing 7 panes 30 times (GPU)",
    ),
];

/// The phases that check a limit of their own instead of the baseline, and need a GPU
/// (H13.3): their values are too small, or hold the memory of the GPU device, which is
/// another on the CI.
pub const OWN_LIMIT_PHASES: [&str; 2] = ["per-pane", "pane-open-close"];

/// The most a pane may add, in MB (H13.3).
pub const PANE_BUDGET_MB: f64 = 2.0;

/// How much the last round of `pane-open-close` may exceed the first (H13.3).
pub const ROUND_GROWTH: f64 = 0.10;

/// How much a phase may exceed its baseline.
pub const TOLERANCE: f64 = 0.10;

/// The `phys_footprint` of this process in bytes, the number `footprint` gives; `None` if
/// the system does not tell.
pub fn footprint() -> Option<u64> {
    unsafe extern "C" {
        fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut u64) -> i32;
    }
    const RUSAGE_INFO_V4: i32 = 4;
    // `rusage_info_v4` is 16 bytes of uuid followed by 64-bit fields; `ri_phys_footprint`
    // is the eighth of them. The buffer is larger than the structure.
    const PHYS_FOOTPRINT: usize = 2 + 7;
    let mut buffer = [0u64; 64];
    // SAFETY: the buffer is larger than `rusage_info_v4`, which the call fills.
    let result = unsafe {
        proc_pid_rusage(
            std::process::id() as i32,
            RUSAGE_INFO_V4,
            buffer.as_mut_ptr(),
        )
    };
    (result == 0).then_some(buffer[PHYS_FOOTPRINT])
}

/// Megabytes of `bytes`.
pub fn mb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

/// The phases and their values in MB, in the format of the baseline.
pub fn format(values: &[(&str, f64)]) -> String {
    let mut text =
        String::from("# bamboo-bench memory: phys_footprint in MB, taken on the CI (H12.2).\n");
    for (name, value) in values {
        text.push_str(&format!("{name} = {value:.2}\n"));
    }
    text
}

/// The values of a baseline; an error names the line it does not understand.
pub fn parse(text: &str) -> Result<Vec<(String, f64)>, String> {
    let mut values = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parsed = line.split_once('=').and_then(|(name, value)| {
            let value: f64 = value.trim().parse().ok()?;
            (value.is_finite() && value >= 0.0).then(|| (name.trim().to_owned(), value))
        });
        match parsed {
            Some(entry) => values.push(entry),
            None => return Err(format!("line {}: `{line}`", number + 1)),
        }
    }
    Ok(values)
}

/// The phases of `measured` above their baseline by more than [`TOLERANCE`], and the
/// phases the baseline lacks, as messages; empty when the run passes.
pub fn check(measured: &[(&str, f64)], baseline: &[(String, f64)]) -> Vec<String> {
    measured
        .iter()
        .filter_map(|(name, value)| {
            let Some((_, base)) = baseline.iter().find(|(phase, _)| phase == name) else {
                return Some(format!("{name}: not in the baseline"));
            };
            let limit = base * (1.0 + TOLERANCE);
            (*value > limit).then(|| {
                format!(
                    "{name}: {value:.2} MB is {:+.1} % over the baseline of {base:.2} MB",
                    (value / base - 1.0) * 100.0
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_footprint_of_the_process_is_read() {
        let bytes = footprint().expect("proc_pid_rusage");
        assert!(bytes > 100 * 1024, "{bytes}");
    }

    #[test]
    fn a_baseline_reads_back_as_it_was_written() {
        let values = [("base", 4.1), ("per-session", 0.3)];
        let parsed = parse(&format(&values)).unwrap();
        assert_eq!(
            parsed,
            [("base".to_owned(), 4.1), ("per-session".to_owned(), 0.3)]
        );
        assert_eq!(parse("base = 4\nwrong\n"), Err("line 2: `wrong`".into()));
        assert_eq!(parse("base = -1\n"), Err("line 1: `base = -1`".into()));
    }

    #[test]
    fn a_phase_fails_when_it_is_more_than_ten_percent_over() {
        let baseline = parse("base = 10\nhistory = 5\n").unwrap();
        assert!(check(&[("base", 11.0), ("history", 4.0)], &baseline).is_empty());
        let failures = check(&[("base", 11.2), ("history", 5.0)], &baseline);
        assert_eq!(
            failures,
            ["base: 11.20 MB is +12.0 % over the baseline of 10.00 MB"]
        );
        assert_eq!(
            check(&[("open-close", 1.0)], &baseline),
            ["open-close: not in the baseline"]
        );
    }
}
