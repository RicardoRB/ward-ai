//! `ward-parity findings`: which findings a change moves, rule by rule (#1422). Both binaries run
//! every bundled rule of one language over the same tree, and the two sets of whole findings are
//! compared.

mod allow;
mod catalog;
mod judge;
mod passes;
mod report;
mod side;
mod tree;

use crate::run::{Scratch, say};
use std::collections::{BTreeSet, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread;

/// What one run compares.
struct Request<'a> {
    base: PathBuf,
    head: PathBuf,
    language: &'a str,
    part: catalog::Part,
    /// The directory that holds the `testdata/` and `crates/` both binaries analyse.
    source: PathBuf,
    /// The Git checkout of the change, whose allowance files count.
    repo: PathBuf,
    revision: &'a str,
}

fn request<'a>(map: &'a HashMap<String, String>) -> Result<Request<'a>, String> {
    let absolute = |name: &str| -> Result<PathBuf, String> {
        let value = map.get(name).ok_or_else(|| format!("--{name} is required"))?;
        std::path::absolute(value).map_err(|error| format!("--{name}: {error}"))
    };
    Ok(Request {
        base: absolute("reference")?,
        head: absolute("candidate")?,
        language: map.get("language").ok_or("--language is required")?,
        part: map.get("part").map_or(Ok(catalog::Part::WHOLE), |part| catalog::Part::parse(part))?,
        source: absolute("source")?,
        repo: absolute("repo")?,
        revision: map.get("base").ok_or("--base is required")?,
    })
}

/// Runs the comparison of one language and writes the report; true when the change may merge.
///
/// # Errors
/// Fails when either binary cannot be compared: it crashes, refuses its configuration, runs other
/// rules than it bundles, or analyses nothing.
pub fn run(map: &HashMap<String, String>, out: &mut dyn Write) -> Result<bool, String> {
    let request = request(map)?;
    let scratch = Scratch::new("findings").map_err(|error| error.to_string())?;
    let catalogs = catalog::Catalogs {
        base: catalog::read(&request.base, scratch.path())?,
        head: catalog::read(&request.head, scratch.path())?,
    };
    let shard = catalogs.shard(request.language, request.part)?;
    let allowances = allow::read(&request.repo, request.revision, &catalogs)?;
    let outcome = compare(&request, &shard, scratch.path())?;
    let verdict = judge::judge(&shard, &outcome, &allowances);
    report::write(&shard, &outcome, &verdict, out);
    if !verdict.passes() {
        say!(out, "\nFAILED: {}", verdict.reasons().join("; "));
    }
    Ok(verdict.passes())
}

/// Runs both binaries at once, each on its own copy of the tree with its own caches. The secret
/// rules run on one thread, so this halves their time; no result depends on what else runs.
fn compare(
    request: &Request,
    shard: &catalog::Shard,
    scratch: &Path,
) -> Result<judge::Outcome, String> {
    let one = |label: &'static str, binary: &Path, rules: &BTreeSet<String>| {
        let work = scratch.join(label);
        let tree = work.join("tree");
        tree::prepare(&request.source, &tree)?;
        let side = side::Side { label, binary, rules, tree: &tree, work: &work };
        let plan = passes::plan(&side, &shard.name)?;
        let mut refused = Vec::new();
        side.run(&plan, &mut refused).map(|results| (results, refused))
    };
    let (base, head) = thread::scope(|scope| {
        let base = scope.spawn(|| one("base", &request.base, &shard.base));
        let head = one("head", &request.head, &shard.head);
        let base = base.join().unwrap_or_else(|_| Err("the base run panicked".to_owned()));
        (base, head)
    });
    let ((base, refused), (head, _)) = (base?, head?);
    Ok(judge::Outcome { base, head, refused })
}
