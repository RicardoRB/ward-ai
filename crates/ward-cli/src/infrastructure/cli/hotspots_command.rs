//! `ward hotspots`: the files that are complex and change often.

use super::args::HotspotsArgs;
use super::check_command::{Environment, Services};
use super::emit;
use crate::application::hotspots::HotspotReport;
use crate::domain::hotspots::{DEFAULT_SINCE, DEFAULT_TOP};
use crate::domain::paths;
use serde_json::json;
use std::io::Write;

const OK: i32 = 0;
const ERROR: i32 = 2;

pub fn run(args: &HotspotsArgs, env: &Environment, services: &Services, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let json = match args.format.as_str() {
        "text" => false,
        "json" => true,
        other => return fail(err, &format!("--format '{other}' is not text or json")),
    };
    let top = match args.top.map(usize::try_from) {
        None => DEFAULT_TOP,
        Some(Ok(top)) if top > 0 => top,
        Some(_) => return fail(err, "--top must be at least 1"),
    };
    let directory = paths::normalize(&env.directory.join(args.directory.as_deref().unwrap_or_else(|| std::path::Path::new("."))));
    match services.hotspots.report(&directory, args.since.as_deref().unwrap_or(DEFAULT_SINCE), top) {
        Ok(report) => {
            emit(out, &if json { format!("{}\n", document(&report)) } else { text(&report) });
            OK
        }
        Err(message) => {
            if json {
                emit(out, &format!("{}\n", json!({ "status": "ERROR", "error": message })));
            }
            fail(err, &message)
        }
    }
}

fn fail(err: &mut dyn Write, message: &str) -> i32 {
    emit(err, &format!("ward hotspots: {message}\n"));
    ERROR
}

fn document(report: &HotspotReport) -> String {
    let hotspots: Vec<_> = report
        .hotspots
        .iter()
        .map(|hotspot| {
            let functions: Vec<_> = hotspot.functions.iter().map(|function| json!({ "line": function.line, "complexity": function.complexity })).collect();
            json!({ "path": hotspot.path, "commits": hotspot.commits, "complexity": hotspot.complexity, "score": hotspot.score, "functions": functions })
        })
        .collect();
    json!({ "since": report.since, "commits": report.commits, "hotspots": hotspots }).to_string()
}

fn text(report: &HotspotReport) -> String {
    if report.hotspots.is_empty() {
        return format!("No hotspots: no analysed file changed in the {} commits since {}.\n", report.commits, report.since);
    }
    let mut text = format!("Hotspots since {} ({} commits in the period)\n", report.since, report.commits);
    for (index, hotspot) in report.hotspots.iter().enumerate() {
        text.push_str(&format!("\n{:>2}. {}\n    commits {}  complexity {}  score {}\n", index + 1, hotspot.path, hotspot.commits, hotspot.complexity, hotspot.score));
        for function in &hotspot.functions {
            text.push_str(&format!("      line {}  complexity {}\n", function.line, function.complexity));
        }
    }
    text
}
