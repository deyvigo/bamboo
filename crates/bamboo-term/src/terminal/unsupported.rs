//! A record of the sequences the terminal ignores because it does not support them.
//!
//! Each one is logged with `tracing` at the `debug` level, with the target
//! `bamboo_term::unsupported`, so `BAMBOO_LOG=bamboo_term::unsupported=debug` lists what a
//! program asked for and did not get. The sequence is only formatted when that level is
//! enabled. The text of an `OSC` is never logged, only its number: titles and the like
//! may carry the user's data.

use std::fmt;

use vte::Params;

/// The target of the records.
pub(super) const TARGET: &str = "bamboo_term::unsupported";

/// An ignored sequence, formatted the way it is written: `CSI ? 2027 h`, `OSC 4 ?`.
pub(super) enum Seq<'a> {
    Csi {
        params: &'a Params,
        intermediates: &'a [u8],
        action: char,
    },
    /// A mode of `CSI h` or `CSI l`, which are dispatched one mode at a time.
    Mode {
        private: bool,
        mode: u16,
        enable: bool,
    },
    Osc {
        params: &'a [&'a [u8]],
    },
    Esc {
        intermediates: &'a [u8],
        byte: u8,
    },
    Dcs {
        params: &'a Params,
        intermediates: &'a [u8],
        action: char,
    },
}

/// Logs `seq` as unsupported.
pub(super) fn log(seq: &Seq<'_>) {
    tracing::debug!(target: TARGET, seq = %seq, "unsupported sequence");
}

/// The bytes that precede the parameters in a sequence; the others come after them.
fn is_marker(byte: u8) -> bool {
    matches!(byte, b'?' | b'<' | b'=' | b'>')
}

fn write_controls(
    f: &mut fmt::Formatter<'_>,
    intro: &str,
    params: &Params,
    intermediates: &[u8],
    action: char,
) -> fmt::Result {
    f.write_str(intro)?;
    for &byte in intermediates.iter().filter(|&&byte| is_marker(byte)) {
        write!(f, " {}", char::from(byte))?;
    }
    // The parameters of a DCS are not shown: they come before data that is never logged.
    if !params.is_empty() && intro != "DCS" {
        f.write_str(" ")?;
        for (index, values) in params.iter().enumerate() {
            if index > 0 {
                f.write_str(";")?;
            }
            for (sub, value) in values.iter().enumerate() {
                if sub > 0 {
                    f.write_str(":")?;
                }
                write!(f, "{value}")?;
            }
        }
    }
    for &byte in intermediates.iter().filter(|&&byte| !is_marker(byte)) {
        write_byte(f, byte)?;
    }
    write!(f, " {}", action.escape_default())
}

/// An intermediate byte, with the space written `SP` so it can be seen.
fn write_byte(f: &mut fmt::Formatter<'_>, byte: u8) -> fmt::Result {
    match byte {
        b' ' => f.write_str(" SP"),
        _ => write!(f, " {}", char::from(byte).escape_default()),
    }
}

impl fmt::Display for Seq<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        #[cfg(test)]
        tests::count_format();
        match *self {
            Self::Csi {
                params,
                intermediates,
                action,
            } => write_controls(f, "CSI", params, intermediates, action),
            Self::Dcs {
                params,
                intermediates,
                action,
            } => write_controls(f, "DCS", params, intermediates, action),
            Self::Mode {
                private,
                mode,
                enable,
            } => {
                let marker = if private { "? " } else { "" };
                let action = if enable { 'h' } else { 'l' };
                write!(f, "CSI {marker}{mode} {action}")
            }
            Self::Osc { params } => {
                f.write_str("OSC")?;
                match params.first() {
                    Some(kind) if !kind.is_empty() && kind.iter().all(u8::is_ascii_digit) => {
                        write!(f, " {}", String::from_utf8_lossy(kind))?;
                    }
                    Some(_) => f.write_str(" (not a number)")?,
                    None => {}
                }
                if params.iter().skip(1).any(|param| *param == b"?") {
                    f.write_str(" ?")?;
                }
                Ok(())
            }
            Self::Esc {
                intermediates,
                byte,
            } => {
                f.write_str("ESC")?;
                for &byte in intermediates {
                    write_byte(f, byte)?;
                }
                write!(f, " {}", char::from(byte).escape_default())
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::cell::Cell;
    use std::fmt::Write as _;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tracing::field::{Field, Visit};
    use tracing::span::{Attributes, Id, Record};
    use tracing::{Event, Metadata, Subscriber};

    thread_local! {
        static FORMATS: Cell<usize> = const { Cell::new(0) };
    }

    pub(in super::super) fn count_format() {
        FORMATS.with(|count| count.set(count.get() + 1));
    }

    /// How many times a [`super::Seq`] was formatted on this thread.
    pub(in super::super) fn formats() -> usize {
        FORMATS.with(Cell::get)
    }

    /// A subscriber that keeps the `seq` field of each unsupported record.
    #[derive(Default)]
    struct Recorder {
        seqs: Mutex<Vec<String>>,
        next_id: AtomicUsize,
    }

    struct SeqField<'a>(&'a mut Option<String>);

    impl Visit for SeqField<'_> {
        fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
            if field.name() == "seq" {
                let mut text = String::new();
                let _ = write!(text, "{value:?}");
                *self.0 = Some(text);
            }
        }
    }

    impl Subscriber for Recorder {
        fn enabled(&self, metadata: &Metadata<'_>) -> bool {
            metadata.target() == super::TARGET
        }
        fn new_span(&self, _: &Attributes<'_>) -> Id {
            Id::from_u64(self.next_id.fetch_add(1, Ordering::Relaxed) as u64 + 1)
        }
        fn record(&self, _: &Id, _: &Record<'_>) {}
        fn record_follows_from(&self, _: &Id, _: &Id) {}
        fn event(&self, event: &Event<'_>) {
            let mut seq = None;
            event.record(&mut SeqField(&mut seq));
            if let Some(seq) = seq {
                self.seqs.lock().unwrap().push(seq);
            }
        }
        fn enter(&self, _: &Id) {}
        fn exit(&self, _: &Id) {}
    }

    /// Runs `f` with a subscriber that records the unsupported sequences, and returns them.
    pub(in super::super) fn recorded(f: impl FnOnce()) -> Vec<String> {
        let recorder = std::sync::Arc::new(Recorder::default());
        tracing::subscriber::with_default(recorder.clone(), f);
        std::mem::take(&mut *recorder.seqs.lock().unwrap())
    }
}
