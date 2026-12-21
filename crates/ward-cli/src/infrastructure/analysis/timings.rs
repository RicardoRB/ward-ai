//! Records where a run spends its time, on request (`ward check --timings` or `--trace-file`): one
//! span per phase of the run, per file and per rule on a file, on the thread that ran it. It keeps
//! paths, rule ids and times only, never source text, and passes every call on to the work behind it.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::ThreadId;
use std::time::Instant;
use ward_analysis_api::domain::port::{FilePhase, FileWork};

/// How many rules and files the summary lists.
const SLOWEST: usize = 10;
/// The index of a span without a path.
const NO_PATH: u32 = u32::MAX;

/// A [`FileWork`] that records the spans of a run and passes every call on to `inner`.
pub struct RecordedWork {
    inner: Arc<dyn FileWork>,
    epoch: Instant,
    state: Mutex<Spans>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Phase,
    File { cached: bool },
    Parse,
    Rule,
}

#[derive(Clone, Copy)]
struct Span {
    kind: Kind,
    name: u32,
    path: u32,
    thread: u32,
    /// Microseconds since the run started.
    start: u64,
    took: u64,
}

/// The spans, with each name and path kept once.
#[derive(Default)]
struct Spans {
    names: Vec<String>,
    index: HashMap<String, u32>,
    threads: HashMap<ThreadId, u32>,
    thread_names: Vec<String>,
    spans: Vec<Span>,
}

impl Spans {
    fn intern(&mut self, text: &str) -> u32 {
        if let Some(&at) = self.index.get(text) {
            return at;
        }
        let at = u32::try_from(self.names.len()).unwrap_or(NO_PATH);
        self.names.push(text.to_owned());
        self.index.insert(text.to_owned(), at);
        at
    }

    fn thread(&mut self) -> u32 {
        let current = std::thread::current();
        let next = u32::try_from(self.thread_names.len()).unwrap_or(0);
        *self.threads.entry(current.id()).or_insert_with(|| {
            let name = current.name().map_or_else(|| format!("worker {next}"), str::to_owned);
            self.thread_names.push(name);
            next
        })
    }

    fn name(&self, at: u32) -> &str {
        self.names.get(at as usize).map_or("", String::as_str)
    }
}

impl RecordedWork {
    /// Records the spans of the work that `inner` sees too.
    #[must_use]
    pub fn new(inner: Arc<dyn FileWork>) -> Self {
        Self { inner, epoch: Instant::now(), state: Mutex::new(Spans::default()) }
    }

    fn state(&self) -> MutexGuard<'_, Spans> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn record(&self, kind: Kind, name: &str, path: Option<&str>, started: Instant) {
        let took = micros(started.elapsed().as_micros());
        let start = micros(started.saturating_duration_since(self.epoch).as_micros());
        let mut state = self.state();
        let name = state.intern(name);
        let path = path.map_or(NO_PATH, |path| state.intern(path));
        let thread = state.thread();
        state.spans.push(Span { kind, name, path, thread, start, took });
    }

    /// The table of `--timings`: the time per phase, the slowest rules and the slowest files.
    #[must_use]
    pub fn summary(&self) -> String {
        let state = self.state();
        let mut text = String::from("ward: timings\n");
        render(&phases(&state), &mut text);
        text.push_str(&files(&state));
        render(&slowest_rules(&state), &mut text);
        render(&slowest_files(&state), &mut text);
        text
    }

    /// Writes the spans to `out` in the Chrome trace event format, which ui.perfetto.dev opens.
    ///
    /// # Errors
    /// When `out` cannot be written.
    pub fn write_trace(&self, out: &mut dyn Write) -> io::Result<()> {
        let state = self.state();
        out.write_all(b"{\"displayTimeUnit\":\"ms\",\"traceEvents\":[\n")?;
        let mut first = true;
        for (thread, name) in state.thread_names.iter().enumerate() {
            separate(out, &mut first)?;
            write!(out, "{{\"name\":\"thread_name\",\"ph\":\"M\",\"pid\":1,\"tid\":{thread},\"args\":{{\"name\":{}}}}}", quoted(name))?;
        }
        for span in &state.spans {
            separate(out, &mut first)?;
            out.write_all(event(&state, span).as_bytes())?;
        }
        out.write_all(b"\n]}\n")
    }
}

impl FileWork for RecordedWork {
    fn run(&self, path: &str, phase: FilePhase, label: &str, work: &mut dyn FnMut()) {
        let started = Instant::now();
        self.inner.run(path, phase, label, work);
        let kind = if phase == FilePhase::Parse { Kind::Parse } else { Kind::Rule };
        self.record(kind, if kind == Kind::Parse { "parse" } else { label }, None, started);
    }

    fn waiting(&self, wait: &mut dyn FnMut()) {
        self.inner.waiting(wait);
    }

    fn begin(&self, files: usize) {
        self.inner.begin(files);
    }

    fn done(&self, path: &str, started: Instant, cached: bool) {
        self.inner.done(path, started, cached);
        self.record(Kind::File { cached }, path, Some(path), started);
    }

    fn phase(&self, name: &str, started: Instant) {
        self.inner.phase(name, started);
        self.record(Kind::Phase, name, None, started);
    }
}

/// What `ward check --timings` and `--trace-file` ask for, written when the run ends.
pub struct RunTimings {
    work: Arc<RecordedWork>,
    table: bool,
    trace: Option<PathBuf>,
}

impl RunTimings {
    #[must_use]
    pub fn new(work: Arc<RecordedWork>, table: bool, trace: Option<PathBuf>) -> Self {
        Self { work, table, trace }
    }

    /// Writes the trace file, then the table to `err`; a trace that cannot be written is named on
    /// `err` and makes the run an error.
    pub fn finish(&self, code: i32, err: &mut dyn Write) -> i32 {
        let written = self.trace.as_deref().map_or(Ok(()), |path| write_file(&self.work, path));
        if self.table {
            crate::infrastructure::best_effort::best_effort("stream-write-failed", err.write_all(self.work.summary().as_bytes()));
        }
        match written {
            Ok(()) => code,
            Err(error) => {
                let _ = writeln!(err, "ward: cannot write the trace file: {error}");
                2
            }
        }
    }
}

fn write_file(work: &RecordedWork, path: &Path) -> io::Result<()> {
    let mut out = io::BufWriter::new(std::fs::File::create(path)?);
    work.write_trace(&mut out)?;
    out.flush()
}

fn micros(value: u128) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

fn seconds(micros: u64) -> String {
    format!("{:.2}", micros as f64 / 1_000_000.0)
}

fn quoted(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_owned())
}

fn separate(out: &mut dyn Write, first: &mut bool) -> io::Result<()> {
    if !std::mem::take(first) {
        out.write_all(b",\n")?;
    }
    Ok(())
}

fn category(kind: Kind) -> &'static str {
    match kind {
        Kind::Phase => "phase",
        Kind::File { .. } => "file",
        Kind::Parse => "parse",
        Kind::Rule => "rule",
    }
}

fn event(state: &Spans, span: &Span) -> String {
    let mut args = String::new();
    // A rule or parse span lies inside the span of its file on the same thread, which names the path.
    if let Kind::File { cached } = span.kind {
        let _ = write!(args, "\"path\":{},\"cached\":{cached}", quoted(state.name(span.path)));
    }
    format!(
        "{{\"name\":{},\"cat\":\"{}\",\"ph\":\"X\",\"pid\":1,\"tid\":{},\"ts\":{},\"dur\":{},\"args\":{{{args}}}}}",
        quoted(state.name(span.name)),
        category(span.kind),
        span.thread,
        span.start,
        span.took
    )
}

/// A line of the table: its label, its seconds and the column after them.
type Row = (String, String, String);

fn row(label: impl Into<String>, seconds: impl Into<String>, rest: impl Into<String>) -> Row {
    (label.into(), seconds.into(), rest.into())
}

/// Writes `rows` with the numbers first, so a long path does not push them out of line.
fn render(rows: &[Row], text: &mut String) {
    for (label, seconds, rest) in rows {
        let _ = writeln!(text, "  {seconds:>8}{rest}  {label}");
    }
}

/// The total of each phase in the order the phases first ran, and after `rules` the parse time of
/// the files, summed over the threads.
fn phases(state: &Spans) -> Vec<Row> {
    let mut order: Vec<(u32, u64)> = Vec::new();
    for span in state.spans.iter().filter(|span| span.kind == Kind::Phase) {
        match order.iter_mut().find(|(name, _)| *name == span.name) {
            Some((_, took)) => *took += span.took,
            None => order.push((span.name, span.took)),
        }
    }
    let mut rows = vec![row("phase", "seconds", "")];
    // A phase named `parent: part` is a part of the phase `parent` and is listed under it.
    let parts_of = |parent: &str| order.iter().filter(|(name, _)| state.name(*name).split_once(": ").is_some_and(|(head, _)| head == parent)).copied().collect::<Vec<_>>();
    let is_part = |name: &str| name.split_once(": ").is_some_and(|(head, _)| order.iter().any(|(other, _)| state.name(*other) == head));
    for (name, took) in order.iter().filter(|(name, _)| !is_part(state.name(*name))) {
        rows.push(row(state.name(*name), seconds(*took), ""));
        if state.name(*name) == "rules" {
            let parse = state.spans.iter().filter(|span| span.kind == Kind::Parse).map(|span| span.took).sum();
            rows.push(row("  parse (summed over threads)", seconds(parse), ""));
        }
        for (part, took) in parts_of(state.name(*name)) {
            let label = state.name(part).split_once(": ").map_or("", |(_, label)| label);
            rows.push(row(format!("  {label}"), seconds(took), ""));
        }
    }
    rows
}

fn files(state: &Spans) -> String {
    let cached = state.spans.iter().filter(|span| span.kind == Kind::File { cached: true }).count();
    let analysed = state.spans.iter().filter(|span| span.kind == Kind::File { cached: false }).count();
    let threads = state.spans.iter().filter(|span| matches!(span.kind, Kind::File { .. })).map(|span| span.thread).collect::<std::collections::BTreeSet<_>>().len();
    format!("  files: {analysed} analysed, {cached} from the cache, on {threads} threads\n")
}

fn slowest_rules(state: &Spans) -> Vec<Row> {
    let mut totals: HashMap<u32, (u64, usize)> = HashMap::new();
    for span in state.spans.iter().filter(|span| span.kind == Kind::Rule) {
        let total = totals.entry(span.name).or_default();
        total.0 += span.took;
        total.1 += 1;
    }
    let mut rules: Vec<(&str, u64, usize)> = totals.into_iter().map(|(name, (took, files))| (state.name(name), took, files)).collect();
    rules.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let mut rows = vec![row("slowest rules", "seconds", format!(" {:>6}", "files"))];
    rows.extend(rules.into_iter().take(SLOWEST).map(|(name, took, files)| row(name, seconds(took), format!(" {files:>6}"))));
    rows
}

fn slowest_files(state: &Spans) -> Vec<Row> {
    let mut files: Vec<&Span> = state.spans.iter().filter(|span| matches!(span.kind, Kind::File { .. })).collect();
    files.sort_by(|a, b| b.took.cmp(&a.took).then(state.name(a.path).cmp(state.name(b.path))));
    let mut rows = vec![row("slowest files", "seconds", "")];
    rows.extend(files.into_iter().take(SLOWEST).map(|span| {
        let note = if span.kind == (Kind::File { cached: true }) { " (cached)" } else { "" };
        row(format!("{}{note}", state.name(span.path)), seconds(span.took), "")
    }));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use ward_analysis_api::domain::port::{UntimedFileWork, phase, time};

    fn recorded() -> RecordedWork {
        let work = RecordedWork::new(Arc::new(UntimedFileWork));
        phase(&work, "discovery", || ());
        phase(&work, "rules", || {
            for path in ["src/A.java", "src/B.java"] {
                let started = Instant::now();
                time(&work, path, FilePhase::Parse, "parse", || ());
                time(&work, path, FilePhase::Analysis, "ward:java/slow", || std::thread::sleep(Duration::from_millis(5)));
                time(&work, path, FilePhase::Analysis, "ward:java/quick", || ());
                work.done(path, started, false);
            }
            work.done("src/C.java", Instant::now(), true);
        });
        phase(&work, "report", || ());
        work
    }

    #[test]
    fn a_phase_named_with_a_parent_is_listed_under_it() {
        let work = RecordedWork::new(Arc::new(UntimedFileWork));
        phase(&work, "project index: Rust", || ());
        phase(&work, "project index: Java", || ());
        phase(&work, "project index", || ());
        phase(&work, "rules: rust declarations", || ());
        phase(&work, "rules", || ());
        let lines: Vec<String> = work.summary().lines().skip(2).take(6).map(|line| line.split_whitespace().skip(1).collect::<Vec<_>>().join(" ")).collect();
        assert_eq!(lines, ["project index", "Rust", "Java", "rules", "parse (summed over threads)", "rust declarations"]);
    }

    #[test]
    fn the_summary_lists_the_phases_in_order_the_slowest_rule_first_and_the_cache_hits() {
        let summary = recorded().summary();
        let at = |needle: &str| summary.find(needle).unwrap_or_else(|| panic!("{needle} in {summary}"));
        assert!(at("discovery") < at("rules") && at("rules") < at("parse (summed over threads)") && at("parse (summed") < at("report"));
        assert!(summary.contains("files: 2 analysed, 1 from the cache, on 1 threads"), "{summary}");
        assert!(at("ward:java/slow") < at("ward:java/quick"));
        let slow = summary.lines().find(|line| line.contains("ward:java/slow")).unwrap_or_default();
        assert_eq!(slow.split_whitespace().nth(1), Some("2"), "two files: {slow}");
        assert!(summary.contains("src/C.java (cached)"), "{summary}");
    }

    #[test]
    fn the_trace_is_json_with_a_span_per_phase_file_and_rule_and_no_source_text() {
        let mut out = Vec::new();
        recorded().write_trace(&mut out).expect("written");
        let trace: serde_json::Value = serde_json::from_slice(&out).expect("valid JSON");
        let events = trace["traceEvents"].as_array().expect("events");
        let of = |cat: &str| events.iter().filter(|event| event["cat"] == cat).collect::<Vec<_>>();
        let phases: Vec<&str> = of("phase").iter().filter_map(|event| event["name"].as_str()).collect();
        assert_eq!(phases, ["discovery", "rules", "report"]);
        assert_eq!(of("file").len(), 3);
        assert_eq!(of("parse").len(), 2);
        assert_eq!(of("rule").len(), 4);
        let cached: Vec<&serde_json::Value> = of("file").into_iter().filter(|event| event["args"]["cached"] == true).collect();
        assert_eq!(cached.len(), 1);
        assert_eq!(cached[0]["args"]["path"], "src/C.java");
        assert!(events.iter().any(|event| event["ph"] == "M" && event["name"] == "thread_name"));
        for event in events.iter().filter(|event| event["ph"] == "X") {
            assert!(event["ts"].is_u64() && event["dur"].is_u64() && event["tid"].is_u64());
            let keys: Vec<&String> = event["args"].as_object().expect("args").keys().collect();
            let expected: &[&str] = if event["cat"] == "file" { &["path", "cached"] } else { &[] };
            assert_eq!(keys, expected, "only a file's path and its cache flag");
        }
    }

    #[test]
    fn a_trace_that_cannot_be_written_makes_the_run_an_error() {
        let timings = RunTimings::new(Arc::new(recorded()), false, Some(PathBuf::from("/nonexistent-dir/trace.json")));
        let mut err = Vec::new();
        assert_eq!(timings.finish(0, &mut err), 2);
        assert!(String::from_utf8_lossy(&err).contains("cannot write the trace file"));
    }

    #[test]
    fn the_inner_work_still_sees_every_call() {
        let work = RecordedWork::new(Arc::new(UntimedFileWork));
        assert_eq!(time(&work, "a", FilePhase::Analysis, "r", || 3), Some(3));
        let mut waited = false;
        work.waiting(&mut || waited = true);
        work.begin(1);
        assert!(waited);
    }
}
