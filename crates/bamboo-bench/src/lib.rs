//! Latency, throughput and RSS measurements.

use std::time::Duration;

pub mod memory;

/// The sample under which `percent` of `sorted` are (nearest rank); `None` if empty.
pub fn percentile(sorted: &[Duration], percent: f64) -> Option<Duration> {
    let rank = (sorted.len() as f64 * percent / 100.0).ceil() as usize;
    sorted.get(rank.clamp(1, sorted.len().max(1)) - 1).copied()
}

/// `p50 p95 p99 max` of `samples` in milliseconds.
pub fn summary(samples: &mut [Duration]) -> String {
    samples.sort_unstable();
    let ms = |value: Option<Duration>| {
        value.map_or("-".to_string(), |d| {
            format!("{:.3}", d.as_secs_f64() * 1000.0)
        })
    };
    format!(
        "p50={} p95={} p99={} max={} ms",
        ms(percentile(samples, 50.0)),
        ms(percentile(samples, 95.0)),
        ms(percentile(samples, 99.0)),
        ms(samples.last().copied()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_take_the_nearest_rank() {
        let mut samples: Vec<Duration> = (1..=100).rev().map(Duration::from_millis).collect();
        assert_eq!(
            summary(&mut samples),
            "p50=50.000 p95=95.000 p99=99.000 max=100.000 ms"
        );
        assert_eq!(percentile(&samples, 0.0), Some(Duration::from_millis(1)));
        assert_eq!(percentile(&[], 50.0), None);
        assert_eq!(summary(&mut []), "p50=- p95=- p99=- max=- ms");
    }
}
