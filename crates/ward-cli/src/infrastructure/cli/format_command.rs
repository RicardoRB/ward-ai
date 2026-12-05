//! `ward format`: the text and JSON reports of the files the formatter looked at, and the exit
//! code: 0 formatted, 1 a file needs formatting (`--check`), 2 a file was refused or failed.

use super::args::FormatArgs;
use super::{emit, Environment};
use crate::application::format::{FormatFileOutcome, FormatService, Verdict};
use serde_json::{json, Map, Value};
use std::io::Write;

const OK: i32 = 0;
const FAILED: i32 = 1;
const ERROR: i32 = 2;

pub(super) fn run(args: &FormatArgs, env: &Environment, service: &FormatService, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    if args.format != "text" && args.format != "json" {
        emit(err, "ward format: --format must be text or json\n");
        return ERROR;
    }
    let json = args.format == "json";
    let directory = env.directory.join(args.directory.clone().unwrap_or_default());
    match service.format(&directory, &args.paths, !args.check) {
        Ok(outcomes) => {
            log::debug!("event=format-command check={} files={}", args.check, outcomes.len());
            render(&outcomes, json, args.check, out, err)
        }
        Err(error) => fail(&error.0, json, out, err),
    }
}

fn render(outcomes: &[FormatFileOutcome], json: bool, check: bool, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    if json {
        emit(out, &format!("{}\n", report(outcomes)));
    } else {
        outcomes.iter().for_each(|outcome| print_text(outcome, out, err));
    }
    exit_code(outcomes, check)
}

fn print_text(outcome: &FormatFileOutcome, out: &mut dyn Write, err: &mut dyn Write) {
    let path = &outcome.path;
    match outcome.verdict {
        Verdict::Written => emit(out, &format!("formatted {path}\n")),
        Verdict::NeedsFormatting => emit(out, &format!("needs formatting {path}:{}\n", outcome.line)),
        Verdict::Refused => emit(err, &format!("refused {path}:{}: {}\n", outcome.line, outcome.reason)),
        Verdict::Failed => emit(err, &format!("failed {path}: {}\n", outcome.reason)),
        Verdict::Unchanged => {}
    }
}

fn report(outcomes: &[FormatFileOutcome]) -> String {
    let files: Vec<Value> = outcomes.iter().map(file).collect();
    json!({ "files": files }).to_string()
}

fn file(outcome: &FormatFileOutcome) -> Value {
    let mut map = Map::new();
    map.insert("path".to_owned(), json!(outcome.path));
    map.insert("status".to_owned(), json!(outcome.verdict.id()));
    map.insert("line".to_owned(), json!(outcome.line));
    map.insert("reason".to_owned(), json!(outcome.reason));
    Value::Object(map)
}

fn exit_code(outcomes: &[FormatFileOutcome], check: bool) -> i32 {
    if outcomes.iter().any(|outcome| outcome.verdict.is_broken()) {
        return ERROR;
    }
    if check && outcomes.iter().any(|outcome| outcome.verdict == Verdict::NeedsFormatting) {
        return FAILED;
    }
    OK
}

fn fail(message: &str, json: bool, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    if json {
        emit(out, &format!("{}\n", json!({ "files": [], "error": message })));
    } else {
        emit(err, &format!("ward format: {message}\n"));
    }
    ERROR
}
