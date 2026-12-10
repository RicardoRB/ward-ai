//! The stderr log of 0.12.x: `[LEVEL] target: message`, warnings and above on a normal run, and the
//! stage lines (debug, 0.12.x FINE) too with `--verbose`; per-file lines stay at trace (FINER).

use std::io::Write;

/// Writes each enabled record to stderr, never to stdout, so `--format json` stays pure JSON.
struct StderrLog;

static LOG: StderrLog = StderrLog;

impl log::Log for StderrLog {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            let _ = std::io::stderr().write_all(line(record.level(), record.target(), &record.args().to_string()).as_bytes());
        }
    }

    fn flush(&self) {
        let _ = std::io::stderr().flush();
    }
}

/// Installs the log at the level of a normal run; `set_verbose` raises it once the options are read.
pub fn install() {
    if log::set_logger(&LOG).is_ok() {
        set_verbose(false);
    }
}

/// Debug and above with `--verbose`, else warnings and above.
pub fn set_verbose(verbose: bool) {
    log::set_max_level(if verbose { log::LevelFilter::Debug } else { log::LevelFilter::Warn });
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
    fn records_read_as_0_12_x_writes_them() {
        assert_eq!(line(log::Level::Debug, "ward_cli::x", "event=run units=2"), "[FINE] ward_cli::x: event=run units=2\n");
        assert_eq!(line(log::Level::Warn, "t", "a\nb\t\\\u{7}"), "[WARNING] t: a\\nb\\t\\\\\\u0007\n");
    }
}
