//! `ward-parity`: does a Ward program behave like the 0.12.x jar? (#1039)
#![forbid(unsafe_code)]

mod corpora;
mod findings;
mod fixture_project;
mod fixtures;
mod json;
mod run;

use run::{Ward, say};
use std::collections::HashMap;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

/// How many projects run at once when `--jobs` is not given.
const DEFAULT_JOBS: usize = 4;

const USAGE: &str = "usage: ward-parity <fixtures|corpora|json|findings> [options]
  --candidate <cmd>     program under test, e.g. 'target/release/ward' (required)
  --reference <cmd>     the 0.12.x jar, e.g. 'java -jar ward-cli/target/ward.jar' (json; corpora: compare with it instead of the reports)
  --resources <dir>     fixtures: testdata
  --filter <text>       fixtures: only rules containing text; corpora: only this corpus key
  --archives <dir>      corpora: output directory of corpus/fetch-corpora.sh
  --reports <dir>       corpora: the committed benchmark directory
  --projects <file>     json: the pinned project list
  --intended <file>     json, fixtures: the list of intended differences
  --jobs <n>            parallel analyses (default 4)

findings compares the --reference binary with the --candidate binary, every rule of one language on:
  --language <name>     java, kotlin, typescript, javascript, python, swift, rust, csharp, android,
                        openapi, secrets or build
  --part <k/n>          compare only the k-th of n equal parts of the language's rules
  --source <dir>        the directory whose testdata/ and crates/ both analyse
  --repo <dir>          the Git checkout of the change, whose testdata/findings/ files count
  --base <rev>          the revision the change is compared with";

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

fn dispatch(args: &[String], out: &mut dyn Write) -> Result<bool, String> {
    let command = args.first().ok_or("missing check")?;
    let map = options(&args[1..])?;
    let candidate = Ward::parse(need(&map, "candidate")?)?;
    let jobs = map
        .get("jobs")
        .map_or(Ok(DEFAULT_JOBS), |j| j.parse::<usize>().map_err(|e| e.to_string()))?;
    let filter = map.get("filter").map(String::as_str);
    match command.as_str() {
        "fixtures" => {
            let resources = Path::new(need(&map, "resources")?);
            let intended = match map.get("intended") {
                Some(file) => json::load_intended(Path::new(file))?,
                None => Vec::new(),
            };
            Ok(fixtures::run(&candidate, resources, filter, &intended, jobs, out))
        }
        "corpora" => Ok(corpora::run(
            &candidate,
            map.get("reference")
                .map(|r| Ward::parse(r))
                .transpose()?
                .as_ref(),
            Path::new(need(&map, "archives")?),
            Path::new(need(&map, "reports")?),
            filter,
            out,
        )),
        "findings" => findings::run(&map, out),
        "json" => {
            let reference = Ward::parse(need(&map, "reference")?)?;
            let projects = json::load_projects(Path::new(need(&map, "projects")?))?;
            let intended = match map.get("intended") {
                Some(file) => json::load_intended(Path::new(file))?,
                None => Vec::new(),
            };
            json::run(&reference, &candidate, &projects, &intended, jobs, out)
        }
        other => Err(format!("unknown check {other}")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match dispatch(&args, &mut io::stdout().lock()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            say!(io::stderr(), "ward-parity: {error}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    fn failure(list: &[&str]) -> String {
        dispatch(&args(list), &mut Vec::new()).unwrap_err()
    }

    #[test]
    fn usage_errors_name_the_problem() {
        assert!(failure(&[]).contains("missing check"));
        assert!(failure(&["json"]).contains("--candidate is required"));
        assert!(failure(&["json", "candidate"]).contains("unexpected argument"));
        assert!(failure(&["json", "--candidate"]).contains("needs a value"));
        assert!(failure(&["bogus", "--candidate", "x"]).contains("unknown check bogus"));
        assert!(failure(&["json", "--candidate", "x", "--jobs", "many"]).contains("invalid digit"));
        assert!(failure(&["json", "--candidate", "x"]).contains("--reference is required"));
        assert!(failure(&["fixtures", "--candidate", "x"]).contains("--resources is required"));
    }

    #[test]
    fn a_missing_list_file_is_an_error() {
        let error = failure(&[
            "json",
            "--candidate",
            "x",
            "--reference",
            "y",
            "--projects",
            "/no/such.txt",
        ]);
        assert!(error.contains("/no/such.txt"));
    }
}
