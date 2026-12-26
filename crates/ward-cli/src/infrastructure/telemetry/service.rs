//! The transport of the events: one HTTPS `POST` of the event's own JSON to the address the build
//! was given. Another transport means another file like this one and its line in `bootstrap.rs`.

use crate::domain::telemetry::{Event, EventSink};
use std::time::Duration;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const TIMEOUT: Duration = Duration::from_secs(5);
const SECURE: &str = "https://";

pub struct ServiceEventSink {
    url: String,
}

impl ServiceEventSink {
    /// The sender of a build that was given an address; none without one that is HTTPS.
    pub fn new(url: Option<&str>) -> Option<ServiceEventSink> {
        url.filter(|url| url.starts_with(SECURE)).map(ServiceEventSink::unchecked)
    }

    fn unchecked(url: &str) -> ServiceEventSink {
        ServiceEventSink { url: url.to_owned() }
    }
}

impl EventSink for ServiceEventSink {
    /// Any 2xx status is success; the body of the answer is never read.
    fn send(&self, event: &Event) {
        let agent: ureq::Agent = ureq::Agent::config_builder().max_redirects(0).http_status_as_error(false).timeout_connect(Some(CONNECT_TIMEOUT)).timeout_global(Some(TIMEOUT)).build().into();
        match agent.post(&self.url).header("Content-Type", "application/json").send(event.encode()) {
            Ok(response) => log::debug!("event=telemetry-request accepted={}", response.status().is_success()),
            Err(_) => log::debug!("event=telemetry-request accepted=false reason=io-failure"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::telemetry::{ErrorKind, InternalError, Origin, Payload};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;

    fn event() -> Event {
        let origin = Origin { version: "1.2.3".to_owned(), os: "linux", arch: "x86_64", installation_id: "an-id".to_owned() };
        Event::new(origin, &Payload::Error(InternalError { kind: ErrorKind::Panic, command: "check" }))
    }

    #[test]
    fn a_build_needs_a_secure_address() {
        assert!(ServiceEventSink::new(Some("https://127.0.0.1:9")).is_some());
        // A CI secret that is not set arrives as an empty string.
        for url in [None, Some(""), Some("http://a"), Some("a")] {
            assert!(ServiceEventSink::new(url).is_none(), "{url:?}");
        }
    }

    #[test]
    fn an_event_is_posted_as_it_is() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/events", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let mut reader = BufReader::new(listener.accept().unwrap().0);
            let mut head = Vec::new();
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap() > 2 {
                head.push(line.trim().to_lowercase());
                line.clear();
            }
            let length = head.iter().find_map(|line| line.strip_prefix("content-length:")).unwrap().trim().parse().unwrap();
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            reader.get_mut().write_all(b"HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            (head, String::from_utf8(body).unwrap())
        });
        ServiceEventSink::unchecked(&url).send(&event());
        let (head, body) = server.join().unwrap();
        assert_eq!(head[0], "post /events http/1.1");
        assert!(head.contains(&"content-type: application/json".to_owned()), "{head:?}");
        assert_eq!(body, event().encode());
    }

    #[test]
    fn a_service_that_cannot_be_reached_is_ignored() {
        ServiceEventSink::unchecked("http://127.0.0.1:9").send(&event());
    }

    #[test]
    fn every_bundled_rule_that_may_be_sent_matches_the_contract() {
        let schema: serde_json::Value = serde_json::from_str(include_str!("../../../../../testdata/telemetry/event.schema.json")).unwrap();
        let names = &schema["$defs"]["rule_counts"]["propertyNames"];
        let pattern = regex::Regex::new(names["pattern"].as_str().unwrap()).unwrap();
        let longest = names["maxLength"].as_u64().unwrap();
        let (rules, _) = crate::infrastructure::analysis::bundled_catalog();
        for id in rules.iter().map(|rule| rule.id()).filter(|id| !id.starts_with("ward:secrets/")) {
            assert!(pattern.is_match(id) && id.len() as u64 <= longest, "{id}");
        }
    }
}
