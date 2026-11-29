//! How long a typed key takes to be seen (H12.1): from the key to the output of the
//! shell, and from that output to the frame handed to macOS. The samples go to fixed
//! histograms, written to the log with `BAMBOO_LOG=bamboo_app::latency=debug`.

use std::time::{Duration, Instant};

/// The width of a bucket of the histogram.
pub const BUCKET: Duration = Duration::from_micros(250);
/// Buckets up to 50 ms; longer samples go to one more.
const BUCKETS: usize = 200;
/// A key whose shell answers later than this had no echo (a password, a key a program
/// reads without showing it): it is not a sample.
pub const NO_ECHO: Duration = Duration::from_secs(1);
/// Where the measures are logged (`BAMBOO_LOG=bamboo_app::latency=debug`); the binary is
/// called `bamboo`, so it is written out.
const TARGET: &str = "bamboo_app::latency";
/// How many samples between two reports in the log.
const REPORT_EVERY: u32 = 200;

/// Counts of samples by bucket of [`BUCKET`], and the longest one.
#[derive(Clone, Debug)]
pub struct Histogram {
    counts: [u32; BUCKETS + 1],
    total: u32,
    max: Duration,
}

impl Default for Histogram {
    fn default() -> Self {
        Self {
            counts: [0; BUCKETS + 1],
            total: 0,
            max: Duration::ZERO,
        }
    }
}

impl Histogram {
    pub fn record(&mut self, sample: Duration) {
        let bucket = (sample.as_nanos() / BUCKET.as_nanos()).min(BUCKETS as u128) as usize;
        self.counts[bucket] = self.counts[bucket].saturating_add(1);
        self.total = self.total.saturating_add(1);
        self.max = self.max.max(sample);
    }

    pub fn count(&self) -> u32 {
        self.total
    }

    #[cfg(test)]
    pub fn max(&self) -> Duration {
        self.max
    }

    /// The sample under which `percent` of them are: the upper edge of its bucket, or
    /// the longest sample when it is in the last one or shorter than that edge. `None`
    /// with no samples.
    pub fn percentile(&self, percent: f64) -> Option<Duration> {
        if self.total == 0 {
            return None;
        }
        let wanted = ((f64::from(self.total) * percent / 100.0).ceil() as u32).max(1);
        let mut seen = 0;
        for (bucket, &count) in self.counts.iter().enumerate() {
            seen += count;
            if seen >= wanted {
                if bucket == BUCKETS {
                    return Some(self.max);
                }
                return Some((BUCKET * (bucket as u32 + 1)).min(self.max));
            }
        }
        Some(self.max)
    }

    /// `p50 p95 p99 max` in milliseconds, for the log.
    pub fn summary(&self) -> String {
        let ms = |duration: Option<Duration>| {
            duration.map_or("-".to_string(), |d| {
                format!("{:.2}", d.as_secs_f64() * 1000.0)
            })
        };
        format!(
            "p50={} p95={} p99={} max={} ms",
            ms(self.percentile(50.0)),
            ms(self.percentile(95.0)),
            ms(self.percentile(99.0)),
            ms(Some(self.max)).trim_end_matches(" ms"),
        )
    }
}

/// A frame slower than this, from the output to `present`, is logged in detail.
pub const SLOW: Duration = Duration::from_millis(5);

/// Logs where the time of a slow frame went: waiting for the redraw, building the frame,
/// waiting for a drawable of the window, and the rest of `present`.
pub fn slow_frame(
    previous: Option<Duration>,
    key_showed_cursor: bool,
    to_redraw: Duration,
    build: Duration,
    acquire: Duration,
    rest: Duration,
) {
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    tracing::debug!(
        target: TARGET,
        previous_frame_before_output_ms = previous.map(|d| format!("{:.2}", ms(d))),
        key_showed_cursor,
        "slow frame: to redraw {:.2} ms, build {:.2} ms, drawable {:.2} ms, present {:.2} ms",
        ms(to_redraw),
        ms(build),
        ms(acquire),
        ms(rest.saturating_sub(acquire)),
    );
}

/// The key waiting to be seen, and the histograms of the samples taken.
#[derive(Debug, Default)]
pub struct Probe {
    key: Option<Instant>,
    output: Option<Instant>,
    /// From the key to the output of the shell.
    pub shell: Histogram,
    /// From the output to the frame handed to macOS.
    pub bamboo: Histogram,
    /// Both.
    pub total: Histogram,
}

impl Probe {
    /// A key was written to the shell of the tab shown. The first one without an answer
    /// counts: the keys typed while it waits are seen with it.
    pub fn key_sent(&mut self, now: Instant) {
        if self.key.is_none() {
            self.key = Some(now);
        }
    }

    /// The tab shown wrote output. Without a key waiting, it is not an answer.
    pub fn output_arrived(&mut self, now: Instant) {
        let Some(key) = self.key else {
            return;
        };
        if now.saturating_duration_since(key) >= NO_ECHO {
            // The key had no echo: this output is something else.
            self.discard();
        } else if self.output.is_none() {
            self.output = Some(now);
        }
    }

    /// A frame was handed to macOS. Takes the sample if the output of a key is in it, and
    /// gives whether it did.
    pub fn presented(&mut self, now: Instant) -> bool {
        let (Some(key), Some(output)) = (self.key, self.output) else {
            return false;
        };
        let shell = output.saturating_duration_since(key);
        let bamboo = now.saturating_duration_since(output);
        self.shell.record(shell);
        self.bamboo.record(bamboo);
        self.total.record(shell + bamboo);
        self.discard();
        true
    }

    /// When the output of the key waiting arrived, if it did.
    pub fn output(&self) -> Option<Instant> {
        self.output
    }

    /// Forgets the key waiting: another tab is shown.
    pub fn discard(&mut self) {
        self.key = None;
        self.output = None;
    }

    /// Whether a report is due after the sample just taken.
    pub fn report_due(&self) -> bool {
        self.total.count().is_multiple_of(REPORT_EVERY)
    }

    /// Writes the three measures to the log, if anything was measured.
    pub fn report(&self) {
        if self.total.count() == 0 {
            return;
        }
        tracing::debug!(
            target: TARGET,
            samples = self.total.count(),
            "typing latency: shell {}; bamboo {}; total {}",
            self.shell.summary(),
            self.bamboo.summary(),
            self.total.summary()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(value: f64) -> Duration {
        Duration::from_secs_f64(value / 1000.0)
    }

    #[test]
    fn percentiles_are_the_upper_edge_of_their_bucket() {
        let mut histogram = Histogram::default();
        assert_eq!(histogram.percentile(50.0), None);
        for _ in 0..90 {
            histogram.record(ms(1.1));
        }
        for _ in 0..10 {
            histogram.record(ms(4.0));
        }
        assert_eq!(histogram.count(), 100);
        assert_eq!(histogram.percentile(50.0), Some(ms(1.25)));
        assert_eq!(histogram.percentile(90.0), Some(ms(1.25)));
        assert_eq!(histogram.percentile(95.0), Some(ms(4.0)));
        assert_eq!(histogram.max(), ms(4.0));
    }

    #[test]
    fn long_samples_go_to_the_last_bucket_and_give_the_longest() {
        let mut histogram = Histogram::default();
        histogram.record(ms(0.1));
        histogram.record(ms(80.0));
        histogram.record(ms(120.0));
        assert_eq!(histogram.percentile(99.0), Some(ms(120.0)));
        assert_eq!(histogram.percentile(10.0), Some(ms(0.25)));
        assert!(
            histogram.summary().starts_with("p50=120.00"),
            "{}",
            histogram.summary()
        );
    }

    #[test]
    fn a_sample_goes_from_the_first_key_to_the_frame_with_its_output() {
        let start = Instant::now();
        let mut probe = Probe::default();
        probe.key_sent(start);
        probe.key_sent(start + ms(1.0));
        assert!(!probe.presented(start + ms(1.5)), "no output yet");
        probe.output_arrived(start + ms(2.0));
        probe.output_arrived(start + ms(3.0));
        assert!(probe.presented(start + ms(5.0)));
        assert_eq!(probe.shell.max(), ms(2.0));
        assert_eq!(probe.bamboo.max(), ms(3.0));
        assert_eq!(probe.total.max(), ms(5.0));
        assert!(!probe.presented(start + ms(6.0)), "the sample was taken");
    }

    #[test]
    fn output_without_a_key_or_long_after_it_is_not_a_sample() {
        let start = Instant::now();
        let mut probe = Probe::default();
        probe.output_arrived(start);
        assert!(!probe.presented(start + ms(1.0)));
        probe.key_sent(start);
        probe.output_arrived(start + NO_ECHO);
        assert!(!probe.presented(start + NO_ECHO + ms(1.0)));
        probe.key_sent(start);
        probe.discard();
        probe.output_arrived(start + ms(1.0));
        assert!(!probe.presented(start + ms(2.0)));
        assert_eq!(probe.total.count(), 0);
    }
}
