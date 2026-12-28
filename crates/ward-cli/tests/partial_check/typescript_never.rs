//! #1406: the check after an edit of a TypeScript file that calls a never-returning function of
//! another file, or declares one, analyses that file alone and reports for it what the full check
//! reports.

use crate::edited_project::Edit;
use crate::project::{check, project, step};

const FAIL: &str = "export function fail(message: string): never {\n  throw new Error(message);\n}\n";
const FAIL_PLAIN: &str = "export function fail(message: string) {\n  throw new Error(message);\n}\n";
/// The line after `fail` is unreachable when `fail` never returns.
const PICK: &str = "import { fail } from \"./fail\";\n\nexport function pick(kind: string): number {\n  fail(kind);\n  return 1;\n}\n";

#[test]
fn the_check_after_an_edit_reads_the_stored_never_returning_functions_of_the_other_typescript_files() {
    let project = project("**/*.ts", "preset = \"none\"\ninclude = [\"typescript.no-unreachable\"]", "", &[("fail.ts", FAIL_PLAIN), ("pick.ts", PICK)]);
    assert_eq!(check(&project, &[]).findings, Vec::<serde_json::Value>::new());

    // The file that calls the function, after its declarer changed without a check of its own.
    let (user, _) = step(&project, &[Edit::Write("fail.ts", FAIL), Edit::Prepend("pick.ts", "// a note\n")], &["pick.ts"], "the user of a function");
    assert_eq!((user.analysed, user.findings.len()), (1, 1), "{user:?}");

    let (declarer, full) = step(&project, &[Edit::Prepend("fail.ts", "// annotated\n")], &["fail.ts"], "the declarer of a function");
    assert_eq!((declarer.analysed, declarer.findings.len(), full.findings.len()), (1, 0, 1), "{declarer:?}");

    let (user, _) = step(&project, &[Edit::Write("fail.ts", FAIL_PLAIN), Edit::Prepend("pick.ts", "// again\n")], &["pick.ts"], "the user after the return type is removed");
    assert_eq!((user.analysed, user.findings.len()), (1, 0), "{user:?}");
}
