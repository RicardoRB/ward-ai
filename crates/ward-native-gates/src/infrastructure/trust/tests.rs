//! The registry adapters against a local server that answers from a table of paths.

use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

/// Serves `routes` (`path`, `body`), with a fixed `Last-Modified`, and 404 for any other path.
struct Server {
    base: String,
    requests: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn start(routes: &[(&str, &str)]) -> Server {
        let Ok(listener) = TcpListener::bind("127.0.0.1:0") else { panic!("no port") };
        let port = listener.local_addr().map_or(0, |address| address.port());
        let routes: Vec<(String, String)> = routes.iter().map(|(path, body)| ((*path).to_owned(), (*body).to_owned())).collect();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                answer(stream, &routes, &seen);
            }
        });
        Server { base: format!("http://localhost:{port}"), requests }
    }

    fn registries(&self, github_token: Option<&str>) -> HttpPackageRegistries {
        let at = || self.base.clone();
        let addresses = Addresses { maven: at(), npm: at(), pypi: at(), github: at(), crates: at(), nuget: at() };
        HttpPackageRegistries { http: RegistryHttp::new("9.9.9", false), addresses, github_token: github_token.map(str::to_owned) }
    }

    fn releases(&self, ecosystem: Ecosystem, name: &str, versions: &[&str]) -> Option<Vec<String>> {
        let versions = versions.iter().map(|version| (*version).to_owned()).collect();
        let Ok(found) = self.registries(None).releases(ecosystem, name, &versions) else { panic!("the registry is unavailable") };
        found.map(|dates| dates.iter().map(|(version, date)| format!("{version} {date}")).collect())
    }

    fn requests(&self) -> Vec<String> {
        self.requests.lock().map(|requests| requests.clone()).unwrap_or_default()
    }
}

fn answer(mut stream: TcpStream, routes: &[(String, String)], seen: &Mutex<Vec<String>>) {
    let head: Vec<String> = BufReader::new(&stream).lines().map_while(Result::ok).take_while(|line| !line.is_empty()).collect();
    let request = head.first().cloned().unwrap_or_default();
    let (method, path) = request.trim_end_matches(" HTTP/1.1").split_once(' ').unwrap_or_default();
    let (status, body) = match routes.iter().find(|(route, _)| route == path) {
        Some((_, body)) if body == "busy" => ("503 Service Unavailable", ""),
        Some((_, body)) => ("200 OK", body.as_str()),
        None => ("404 Not Found", ""),
    };
    if let Ok(mut seen) = seen.lock() {
        seen.push(head.join("\n"));
    }
    let content = if method == "HEAD" { "" } else { body };
    let response = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nLast-Modified: Sat, 13 Feb 2021 16:31:54 GMT\r\nConnection: close\r\n\r\n{content}", body.len());
    let sent = stream.write_all(response.as_bytes());
    assert!(sent.is_ok(), "the client closed the connection");
}

fn found(dates: &[&str]) -> Option<Vec<String>> {
    Some(dates.iter().map(|date| (*date).to_owned()).collect())
}

#[test]
fn npm_dates_a_version_by_the_time_object_and_encodes_a_scope() {
    let server = Server::start(&[("/%40acme%2Fui", r#"{"time":{"created":"2020-01-01T00:00:00.000Z","1.0.0":"2020-01-02T00:00:00.000Z"}}"#)]);
    assert_eq!(server.releases(Ecosystem::Npm, "@acme/ui", &["1.0.0", "2.0.0"]), found(&["1.0.0 2020-01-02T00:00:00Z"]));
    assert_eq!(server.releases(Ecosystem::Npm, "ghost", &["1.0.0"]), None);
    let request = &server.requests()[0].to_lowercase();
    assert!(request.contains("user-agent: ward/9.9.9") && !request.contains("authorization"), "{request}");
}

#[test]
fn pypi_dates_a_version_by_its_first_file_however_the_pin_writes_it() {
    let body = r#"{"releases":{"1.0.0":[{"upload_time_iso_8601":"2020-01-02T00:00:00.000000Z"},{"upload_time_iso_8601":"2020-01-01T00:00:00.000000Z"}],"2.0":[]}}"#;
    let server = Server::start(&[("/pypi/requests/json", body)]);
    assert_eq!(server.releases(Ecosystem::PyPi, "requests", &["1.0", "1.0.0", "2.0", "3.0"]), found(&["1.0 2020-01-01T00:00:00Z", "1.0.0 2020-01-01T00:00:00Z"]));
    assert_eq!(server.releases(Ecosystem::PyPi, "ghost", &["1.0"]), None);
}

#[test]
fn crates_io_dates_a_version_by_created_at() {
    let server = Server::start(&[("/api/v1/crates/serde", r#"{"versions":[{"num":"1.0.1","created_at":"2020-02-01T00:00:00Z"},{"num":"1.0.0","created_at":"2020-01-01T00:00:00Z"}]}"#)]);
    assert_eq!(server.releases(Ecosystem::CratesIo, "serde", &["1.0.0", "9.0.0"]), found(&["1.0.0 2020-01-01T00:00:00Z"]));
    assert_eq!(server.releases(Ecosystem::CratesIo, "ghost", &["1.0.0"]), None);
}

#[test]
fn nuget_reads_lower_case_addresses_and_ignores_the_date_of_an_unlisted_version() {
    let leaf = "/v3/registration5-gz-semver2/newtonsoft.json";
    let server = Server::start(&[
        ("/v3-flatcontainer/newtonsoft.json/index.json", "{}"),
        (&format!("{leaf}/13.0.3-beta.json"), r#"{"published":"2023-03-08T07:42:54.647+00:00"}"#),
        (&format!("{leaf}/1.0.0.json"), r#"{"published":"1900-01-01T00:00:00+00:00"}"#),
    ]);
    assert_eq!(server.releases(Ecosystem::NuGet, "Newtonsoft.Json", &["13.0.3-Beta+build", "1.0.0", "2.0.0"]), found(&["13.0.3-Beta+build 2023-03-08T07:42:54.647Z"]));
    assert_eq!(server.releases(Ecosystem::NuGet, "Ghost", &["1.0.0"]), None);
}

#[test]
fn maven_central_dates_a_version_by_its_pom_and_knows_an_artifact_by_its_metadata() {
    let server = Server::start(&[("/org/acme/lib/1.0/lib-1.0.pom", "<project/>"), ("/org/acme/lib/maven-metadata.xml", "<metadata/>")]);
    assert_eq!(server.releases(Ecosystem::Maven, "org.acme:lib", &["1.0"]), found(&["1.0 2021-02-13T16:31:54Z"]));
    assert_eq!(server.requests().len(), 1);
    assert_eq!(server.releases(Ecosystem::Maven, "org.acme:lib", &["2.0"]), found(&[]));
    assert_eq!(server.releases(Ecosystem::Maven, "org.acme:lib", &[]), found(&[]));
    assert_eq!(server.releases(Ecosystem::Maven, "org.acme:ghost", &["1.0"]), None);
    assert!(server.registries(None).unsupported(Ecosystem::Maven, "lib").is_some());
}

#[test]
fn github_dates_an_annotated_tag_by_its_tagger_and_a_lightweight_one_by_its_commit() {
    let server = Server::start(&[
        ("/repos/apple/swift-log", "{}"),
        ("/repos/apple/swift-log/git/ref/tags/1.0.0", r#"{"object":{"type":"tag","sha":"aa"}}"#),
        ("/repos/apple/swift-log/git/tags/aa", r#"{"tagger":{"date":"2020-01-01T00:00:00Z"}}"#),
        ("/repos/apple/swift-log/git/ref/tags/v2.0.0", r#"{"object":{"type":"commit","sha":"bb"}}"#),
        ("/repos/apple/swift-log/git/commits/bb", r#"{"committer":{"date":"2021-01-01T00:00:00Z"}}"#),
    ]);
    let name = "github.com/apple/swift-log";
    assert_eq!(server.releases(Ecosystem::SwiftUrl, name, &["1.0.0", "2.0.0", "3.0.0"]), found(&["1.0.0 2020-01-01T00:00:00Z", "2.0.0 2021-01-01T00:00:00Z"]));
    assert_eq!(server.releases(Ecosystem::SwiftUrl, name, &["3.0.0"]), found(&[]));
    assert_eq!(server.releases(Ecosystem::SwiftUrl, "github.com/apple/ghost", &["1.0.0"]), None);
}

#[test]
fn the_github_token_goes_to_the_github_api_only() {
    let server = Server::start(&[]);
    let registries = server.registries(Some("test-value"));
    let versions = BTreeSet::new();
    for (ecosystem, name) in [(Ecosystem::Maven, "a:b"), (Ecosystem::Npm, "a"), (Ecosystem::PyPi, "a"), (Ecosystem::CratesIo, "a"), (Ecosystem::NuGet, "a"), (Ecosystem::SwiftUrl, "github.com/a/b")] {
        assert_eq!(registries.releases(ecosystem, name, &versions), Ok(None));
    }
    let with_token: Vec<String> = server.requests().into_iter().filter(|request| request.contains("test-value")).collect();
    assert!(with_token.len() == 1 && with_token[0].starts_with("GET /repos/a/b "), "{with_token:?}");
}

#[test]
fn only_a_repository_on_github_com_is_a_supported_swift_source() {
    let registries = Server::start(&[]).registries(None);
    let unsupported = |name: &str| registries.unsupported(Ecosystem::SwiftUrl, name).is_some();
    assert!(!unsupported("github.com/apple/swift-log"));
    assert!(unsupported("gitlab.com/acme/lib") && unsupported("github.com/apple") && unsupported("github.com/a/b/c"));
    assert_eq!(registries.unsupported(Ecosystem::Npm, "left-pad"), None);
}

#[test]
fn another_status_an_unreadable_document_and_a_refused_address_are_unavailable_and_name_no_package() {
    let server = Server::start(&[("/busy-package", "busy"), ("/broken-package", "<html>")]);
    let ask = |registries: &HttpPackageRegistries, name: &str| registries.releases(Ecosystem::Npm, name, &BTreeSet::new()).err().map(|error| error.0).unwrap_or_default();
    let host = server.base.trim_start_matches("http://");
    assert_eq!(ask(&server.registries(None), "busy-package"), format!("{host} answered status 503"));
    assert_eq!(ask(&server.registries(None), "broken-package"), format!("{host} answered with a document that is not understood"));
    let https_only = HttpPackageRegistries { http: RegistryHttp::new("9.9.9", true), ..server.registries(None) };
    assert_eq!(ask(&https_only, "left-pad"), format!("{host} cannot be reached"));
}

/// Asks the real registries; `WARD_TRUST_NETWORK=1` turns it on.
#[test]
fn every_public_registry_knows_a_known_package_and_not_an_invented_one() {
    if std::env::var_os("WARD_TRUST_NETWORK").is_none() {
        return;
    }
    let registries = HttpPackageRegistries::public("0.0.0");
    for (ecosystem, known, version, invented) in [
        (Ecosystem::Maven, "junit:junit", "4.13.2", "org.junit:ward-invented-name-zz91"),
        (Ecosystem::Npm, "@types/node", "20.0.0", "@types/ward-invented-name-zz91"),
        (Ecosystem::PyPi, "requests", "2.31.0", "ward-invented-name-zz91"),
        (Ecosystem::SwiftUrl, "github.com/apple/swift-log", "1.5.4", "github.com/apple/ward-invented-name-zz91"),
        (Ecosystem::CratesIo, "serde", "1.0.200", "ward-invented-name-zz91"),
        (Ecosystem::NuGet, "Newtonsoft.Json", "13.0.3", "Ward.Invented.Name.Zz91"),
    ] {
        let versions = BTreeSet::from([version.to_owned()]);
        let dates = registries.releases(ecosystem, known, &versions);
        assert!(matches!(&dates, Ok(Some(dates)) if dates.contains_key(version)), "{known}: {dates:?}");
        assert_eq!(registries.releases(ecosystem, invented, &versions), Ok(None), "{invented}");
    }
}
