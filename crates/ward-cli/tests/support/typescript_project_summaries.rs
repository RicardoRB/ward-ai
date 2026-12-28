//! The TypeScript project rules read one stored summary of each file. A warm run reports what a
//! cold run reports after every edit of a sequence in which the finding of a file changes with an
//! edit of another, and parses only the edited file. Two paths with one text are two summaries,
//! since a `.ts` and a `.tsx` file of one text are read differently.

use crate::edited_project::{Edit, Project};

const CONFIGURATION: &str = "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n\n[checks.ward.paths]\nmatch = [\"**/*.{ts,tsx}\"]\n";
const RULES: &str = "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"typescript.no-deprecated\", \"typescript.knip-exports\", \"typescript.boolean-flag-parameter\"]\n";
const MANIFEST: &str = "{\"name\": \"summaries\", \"main\": \"src/index.ts\"}\n";

const LIBRARY: &str = "/** @deprecated */\nexport const old = 1;\nexport const spare = 2;\nexport function show(loud: boolean) {\n  if (loud) {}\n}\n";
const LIBRARY_KEPT: &str = "export const old = 1;\nexport const spare = 2;\nexport function show(loud: boolean) {\n  if (loud) {}\n}\n";
/// A `.ts` file reads this as a comparison of the asserted `old`; a `.tsx` file as an element that
/// holds the text `old`, which uses nothing.
const VIEW: &str = "import { old } from \"./lib\";\nexport const view = <Box>old</Box>/g;\n";
const INDEX: &str = "import { view } from \"./view\";\nimport { view as pane } from \"./pane\";\nimport { show } from \"./lib\";\nshow(true);\nexport const all = [view, pane];\n";
const INDEX_PASSES_A_VALUE: &str = "import { view } from \"./view\";\nimport { view as pane } from \"./pane\";\nimport { show } from \"./lib\";\nshow(all.length > 1);\nexport const all = [view, pane];\n";
const INDEX_USES_SPARE: &str = "import { view } from \"./view\";\nimport { view as pane } from \"./pane\";\nimport { show, spare } from \"./lib\";\nshow(true);\nexport const all = [view, pane, spare];\n";

const FLAG: &str = "src/lib.ts boolean-flag-parameter";
const UNUSED: &str = "src/lib.ts knip-exports";
const VIEW_OLD: &str = "src/view.ts no-deprecated";
const PANE_OLD: &str = "src/pane.ts no-deprecated";

fn project() -> Project {
    Project::new(&[("ward.toml", CONFIGURATION), ("ward-rules.toml", RULES), ("package.json", MANIFEST), ("src/lib.ts", LIBRARY), ("src/view.ts", VIEW), ("src/pane.tsx", VIEW), ("src/index.ts", INDEX)])
}

/// The file and the rule of each finding, sorted.
fn reported(findings: &[String]) -> Vec<String> {
    let mut all: Vec<String> = findings
        .iter()
        .map(|finding| {
            let finding: serde_json::Value = serde_json::from_str(finding).expect("finding");
            let rule = finding["rule"].as_str().and_then(|id| id.rsplit('/').next()).unwrap_or_default().to_owned();
            format!("{} {rule}", finding["file"].as_str().unwrap_or_default())
        })
        .collect();
    all.sort();
    all
}

/// How many files the project rules parsed in the run that logged `log`; each rule says the same.
fn parsed(log: &str) -> usize {
    let mut counts: Vec<usize> = log
        .lines()
        .filter(|line| line.contains("event=project-summaries "))
        .filter_map(|line| line.split(" parsed=").nth(1)?.split_whitespace().next()?.parse().ok())
        .collect();
    assert_eq!(counts.len(), 3, "one event for each rule: {log}");
    counts.dedup();
    assert_eq!(counts.len(), 1, "the rules share the parses: {log}");
    counts[0]
}

/// Applies `edits`, checks warm and cold, and gives how many files the warm run parsed.
fn step(project: &Project, edits: &[Edit], expected: &[&str], what: &str) -> usize {
    edits.iter().for_each(|edit| project.apply(edit));
    let (found, _, log) = project.run();
    let (cold, _) = project.cold().check();
    assert_eq!(found, cold, "{what}: warm and cold differ");
    assert_eq!(reported(&found), expected, "{what}: {found:?}");
    parsed(&log)
}

#[test]
fn typescript_project_rules_give_a_warm_run_what_a_cold_run_finds() {
    let project = project();
    let all: &[&str] = &[FLAG, UNUSED, VIEW_OLD];
    assert_eq!(step(&project, &[], all, "base: one text, read differently as .ts and as .tsx"), 4);

    let passes = [Edit::Write("src/index.ts", INDEX_PASSES_A_VALUE)];
    assert_eq!(step(&project, &passes, &[UNUSED, VIEW_OLD], "no caller passes a literal"), 1);
    assert_eq!(step(&project, &[Edit::Write("src/index.ts", INDEX_USES_SPARE)], &[FLAG, VIEW_OLD], "the export is used"), 1);
    let back = [Edit::Write("src/index.ts", INDEX), Edit::Prepend("src/index.ts", "// back\n")];
    assert_eq!(step(&project, &back, all, "the caller back"), 1);
    assert_eq!(step(&project, &[Edit::Write("src/lib.ts", LIBRARY_KEPT)], &[FLAG, UNUSED], "the tag removed"), 1);
    let tagged = [Edit::Write("src/lib.ts", LIBRARY), Edit::Prepend("src/lib.ts", "// back\n")];
    assert_eq!(step(&project, &tagged, all, "the tag back"), 1);

    let renamed = [Edit::Rename("src/view.ts", "src/view.tsx")];
    assert_eq!(step(&project, &renamed, &[FLAG, UNUSED], "the view renamed to .tsx"), 1);
    let restored = [Edit::Rename("src/view.tsx", "src/view.ts"), Edit::Prepend("src/view.ts", "// back\n")];
    assert_eq!(step(&project, &restored, all, "the view renamed back"), 1);
    let other = [Edit::Rename("src/pane.tsx", "src/pane.ts")];
    assert_eq!(step(&project, &other, &[FLAG, UNUSED, PANE_OLD, VIEW_OLD], "the pane renamed to .ts"), 1);
}
