//! Reads one registry document. A request carries the package name in its path and the client
//! name; diagnostics name the host and the status, never the path or the body.

use crate::domain::trust::RegistryUnavailable;
use crate::domain::vulnerability::instant::Instant;
use serde_json::Value;
use std::time::Duration;
use ureq::config::RedirectAuthHeaders;
use ureq::http::Response;
use ureq::typestate::WithoutBody;
use ureq::{Agent, Body, RequestBuilder};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
const OK: u16 = 200;
const NOT_FOUND: u16 = 404;
// shortcut: a document is held in memory as a whole (npm sends every version of a package, some tens
// of MB for the largest), read only its dates when that matters.
const MAX_DOCUMENT: u64 = 256 * 1024 * 1024;

pub struct RegistryHttp {
    agent: Agent,
}

impl RegistryHttp {
    /// `https_only` also refuses a redirect to plain HTTP; only the tests turn it off.
    pub fn new(ward_version: &str, https_only: bool) -> RegistryHttp {
        let agent = Agent::config_builder()
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_global(Some(REQUEST_TIMEOUT))
            .http_status_as_error(false)
            .https_only(https_only)
            .user_agent(format!("ward/{ward_version}"))
            .accept("application/json")
            .redirect_auth_headers(RedirectAuthHeaders::SameHost)
            .build()
            .into();
        RegistryHttp { agent }
    }

    /// The JSON document at `url`, or `None` when the registry answers 404.
    pub fn json(&self, url: &str, token: Option<&str>) -> Result<Option<Value>, RegistryUnavailable> {
        let mut request = self.agent.get(url);
        if let Some(token) = token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        let Some(mut response) = self.send(request, url)? else { return Ok(None) };
        let body = response.body_mut().with_config().limit(MAX_DOCUMENT).read_to_vec().map_err(|_| unreachable(url))?;
        serde_json::from_slice(&body).map(Some).map_err(|_| RegistryUnavailable(format!("{} answered with a document that is not understood", host(url))))
    }

    pub fn exists(&self, url: &str) -> Result<bool, RegistryUnavailable> {
        Ok(self.send(self.agent.head(url), url)?.is_some())
    }

    /// When the file at `url` was uploaded, or `None` when there is none or its date is not given.
    pub fn last_modified(&self, url: &str) -> Result<Option<Instant>, RegistryUnavailable> {
        let response = self.send(self.agent.head(url), url)?;
        Ok(response.and_then(|response| http_date(response.headers().get("Last-Modified")?.to_str().ok()?)))
    }

    fn send(&self, request: RequestBuilder<WithoutBody>, url: &str) -> Result<Option<Response<Body>>, RegistryUnavailable> {
        let response = request.call().map_err(|_| unreachable(url))?;
        let status = response.status().as_u16();
        log::debug!("event=registry-request host={} status={status}", host(url));
        match status {
            OK => Ok(Some(response)),
            NOT_FOUND => Ok(None),
            other => Err(RegistryUnavailable(format!("{} answered status {other}", host(url)))),
        }
    }
}

fn unreachable(url: &str) -> RegistryUnavailable {
    RegistryUnavailable(format!("{} cannot be reached", host(url)))
}

/// The host of an `https://host/path` address.
fn host(url: &str) -> &str {
    url.split('/').nth(2).unwrap_or_default()
}

/// `Sat, 13 Feb 2021 16:31:54 GMT`, the date format of HTTP headers.
fn http_date(text: &str) -> Option<Instant> {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let fields: Vec<&str> = text.split(' ').collect();
    let [_, day, month, year, time, "GMT"] = fields[..] else { return None };
    let month = MONTHS.iter().position(|name| *name == month)? + 1;
    Instant::parse(&format!("{year}-{month:02}-{day}T{time}Z"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_http_date_is_read_and_other_text_is_not() {
        assert_eq!(http_date("Sat, 13 Feb 2021 16:31:54 GMT"), Instant::parse("2021-02-13T16:31:54Z"));
        for text in ["", "2021-02-13T16:31:54Z", "Sat, 13 Fev 2021 16:31:54 GMT", "Sat, 13 Feb 2021 16:31:54 CET"] {
            assert_eq!(http_date(text), None, "{text}");
        }
    }
}
