# Brief: issues #1386 of RicardoRB/ward-ai (epic #1376)

Part 2 (class rules) has a never compiled start: `class_name` in `crates/ward-lang-python/src/domain/checks/shapes.rs` reads only the head of a class. Check it (decorators, type parameters, comments), look for the same cost elsewhere in those rules (`members`, `class_assignments`, the text of a class inside a loop over nodes) and finish it. Findings must not change.
Part 1: the stages "project index", "project index: Python" and "project index: CSharp" are in the `event=stage_timing` lines of `ward check --verbose`. Find WHY a warm run spends its time there by profiling, not by guessing: a quadratic step, parsing every file again, or work a cache could hold. An algorithmic fix that helps cold and warm runs is better than a new cache. A cache key must cover everything the index reads (see `FileSurface` and `project_digest` in AGENTS.md), and `crates/ward-cli/tests/incremental_cache.rs` must cover it: equal warm and cold findings after changing, adding, renaming and deleting a file. A wrong cache is worse than a slow run.
Measure on a synthetic project outside the checkout (`gen-synthetic-project.py` is a start; about 3,000 Python files with packages, imports, bases and one 5,000-line class, and about 2,000 C# files). Give times and memory before and after, cold and warm, at least twice each with nothing else running; build the "before" binary from the commit the branch was cut from. The orchestrator measures the real projects.

## Start

You are on branch `w1376-index`, cut from the tip of `0.14.0` (never work on main). Its last commit is a WIP commit with unfinished, unreviewed work and this folder. Copy `w1376-probes/` out of the repository, run `git reset --soft HEAD~1`, and remove the folder from the index and the tree: it must be in no final commit. Review the unfinished code critically, then finish it.

Implement through Sonnet subagents (Agent tool, model "sonnet") and review their work yourself. Read `AGENTS.md`, `docs/adr/0001-false-positive-policy.md` and the issues first.

## Rules

- Clean-room: never open, read, grep or copy a Semgrep rule or a file derived from one; add `':!*semgrep*'` to every `git grep` and `--exclude='*semgrep*'` to every grep; never glob `testdata/catalog/*.toml`. Do not open SpotBugs or FindSecBugs.
- Never name another repository or project (nor its paths or classes) in code, fixtures, commits or comments. Fixtures are written from scratch; the probes here were.
- No suppressions, `#[allow]`, `#[expect]`, exclusions, lowered limits or weakened rules. A false positive becomes a `passing` fixture and a rule fix; true cases must still be reported. Check near variants. Rules match the syntax tree, not text. Clippy is no longer a gate. Smallest complete change; small functions.
- Refresh a golden only after looking at its difference. After extending a Rust fixture, refresh `crates/ward-frontend/tests/golden/format-rust` and `crates/ward-lang-rust/tests/parity-digests.txt` (`WARD_RUST_DUMP=write cargo test -p ward-lang-rust --test rust_parity_dump`). Format with `ward format` (a built binary).
- Run the tests of the crates you change (`cargo test -p <crate> --no-fail-fast`), not the full workspace, pre-push or corpora: the orchestrator does.
- Then run the built binary on the probes: `ward check --format json --max-findings=0 </dev/null`.
- Add one line per user-visible fix to `CHANGELOG.md` under `## [0.14.0] - Unreleased`.
- One commit per issue, message ending `(#<issue>)`, with `git -c core.hooksPath=/dev/null commit`; no Co-Authored-By, no "Generated with" line, no session link. Push with `git push --no-verify --force-with-lease origin HEAD:w1376-index` (this branch only). Open no pull request; do not comment on or close issues.

## Done

The branch is pushed with one clean commit per issue, without the WIP commit or this folder. Final message: per issue, the commit, each scenario done or NOT done and why, test counts, what the binary printed for the probes, and doubts. An issue with an open scenario is not done.
