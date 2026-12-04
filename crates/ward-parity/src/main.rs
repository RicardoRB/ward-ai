//! `ward-parity`: does a Ward program behave like the 0.12.x jar? (#1039)

mod corpora;
mod fixtures;
mod json;
mod run;

use run::Ward;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: ward-parity <fixtures|corpora|json> [options]
  --candidate <cmd>     program under test, e.g. 'target/release/ward' (required)
  --reference <cmd>     the 0.12.x jar, e.g. 'java -jar ward-cli/target/ward.jar' (json only)
  --resources <dir>     fixtures: ward-cli/src/test/resources
  --filter <text>       fixtures: only rules containing text; corpora: only this corpus key
  --archives <dir>      corpora: output directory of corpus/fetch-corpora.sh
  --reports <dir>       corpora: the committed benchmark directory
  --projects <file>     json: the pinned project list
  --intended <file>     json: the list of intended differences
  --jobs <n>            parallel analyses (default 4)";

fn options(args: &[String]) -> Result<HashMap<String, String>, String> {
    let mut map = HashMap::new();
    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        let name = flag
            .strip_prefix("--")
            .ok_or_else(|| format!("unexpected argument {flag}"))?;
        let value = iter.next().ok_or_else(|| format!("{flag} needs a value"))?;
        map.insert(name.to_owned(), value.clone());
    }
    Ok(map)
}

fn need<'a>(map: &'a HashMap<String, String>, name: &str) -> Result<&'a String, String> {
    map.get(name).ok_or_else(|| format!("--{name} is required"))
}

fn execute(args: &[String]) -> Result<bool, String> {
    let command = args.first().ok_or("missing check")?;
    let map = options(&args[1..])?;
    let candidate = Ward::parse(need(&map, "candidate")?)?;
    let jobs = map
        .get("jobs")
        .map_or(Ok(4), |j| j.parse::<usize>().map_err(|e| e.to_string()))?;
    match command.as_str() {
        "fixtures" => {
            let resources = PathBuf::from(need(&map, "resources")?);
            Ok(fixtures::run(
                &candidate,
                &resources,
                map.get("filter").map(String::as_str),
                jobs,
            ))
        }
        "corpora" => Ok(corpora::run(
            &candidate,
            Path::new(need(&map, "archives")?),
            Path::new(need(&map, "reports")?),
            map.get("filter").map(String::as_str),
        )),
        "json" => {
            let reference = Ward::parse(need(&map, "reference")?)?;
            let list = PathBuf::from(need(&map, "projects")?);
            let base = list.parent().unwrap_or(Path::new("."));
            let projects = json::parse_projects(
                &std::fs::read_to_string(&list).map_err(|e| e.to_string())?,
                base,
            )?;
            let intended = match map.get("intended") {
                Some(file) => json::parse_intended(
                    &std::fs::read_to_string(file).map_err(|e| e.to_string())?,
                )?,
                None => Vec::new(),
            };
            json::run(&reference, &candidate, &projects, &intended, jobs)
        }
        other => Err(format!("unknown check {other}")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match execute(&args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            eprintln!("ward-parity: {error}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}
