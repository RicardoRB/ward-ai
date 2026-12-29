//! The stderr log of 0.12.x: `[LEVEL] target: message`, warnings and above on a normal run, and the
//! stage lines (debug, 0.12.x FINE) too with `--verbose`; per-file lines stay at trace (FINER).

use std::io::Write;
use std::time::{Duration, Instant};

/// Writes each enabled record to stderr, never to stdout, so `--format json` stays pure JSON.
struct StderrLog {
    /// When the log was installed, at the start of the run.
    started: Instant,
}

impl log::Log for StderrLog {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        shown(metadata.level(), metadata.target())
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            // The log cannot report its own failure; a closed stderr has no reader.
            let message = timed(record.level(), record.args().to_string(), self.started.elapsed());
            std::io::stderr().write_all(line(record.level(), record.target(), &message).as_bytes()).unwrap_or_default();
        }
    }

    fn flush(&self) {
        std::io::stderr().flush().unwrap_or_default();
    }
}

/// Installs the log at the level of a normal run; `set_verbose` raises it once the options are read.
pub fn install() {
    let log = Box::new(StderrLog { started: Instant::now() });
    if log::set_logger(Box::leak(log)).is_ok() {
        set_verbose(false);
    }
}

/// Debug and above with `--verbose`, else warnings and above.
pub fn set_verbose(verbose: bool) {
    log::set_max_level(if verbose { log::LevelFilter::Debug } else { log::LevelFilter::Warn });
}

/// Debug and trace lines only from Ward's own crates: the analysis crates under Ward (ra_ap and its solver) log
/// hundreds of thousands of debug lines per run, which would bury Ward's own events (#1248).
fn shown(level: log::Level, target: &str) -> bool {
    level <= log::max_level() && (level <= log::Level::Info || target.starts_with("ward"))
}

/// An event line that only `--verbose` shows ends with the milliseconds since the run started, so
/// that it says when each thing happened; a warning reads as in every run.
fn timed(level: log::Level, message: String, since_start: Duration) -> String {
    if level == log::Level::Debug && message.starts_with("event=") { format!("{message} at_ms={}", since_start.as_millis()) } else { message }
}

/// One record as 0.12.x writes it, with the JUL level names and control characters escaped.
fn line(level: log::Level, target: &str, message: &str) -> String {
    let name = match level {
        log::Level::Error => "SEVERE",
        log::Level::Warn => "WARNING",
        log::Level::Info => "INFO",
        log::Level::Debug => "FINE",
        log::Level::Trace => "FINER",
    };
    format!("[{name}] {}: {}\n", escape(target), escape(message))
}

fn escape(value: &str) -> String {
    value.chars().map(|c| match c {
        '\\' => "\\\\".to_owned(),
        '\n' => "\\n".to_owned(),
        '\r' => "\\r".to_owned(),
        '\t' => "\\t".to_owned(),
        c if c.is_control() => format!("\\u{:04x}", u32::from(c)),
        c => c.to_string(),
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_lines_come_only_from_ward_while_warnings_come_from_every_crate() {
        set_verbose(true);
        assert!(shown(log::Level::Debug, "ward_lang_rust::infrastructure::facts"));
        assert!(!shown(log::Level::Debug, "ena::unify"));
        assert!(shown(log::Level::Warn, "ena::unify"));
        set_verbose(false);
        assert!(!shown(log::Level::Debug, "ward_cli::x"));
        assert!(shown(log::Level::Warn, "ward_cli::x"));
    }

    #[test]
    fn a_debug_event_line_says_when_it_happened_and_other_lines_stay_as_they_are() {
        let later = Duration::from_millis(1250);
        assert_eq!(timed(log::Level::Debug, "event=run units=2".to_owned(), later), "event=run units=2 at_ms=1250");
        assert_eq!(timed(log::Level::Debug, "2 files".to_owned(), later), "2 files");
        assert_eq!(timed(log::Level::Warn, "event=process-failure".to_owned(), later), "event=process-failure");
    }

    #[test]
    fn records_read_as_0_12_x_writes_them() {
        assert_eq!(line(log::Level::Debug, "ward_cli::x", "event=run units=2"), "[FINE] ward_cli::x: event=run units=2\n");
        assert_eq!(line(log::Level::Warn, "t", "a\nb\t\\\u{7}"), "[WARNING] t: a\\nb\\t\\\\\\u0007\n");
    }
}
