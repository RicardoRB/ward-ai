//! Hands an event to a new `ward` process and does not wait for it, so that no command and no Git
//! hook waits for the network. The process gets no stream of this one but the event on its input.

use crate::domain::telemetry::{Event, EventSink};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub struct DetachedEventSink {
    program: Option<PathBuf>,
    arguments: &'static [&'static str],
}

impl DetachedEventSink {
    pub fn new(program: Option<PathBuf>, arguments: &'static [&'static str]) -> DetachedEventSink {
        DetachedEventSink { program, arguments }
    }
}

impl EventSink for DetachedEventSink {
    fn send(&self, event: &Event) {
        let Some(program) = &self.program else { return };
        let spawned = Command::new(program).args(self.arguments).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        let written = spawned.and_then(|mut child| child.stdin.take().map_or(Ok(()), |mut input| writeln!(input, "{}", event.encode())));
        if written.is_err() {
            log::debug!("event=telemetry-hand-over status=failed");
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::domain::telemetry::Origin;
    use std::time::{Duration, Instant};

    /// The most a command may lose to telemetry, whatever the network does.
    const LIMIT: Duration = Duration::from_millis(500);

    fn event() -> Event {
        Event { name: "check_finished", origin: Origin { version: String::new(), os: "linux", arch: "x86_64", installation_id: "id".to_owned() }, properties: serde_json::Map::new() }
    }

    #[test]
    fn sending_does_not_wait_for_a_slow_receiver() {
        let started = Instant::now();
        DetachedEventSink::new(Some(PathBuf::from("/bin/sleep")), &["5"]).send(&event());
        assert!(started.elapsed() < LIMIT, "{:?}", started.elapsed());
    }

    #[test]
    fn a_receiver_that_cannot_start_is_ignored() {
        DetachedEventSink::new(Some(PathBuf::from("/nonexistent/ward")), &[]).send(&event());
        DetachedEventSink::new(None, &[]).send(&event());
    }
}
