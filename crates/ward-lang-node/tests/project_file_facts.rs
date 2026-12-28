//! The stored summary of one TypeScript file for the project checks: its text reads back as it was,
//! a cut or altered text is refused, and the forms whose reading is easy to get wrong.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_lang_node::domain::checks::project::facts::FileFacts;
use ward_frontend::infrastructure::typescript::TypeScriptFrontend;

fn read(source: &str) -> FileFacts {
    let unit = SourceUnit::new("a.ts", AnalysisLanguage::TypeScript, source).expect("unit");
    let result = TypeScriptFrontend.parse(&unit);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    FileFacts::read(&result.tree)
}

/// A file that fills every field.
const EVERY_FIELD: &str = r#"import d, { a, "a name" as b, old } from "./m";
import * as ns from "./ns";
import type { T } from "./t";
import { exec } from "child_process";
exec("tool --all");
export * from "./star";
export { a as passed } from "./m";
export { b };
export enum Kind { A, B }
export namespace Space { export const one = 1; }
/** @deprecated */
export function gone() {}
export function flag(loud: boolean) { if (loud) {} }
exports.common = require("./c");
const late = import(`./lazy/${a}.ts`);
const code = `import x from "@scope/pkg"`;
process.env.NAME; ns.member; ns[a]; old(); gone(); a(true); flag(false); Kind.A;
function shadow(d) { d(); }
"a string that is far too long to be a word of any kind, so only its digest is kept here";
"#;

#[test]
fn a_summary_of_every_field_reads_back_from_its_text() {
    let facts = read(EVERY_FIELD);
    assert!(!facts.modules.specifiers.is_empty() && !facts.modules.kinds.is_empty() && !facts.modules.common_js.is_empty());
    assert!(!facts.shadowed.is_empty() && !facts.words.digests.is_empty() && !facts.templates.is_empty());
    assert!(!facts.env_reads.is_empty() && !facts.generated.is_empty() && !facts.members.is_empty() && !facts.usage.is_empty());
    assert!(!facts.uses.is_empty() && !facts.flags.is_empty() && !facts.calls.is_empty() && !facts.passed.stars.is_empty());
    assert!(!facts.aliases.is_empty() && !facts.tags.is_empty() && !facts.started.is_empty() && facts.opaque);
    let text = facts.encode();
    assert_eq!(format!("{:?}", FileFacts::decode(&text).expect("decode")), format!("{facts:?}"));
}

#[test]
fn a_text_that_is_cut_extended_or_of_another_format_is_no_summary() {
    let text = read(EVERY_FIELD).encode();
    for cut in (0..text.len()).filter(|cut| text.is_char_boundary(*cut)) {
        assert!(FileFacts::decode(&text[..cut]).is_none(), "cut at {cut}");
    }
    assert!(FileFacts::decode(&format!("{text}0;")).is_none());
    assert!(FileFacts::decode(&text.replacen("2;", "1;", 1)).is_none());
}

#[test]
fn a_file_writes_its_words_and_strings_whatever_their_length() {
    let long = "x".repeat(200);
    let facts = read(&format!("export const own = \"{long}\"; const q = \"two words\"; export type K = T extends (infer U)[] ? U : never;"));
    for written in ["own", "q", "infer", "type", "two words", long.as_str(), "="] {
        assert!(facts.writes(written), "{written}");
    }
    assert!(!facts.words.texts.iter().any(|text| text.len() > 64 || text.contains(' ')));
    assert!(!facts.writes("other") && !facts.writes("two") && !facts.writes(&"y".repeat(200)));
}

#[test]
fn a_name_that_the_file_declares_again_is_not_followed_to_its_import() {
    let facts = read("import { f, g } from \"./m\";\nfunction run(g) { g(true); }\nf(true);\n");
    assert_eq!(facts.shadowed.iter().collect::<Vec<_>>(), ["g"]);
    assert_eq!(facts.calls.keys().filter_map(|callee| callee.receiver.as_deref()).collect::<Vec<_>>(), ["f"]);
}

#[test]
fn a_literal_counts_up_to_the_first_spread() {
    let facts = read("import { f } from \"./m\";\nf(true, ...rest, false);\nf(1, false);\n");
    let positions: Vec<usize> = facts.calls.values().flatten().copied().collect();
    assert_eq!(positions, [0, 1]);
}

#[test]
fn only_a_reference_followed_by_a_member_is_kept_of_a_namespace_import() {
    let facts = read("import * as ns from \"./m\";\nimport { a } from \"./m\";\nns.one; ns; a; a.two;\n");
    let members = |name: &str| facts.uses[name].references.iter().map(|r| r.member.as_ref().map(|m| m.name.as_str())).collect::<Vec<_>>();
    assert_eq!(members("ns"), [Some("one")]);
    assert_eq!(members("a"), [None, Some("two")]);
}

fn started(source: &str) -> Vec<String> {
    read(source).started.into_iter().collect()
}

#[test]
fn the_commands_of_every_imported_way_to_start_a_process_are_read() {
    let source = r#"
import { spawn, execSync as run, execFile } from "node:child_process";
import * as cp from "child_process";
import cross from "cross-spawn";
import { execa, $ } from "execa";
import { promisify } from "util";
const { exec } = require("child_process");
const other = require("child_process");
const later = promisify(execFile);
spawn("one", ["ignored"]);
run(`two --flag ${1}`);
later("three");
cp.spawnSync("npx", ["four", "--x"]);
cross.sync("five");
cross("six");
execa("seven");
await $`eight ${1}`;
exec("nine && ten");
other.execFileSync("./node_modules/.bin/eleven");
require("child_process").fork("twelve");
require("child_process").execSync("thirteen");
"#;
    let found = started(source);
    for command in ["one", "two", "three", "npx", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "thirteen"] {
        assert!(found.iter().any(|word| word == command), "{command} in {found:?}");
    }
    assert!(!found.iter().any(|word| word == "ignored" || word == "twelve"), "{found:?}");
}

#[test]
fn a_call_that_no_process_module_binds_starts_nothing() {
    let source = r#"
import { spawn, exec } from "./runner";
import { spawnSync } from "node:child_process";
spawn("one");
exec("two");
pattern.exec("three");
const name = "four";
spawnSync(name);
"#;
    assert!(started(source).is_empty());
    assert!(started("const spawn = (c) => c; spawn(\"five\");").is_empty());
}
