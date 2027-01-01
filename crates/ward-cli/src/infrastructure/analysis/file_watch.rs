//! Tells the user how the analysis of the files of a run goes: a warning on stderr that names a file
//! and the rule that takes much longer on it than a file should take, while it still runs when other
//! files finish meanwhile, and, on a terminal, how many files are done.

use std::collections::{BTreeSet, HashMap};
use std::io::Write;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::ThreadId;
use std::time::{Duration, Instant};
use ward_analysis_api::domain::port::{FilePhase, FileWork};

/// How long one rule may take on one file before the run names them.
// shortcut: a fixed limit, not one relative to the other files; make it relative if it proves noisy.
const SLOW: Duration = Duration::from_secs(30);
/// How often the progress line is written at most.
const TICK: Duration = Duration::from_millis(500);
/// How many files analysed again the log of a warm run names at most.
const NAMED_AGAIN: usize = 50;

/// A [`FileWork`] that warns about slow files and shows the files done.
pub struct WatchedFiles {
    progress: bool,
    slow: Duration,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    total: usize,
    done: usize,
    /// How many of the files done came from the cache.
    cached: usize,
    /// The first files that were analysed, in the order they were done.
    analysed: Vec<String>,
    shown: Option<Instant>,
    running: HashMap<ThreadId, Running>,
    /// The files and rules already named, so each is named once.
    named: BTreeSet<(String, String)>,
}

struct Running {
    path: String,
    rule: String,
    started: Instant,
}

impl WatchedFiles {
    /// Shows the files done on stderr when `progress`, which a terminal wants.
    #[must_use]
    pub fn new(progress: bool) -> Self {
        Self::with_limit(progress, SLOW)
    }

    fn with_limit(progress: bool, slow: Duration) -> Self {
        Self { progress, slow, state: Mutex::new(State::default()) }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The event that names the files a warm run analysed again, once every file is done; nothing
    /// for a run that found no file in the cache, which analysed all of them.
    fn analysed_again(state: &State) -> Option<String> {
        let again = state.done - state.cached;
        if state.done != state.total || state.cached == 0 || again == 0 {
            return None;
        }
        let mut named: Vec<&str> = state.analysed.iter().map(String::as_str).collect();
        named.sort_unstable();
        Some(format!("event=files-analysed-again files={again} unnamed={} paths={named:?}", again - named.len()))
    }

    /// Names each running or just finished rule that has taken longer than the limit.
    fn name_slow(&self, state: &mut State, finished: Option<(&str, &str, Duration)>) {
        let now = Instant::now();
        let mut slow: Vec<(String, String, Duration)> = state
            .running
            .values()
            .map(|running| (running.path.clone(), running.rule.clone(), now.duration_since(running.started)))
            .collect();
        slow.extend(finished.map(|(path, rule, took)| (path.to_owned(), rule.to_owned(), took)));
        for (path, rule, took) in slow {
            if took >= self.slow && state.named.insert((path.clone(), rule.clone())) {
                if self.progress {
                    clear_line();
                }
                log::warn!("event=slow-file path={path} rule={rule} seconds={}", took.as_secs());
            }
        }
    }
}

impl FileWork for WatchedFiles {
    fn run(&self, path: &str, phase: FilePhase, label: &str, work: &mut dyn FnMut()) {
        let started = Instant::now();
        let rule = if phase == FilePhase::Parse { "parse" } else { label };
        let thread = std::thread::current().id();
        self.state().running.insert(thread, Running { path: path.to_owned(), rule: rule.to_owned(), started });
        work();
        let mut state = self.state();
        state.running.remove(&thread);
        let took = started.elapsed();
        if took >= self.slow {
            self.name_slow(&mut state, Some((path, rule, took)));
        }
    }

    fn begin(&self, files: usize) {
        let mut state = self.state();
        state.total = files;
        state.done = 0;
        state.cached = 0;
        state.analysed.clear();
        state.shown = None;
    }

    fn done(&self, path: &str, _started: Instant, cached: bool) {
        let mut state = self.state();
        state.done += 1;
        if cached {
            state.cached += 1;
        } else if state.analysed.len() < NAMED_AGAIN {
            state.analysed.push(path.to_owned());
        }
        if let Some(event) = Self::analysed_again(&state) {
            log::debug!("{event}");
        }
        self.name_slow(&mut state, None);
        if !self.progress {
            return;
        }
        let finished = state.done >= state.total;
        if finished || state.shown.is_none_or(|shown| shown.elapsed() >= TICK) {
            state.shown = Some(Instant::now());
            let mut err = std::io::stderr().lock();
            let line = if finished { "\r\x1b[2K".to_owned() } else { format!("\r\x1b[2Kward: {} of {} files analysed", state.done, state.total) };
            // A progress line on a closed stderr has no reader to tell.
            crate::infrastructure::best_effort::best_effort("stream-write-failed", err.write_all(line.as_bytes()));
            crate::infrastructure::best_effort::best_effort("stream-flush-failed", err.flush());
        }
    }
}

fn clear_line() {
    crate::infrastructure::best_effort::best_effort("stream-write-failed", std::io::stderr().write_all(b"\r\x1b[2K"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_over_the_limit_is_named_once_and_a_quick_one_never() {
        let watched = WatchedFiles::with_limit(false, Duration::from_millis(20));
        watched.begin(2);
        watched.run("A.java", FilePhase::Analysis, "ward:java/quick", &mut || {});
        watched.run("B.java", FilePhase::Analysis, "ward:java/slow", &mut || std::thread::sleep(Duration::from_millis(30)));
        watched.run("B.java", FilePhase::Analysis, "ward:java/slow", &mut || std::thread::sleep(Duration::from_millis(30)));
        watched.done("A.java", Instant::now(), false);
        watched.done("B.java", Instant::now(), false);
        let state = watched.state();
        assert_eq!(state.named, BTreeSet::from([("B.java".to_owned(), "ward:java/slow".to_owned())]));
        assert_eq!((state.done, state.total), (2, 2));
        assert!(state.running.is_empty());
    }

    #[test]
    fn a_rule_that_still_runs_is_named_when_another_file_is_done() {
        let watched = WatchedFiles::with_limit(false, Duration::from_millis(10));
        watched.begin(2);
        std::thread::scope(|scope| {
            scope.spawn(|| watched.run("Long.java", FilePhase::Parse, "", &mut || std::thread::sleep(Duration::from_millis(200))));
            std::thread::sleep(Duration::from_millis(50));
            watched.done("Short.java", Instant::now(), true);
            assert!(watched.state().named.contains(&("Long.java".to_owned(), "parse".to_owned())));
        });
    }

    /// The event of a run of `analysed` files the cache did not have and `cached` it had.
    fn event(analysed: &[String], cached: usize) -> Option<String> {
        let watched = WatchedFiles::new(false);
        watched.begin(analysed.len() + cached);
        analysed.iter().for_each(|path| watched.done(path, Instant::now(), false));
        (0..cached).for_each(|file| watched.done(&format!("Cached{file}.java"), Instant::now(), true));
        let state = watched.state();
        WatchedFiles::analysed_again(&state)
    }

    #[test]
    fn a_warm_run_names_the_files_it_analysed_again_and_a_cold_or_unchanged_run_names_none() {
        let edited = ["B.java".to_owned(), "A.java".to_owned()];
        assert_eq!(event(&edited, 3).as_deref(), Some("event=files-analysed-again files=2 unnamed=0 paths=[\"A.java\", \"B.java\"]"));
        assert_eq!(event(&edited, 0), None);
        assert_eq!(event(&[], 3), None);
    }

    #[test]
    fn a_warm_run_that_analyses_many_files_again_names_only_the_first() {
        let edited: Vec<String> = (0..NAMED_AGAIN + 7).map(|file| format!("F{file}.java")).collect();
        let event = event(&edited, 1).expect("an event");
        assert!(event.contains(&format!("files={} unnamed=7 ", NAMED_AGAIN + 7)), "{event}");
        assert_eq!(event.matches(".java").count(), NAMED_AGAIN);
    }
}
