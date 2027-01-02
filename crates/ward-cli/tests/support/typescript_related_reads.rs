//! #1431: every bundled TypeScript and JavaScript rule, those of no preset included, runs over the
//! fixtures of the repository with their imports resolved. The engine's verify mode compares each
//! read that a check makes of a related file with what the key of the unit holds, and fails by
//! check, file and item. Here the reads are counted, so that the run is known to have made them.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::ObservedRead;
use ward_analysis_engine::domain::rule::RuleDefinition;
use ward_cli::infrastructure::analysis::bundled_toolkit;
use ward_frontend_node::infrastructure::vue::script_view;

/// Markup sinks whose values come from other files, by the ways the markup check follows an import:
/// a constant, an object, a re-export, an array in a loop, a parameter whose caller is in another
/// file, a JavaScript file with globals of a comment and of a Flow declaration, and a component. The
/// rule fixtures hold no such project, so without these the check reads no tree.
const THROUGH_IMPORTS: [(&str, &str); 7] = [
    ("through-imports/lib.js", "/* global host */\ndeclare var flown: string;\nexport const TITLE = '<b>x</b>';\nexport const NAMES = { a: host, b: flown };\nexport const ITEMS = ['<i>1</i>', '<i>2</i>'];\n"),
    ("through-imports/index.js", "export * from './lib';\n"),
    ("through-imports/page.ts", "import { TITLE, NAMES } from './lib';\n\nexport function show(el: HTMLElement) {\n  el.innerHTML = TITLE;\n  el.outerHTML = NAMES.a;\n  el.innerHTML = NAMES.b;\n}\n"),
    ("through-imports/list.tsx", "import { ITEMS } from './index';\n\nexport function list(el: HTMLElement) {\n  for (const item of ITEMS) el.innerHTML = item;\n}\n"),
    ("through-imports/row.ts", "import { TITLE } from './index';\n\nfunction row(el: HTMLElement, html: string) {\n  el.innerHTML = html;\n}\nrow(document.body, TITLE);\n"),
    ("through-imports/View.vue", "<template><p/></template>\n<script lang=\"ts\">\nimport { TITLE } from './lib';\n\ndocument.body.innerHTML = TITLE;\n</script>\n"),
    ("through-imports/other.ts", "export const other = 1;\n"),
];

fn language_of(path: &Path) -> Option<AnalysisLanguage> {
    match path.extension()?.to_str()? {
        "ts" | "tsx" | "mts" | "cts" | "vue" => Some(AnalysisLanguage::TypeScript),
        "js" | "jsx" | "mjs" | "cjs" => Some(AnalysisLanguage::JavaScript),
        _ => None,
    }
}

/// The TypeScript, JavaScript and Vue sources below `folder`, by their paths from `root`.
fn sources(root: &Path, folder: &Path, units: &mut Vec<SourceUnit>) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    let mut paths: Vec<_> = entries.map(|entry| entry.expect("entry").path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "node_modules") {
                sources(root, &path, units);
            }
            continue;
        }
        let Some(language) = language_of(&path) else { continue };
        let name = path.strip_prefix(root).expect("below the root").to_string_lossy().replace('\\', "/");
        let Ok(text) = fs::read_to_string(&path) else { continue };
        let text = if name.ends_with(".vue") {
            let Some(view) = script_view(&text) else { continue };
            view.text
        } else {
            text
        };
        units.push(SourceUnit::new(name, language, text).expect("unit"));
    }
}

/// The TypeScript and JavaScript fixtures of the rules and the Node projects of the fixtures, as
/// one project at `testdata`, and the files above.
fn units(testdata: &Path) -> Vec<SourceUnit> {
    let mut units = Vec::new();
    for folder in ["rules/typescript", "rules/javascript", "fixtures/node-resolution", "fixtures/node-architecture", "fixtures/node-unused-file", "fixtures/node-matrix", "fixtures/typescript-project", "fixtures/javascript-esm-project", "fixtures/javascript-commonjs-project", "fixtures/turborepo-workspace"] {
        sources(testdata, &testdata.join(folder), &mut units);
    }
    for (path, text) in THROUGH_IMPORTS {
        let view = path.ends_with(".vue").then(|| script_view(text).expect("a script").text);
        units.push(SourceUnit::new(path, language_of(Path::new(path)).expect("a language"), view.unwrap_or_else(|| text.to_owned())).expect("unit"));
    }
    units
}

#[test]
fn every_read_that_the_typescript_and_javascript_rules_make_of_a_related_file_is_in_the_key() {
    let testdata = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("testdata");
    let toolkit = bundled_toolkit();
    let units = units(&testdata);
    let javascript = [AnalysisLanguage::TypeScript, AnalysisLanguage::JavaScript];
    let rules: Vec<RuleDefinition> = toolkit.catalog.iter().filter(|rule| javascript.iter().any(|language| rule.languages().contains(language))).cloned().collect();
    let dependencies = toolkit.dependencies.iter().flat_map(|adapters| adapters.for_project(&testdata, &units)).collect();
    let reads: Arc<Mutex<BTreeMap<&'static str, usize>>> = Arc::default();
    let counted = Arc::clone(&reads);
    let engine = toolkit.engine.clone().with_dependencies(dependencies).watching_related_reads(Arc::new(move |read: &ObservedRead| {
        *counted.lock().expect("reads").entry(read.item).or_default() += 1;
    }));

    // Verify mode fails the run at the first read that no key holds.
    let found = engine.run(&units, &toolkit.frontends, &rules);

    let reads = reads.lock().expect("reads");
    println!("units={} rules={} findings={} reads={reads:?}", units.len(), rules.len(), found.findings().len());
    for item in ["path", "syntax tree", "declared names", "control-flow graphs"] {
        assert!(reads.get(item).is_some_and(|count| *count > 0), "the run read no {item}: {reads:?}");
    }
}
