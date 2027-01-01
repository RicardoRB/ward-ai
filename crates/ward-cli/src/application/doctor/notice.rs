//! The update notice that ends an interactive command, with at most one lookup a day, as the
//! automatic notice of 0.12.x (`UpdateNoticeService#automaticNotice`).

use super::{outdated, release, shown};
use crate::domain::doctor::{CachedCheck, InstallationInspection, ReleaseLookup, UpdateCheckCache};

const THROTTLE_SECONDS: u64 = 24 * 60 * 60;

/// The host facts the automatic check depends on.
#[derive(Debug, Clone, Copy, Default)]
pub struct UpdateHost {
    /// Standard input and standard output are terminals.
    pub interactive: bool,
    /// `CI` is set and not empty.
    pub ci: bool,
    /// `WARD_NO_UPDATE_CHECK` is set and not empty.
    pub opted_out: bool,
}

/// Whether a newer release exists, from the cache when the last lookup is younger than a day.
pub struct UpdateNotice {
    running: String,
    lookup: Box<dyn ReleaseLookup>,
    cache: Box<dyn UpdateCheckCache>,
    now: Box<dyn Fn() -> u64>,
    host: UpdateHost,
    installation: Box<dyn InstallationInspection>,
}

impl UpdateNotice {
    /// `now` gives the current time in seconds since the Unix epoch.
    pub fn new(running: &str, lookup: Box<dyn ReleaseLookup>, cache: Box<dyn UpdateCheckCache>, now: Box<dyn Fn() -> u64>, host: UpdateHost, installation: Box<dyn InstallationInspection>) -> UpdateNotice {
        UpdateNotice { running: running.to_owned(), lookup, cache, now, host, installation }
    }

    /// The line to print on stderr after an interactive command; none when no newer release is
    /// known or the check is off.
    pub fn automatic_notice(&self) -> Option<String> {
        let running = release(&self.running);
        if let Some(reason) = self.skip(running.is_none()) {
            log::debug!("event=update-check status=skipped reason={reason}");
            return None;
        }
        let running = running?;
        let now = (self.now)();
        let cached = self.cache.read().filter(|check| now < check.checked_at.saturating_add(THROTTLE_SECONDS)).and_then(|check| release(&check.latest));
        let latest = match cached {
            Some(latest) => {
                log::debug!("event=update-check status=cached");
                latest
            }
            None => self.look_up(now, running),
        };
        (latest > running).then(|| format!("ward: {}", outdated(latest, running, self.installation.installation())))
    }

    fn skip(&self, development: bool) -> Option<&'static str> {
        if !self.host.interactive {
            Some("no-console")
        } else if self.host.ci {
            Some("ci")
        } else if self.host.opted_out {
            Some("opt-out")
        } else {
            development.then_some("development")
        }
    }

    fn look_up(&self, now: u64, running: [u32; 3]) -> [u32; 3] {
        let found = self.lookup.latest().as_deref().and_then(release);
        log::debug!("event=update-check status=looked-up result={}", if found.is_some() { "found" } else { "unknown" });
        // An unknown result is cached as current so an offline machine waits a day before retrying.
        let latest = found.unwrap_or(running);
        self.cache.write(&CachedCheck { checked_at: now, latest: shown(latest) });
        latest
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::doctor::Installation;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    const DAY: u64 = 24 * 60 * 60;
    const NOW: u64 = 1_765_000_000;

    struct Lookup(Option<&'static str>, Rc<Cell<u32>>);

    impl ReleaseLookup for Lookup {
        fn latest(&self) -> Option<String> {
            self.1.set(self.1.get() + 1);
            self.0.map(str::to_owned)
        }
    }

    struct Cache(Rc<RefCell<Option<CachedCheck>>>);

    impl UpdateCheckCache for Cache {
        fn read(&self) -> Option<CachedCheck> {
            self.0.borrow().clone()
        }

        fn write(&self, check: &CachedCheck) {
            *self.0.borrow_mut() = Some(check.clone());
        }
    }

    struct Installed(Installation);

    impl InstallationInspection for Installed {
        fn installation(&self) -> Installation {
            self.0
        }
    }

    struct Run {
        lookups: Rc<Cell<u32>>,
        stored: Rc<RefCell<Option<CachedCheck>>>,
    }

    fn interactive() -> UpdateHost {
        UpdateHost { interactive: true, ..UpdateHost::default() }
    }

    fn notice(running: &str, latest: Option<&'static str>, cached: Option<CachedCheck>, host: UpdateHost) -> (Option<String>, Run) {
        notice_of(Installation::UnixScript, running, latest, cached, host)
    }

    fn notice_of(installation: Installation, running: &str, latest: Option<&'static str>, cached: Option<CachedCheck>, host: UpdateHost) -> (Option<String>, Run) {
        let run = Run { lookups: Rc::new(Cell::new(0)), stored: Rc::new(RefCell::new(cached)) };
        let service = UpdateNotice::new(running, Box::new(Lookup(latest, Rc::clone(&run.lookups))), Box::new(Cache(Rc::clone(&run.stored))), Box::new(|| NOW), host, Box::new(Installed(installation)));
        (service.automatic_notice(), run)
    }

    #[test]
    fn a_newer_release_gives_the_notice_and_is_cached() {
        let (line, run) = notice("0.12.4", Some("v0.13.0"), None, interactive());
        assert_eq!(line.as_deref(), Some("ward: v0.13.0 is available (you have v0.12.4). Update: curl -fsSL https://raw.githubusercontent.com/RicardoRB/ward-ai/main/install.sh | sh"));
        assert_eq!(*run.stored.borrow(), Some(CachedCheck { checked_at: NOW, latest: "0.13.0".to_owned() }));
    }

    #[test]
    fn the_notice_names_the_command_of_the_installation() {
        let commands = [
            (Installation::WindowsScript, "irm https://raw.githubusercontent.com/RicardoRB/ward-ai/main/install.ps1 | iex"),
            (Installation::Homebrew, "brew update && brew upgrade ward-ai-hq/tap/ward"),
            (Installation::Scoop, "scoop update ward"),
            (Installation::Deb("aarch64"), "(cd \"$(mktemp -d)\" && curl -fsSLO https://github.com/RicardoRB/ward-ai/releases/download/v0.13.0/ward-linux-aarch64.deb && sudo apt install ./ward-linux-aarch64.deb)"),
            (Installation::Rpm("x86_64"), "sudo dnf install https://github.com/RicardoRB/ward-ai/releases/download/v0.13.0/ward-linux-x86_64.rpm"),
        ];
        for (installation, command) in commands {
            let (line, _) = notice_of(installation, "0.12.4", Some("v0.13.0"), None, interactive());
            assert_eq!(line, Some(format!("ward: v0.13.0 is available (you have v0.12.4). Update: {command}")), "{installation:?}");
        }
    }

    #[test]
    fn the_latest_release_gives_no_notice() {
        let (line, run) = notice("0.13.0", Some("v0.13.0"), None, interactive());
        assert_eq!((line, run.lookups.get()), (None, 1));
    }

    #[test]
    fn a_lookup_younger_than_a_day_is_reused() {
        let cached = CachedCheck { checked_at: NOW - DAY + 1, latest: "0.13.1".to_owned() };
        let (line, run) = notice("0.13.0", Some("v0.14.0"), Some(cached), interactive());
        assert!(line.is_some_and(|line| line.starts_with("ward: v0.13.1 is available")));
        assert_eq!(run.lookups.get(), 0);
        let stale = CachedCheck { checked_at: NOW - DAY, latest: "0.13.1".to_owned() };
        let (line, run) = notice("0.13.0", Some("v0.14.0"), Some(stale), interactive());
        assert!(line.is_some_and(|line| line.starts_with("ward: v0.14.0 is available")));
        assert_eq!(run.lookups.get(), 1);
    }

    #[test]
    fn a_failed_lookup_is_silent_and_waits_a_day() {
        let (line, run) = notice("0.13.0", None, None, interactive());
        assert_eq!((line, run.lookups.get()), (None, 1));
        assert_eq!(*run.stored.borrow(), Some(CachedCheck { checked_at: NOW, latest: "0.13.0".to_owned() }));
    }

    #[test]
    fn every_switch_turns_the_lookup_off() {
        for host in [UpdateHost::default(), UpdateHost { ci: true, ..interactive() }, UpdateHost { opted_out: true, ..interactive() }] {
            let (line, run) = notice("0.12.4", Some("v0.13.0"), None, host);
            assert_eq!((line, run.lookups.get(), run.stored.borrow().is_none()), (None, 0, true));
        }
        let (line, run) = notice("0.13.0-SNAPSHOT", Some("v0.13.0"), None, interactive());
        assert_eq!((line, run.lookups.get()), (None, 0));
    }
}
