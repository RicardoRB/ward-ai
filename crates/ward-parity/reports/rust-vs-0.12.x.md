# Rust binary against Ward 0.12.x: parity run (#1039)

- Date: 2026-12-06
- Commit: `5be13c19c` (origin/0.13.0, "Merge the Rust CI fixes into 0.13.0")
- Reference: `ward-cli/target/ward.jar` built from that commit (`./mvnw -q -DskipTests package`)
- Candidate: `target/release/ward` (`ward 0.13.0-SNAPSHOT`, `cargo build --release -p ward-parity -p ward-cli`)
- Machine: macOS, run locally. Another session ran `ward` at the same time, so the timings are noisy.

## Totals

| Section | Result |
|---|---|
| Fixtures | 6,250 cases from about 2,942 rules run (255 rules skipped); 63 rules mismatch, but only **13 are real Rust gaps**. The other 50 are harness artifacts: the jar gives the same result. |
| JSON | 26 projects: 0 byte-identical, 26 different. In 24 the only differences are two summary strings. **Findings are identical in all 26.** Real differences in 3 projects. |
| Corpora (harness as is) | 0 of 7 match. 1 FAILED (java), 6 DIFFERENT. Four results are wrong because of a harness bug (see below). |
| Corpora (rerun, Rust against the jar on the same tree) | 6 of 6 corpora that ran give **identical per-rule counts for Rust and the jar** (got 55, Juice Shop 85, Python 496, Flask 496, Swift 182, Kotlin 157 rules). Java is pending the hang fix. |

## 1. Fixtures

Command: `ward-parity fixtures --candidate target/release/ward --resources ward-cli/src/test/resources --jobs 4`

Output: `fixtures: 6250 analysed, 63 rule(s) with a mismatch, 255 rule(s) skipped`
(253 skipped because they need `types.json`, which the CLI cannot receive; 2 because they need a real Maven run).

Each mismatch was checked by running the jar on the same project.

### Real Rust gaps (13 rules)

**Android rules missing (9 rules): native analysis, rule loading (#1042/other).** The Rust rule set rejects every
`android.*` id: `ward-rules.toml: [select] include: unknown rule "android.allow-backup"`. The jar accepts them.
This is also why the ward check summary says `2720 rule(s)` against the jar's `2729` in every JSON project.
- `android/allow-backup`, `android/cleartext-transport`, `android/debuggable-application`
- `android/exported-content-provider`, `android/exported-receiver`, `android/exported-service`
- `android/hardcoded-text`, `android/missing-content-description`, `android/unused-resources`

**Build policy for Cargo and .NET (4 rules): native gates (#1055).** Rust detects the project (`RUST/CARGO`,
`CSHARP/DOTNET`) but reports 0 findings. The jar reports the expected ones.
- `build-policy/cargo/duplicate-dependency-declaration`: expected `Cargo.toml:7`, `Cargo.toml:8`; found none
- `build-policy/cargo/no-dynamic-version`: expected `Cargo.toml:7`; found none
- `build-policy/dotnet/duplicate-dependency-declaration`: expected `App.csproj:5`; found none
- `build-policy/dotnet/no-dynamic-version`: expected `App.csproj:4`, `App.csproj:5`; found none

### Harness artifacts (50 rules, the jar gives the same result)

- **`example-*` test rules (33 rules)**: java 13, python 12, javascript 2, typescript 2, kotlin 2, swift 2. They are
  fixtures of test-only rules that no shipped rule set contains. The jar fails the same way: `unknown rule
  "java.example-magic-number"`. The harness should skip them.
- **`knip-*` (12 rules)**: javascript and typescript `knip-binaries`, `knip-catalog`, `knip-catalog-references`,
  `knip-dependencies`, `knip-dev-dependencies`, `knip-optional-peer-dependencies`. The finding is on `package.json`
  of the `project/` folder, but the harness keeps only findings on the unit file (`only_file`). Run by hand, both
  Rust and the jar report `package.json:6:5` for `knip-dependencies`.
- **Swift `Package.swift` (4 rules)**: `swift/explicit-acl`, `swift/explicit-top-level-acl`,
  `swift/explicit-type-interface`, `swift/let-var-whitespace`. The extra finding (`3:1` or `3:5`) is on the
  `Package.swift` that the harness generates. The jar reports it too.
- **`swift/typesafe-array-init` (1 rule)**: expected `11:25` is missing. The jar misses it too (it finds the same 3
  of 4 positions), so the fixture needs something the harness does not give it.

No rule derived from Semgrep shows up among the mismatches.

## 2. JSON (`ward check --format json`)

Command: `ward-parity json --reference "java -jar ward-cli/target/ward.jar" --candidate target/release/ward
--projects crates/ward-parity/projects.txt --intended crates/ward-parity/intended-differences.txt`

The harness reports all 26 projects as DIFFERENT, but it prints only the first differing byte, which is always the
`ward` check summary. So every project was diffed field by field again with the same gates, preset and
normalization (durations at 0, root replaced, line, column and message masked on the broken file).

| Project | Differences after the summaries |
|---|---|
| maven-project, java-matrix-sources, java-matrix-maven, kotlin-gradle-modules, kotlin-basic, typescript-project, javascript-esm, javascript-commonjs, node-architecture, python-uv, python-pip, python-poetry, swift-package, swift-architecture, rust-basic, csharp-basic, android-project, broken-java, broken-kotlin, broken-python, broken-swift, broken-rust, broken-csharp (23) | none: same findings and statuses |
| broken-typescript, broken-javascript | `format` check: the jar gives `EXECUTION_ERROR`, `1 file(s) could not be formatted`, output `broken.ts: input has a syntax error`. Rust gives `PASSED`, `all files formatted`. Rust's formatter accepts or skips a TS/JS file that has a syntax error. |
| turborepo-multi-language | The jar stops with top-level `{"status":"ERROR","error":"Configuration file not found: …/apps/api/ward.toml. Run 'ward init' first."}`. Rust runs all four gates (status `FAILED`) and does not ask for a `ward.toml` in each member. |

Summary differences in all 26 projects:
- `checks[ward].summary`: `2729 rule(s), …` (jar) against `2720 rule(s), …` (Rust). The 9 missing rules are the Android rules.
- `checks[secrets].summary`: the jar gives `222 rule(s), 0 finding(s)`; Rust gives `N file(s) scanned, 0 finding(s)`.

## 3. Corpora

Fetched with `fetch-corpora.sh` into the scratch area. Every hash was checked.

### Harness output as is

`ward-parity corpora --candidate target/release/ward --archives <corpus> --reports ward-cli/src/test/resources/benchmark`

| Corpus | Harness result |
|---|---|
| java | FAILED: `not JSON (EOF …)`. Rust gave no output. |
| kotlin | DIFFERENT, 1 rule: `ward:kotlin/duplicate-code` report 0, candidate 93 |
| swift | DIFFERENT, 1 rule: `ward:swift/duplicate-code` report 0, candidate 83 |
| python | DIFFERENT, 75 rules, every one at candidate 0 |
| flask | DIFFERENT, 112 rules, every one at candidate 0 |
| got | DIFFERENT, 55 rules, every one at candidate 0 |
| juice | DIFFERENT, 19 rules, every one at candidate 0 |

**Harness bug:** `corpora::parse_report` takes project names only from header lines of the form
`# <name> <ref>, archive sha-256 …`. The Python, Flask, got and Juice Shop reports write
`# Archive sha-256 …` with no name. So no archive is unpacked and the candidate analyses an empty folder. Those four
results measure nothing.

### Rerun: report against jar against Rust on the same tree

Every corpus was unpacked by hand (healthchecks, ctfd, got and juice-shop for the four corpora without a name). Each
used the same `ward.toml` and `ward-rules.toml` as the harness, and both programs ran with
`check --gate ward --jobs auto --severity info`.

| Corpus | Rules | Jar against Rust | Report against Rust (the jar agrees with Rust on each line) | Time jar / Rust |
|---|---|---|---|---|
| got | 55 | identical | identical | 22 s / 37 s |
| juice | 85 | identical | `syntax` 0 → 30; `typescript/header-injection` 1 → 0; `typescript/script-injection` 1 → 0; `typescript/template-injection` 1 → 0; `typescript/xss` 3 → 1 | 30 s / 200 s |
| python | 496 | identical | `python/missing-function-docstring` 2524 → 2573 | 38 s / 126 s |
| flask | 496 | identical | `python/missing-function-docstring` 782 → 785; `python/path-injection` 0 → 2; `python/untrusted-redirect` 0 → 2; `python/wrong-import-order` 7 → 6 | 42 s / 151 s |
| swift | 182 | identical | `swift/duplicate-code` 0 → 83 | 30 s / 13 s |
| kotlin | 157 | identical | `kotlin/duplicate-code` 0 → 93 | 24 s / 554 s |
| java | 769 | **pending the hang fix** | not measured. The jar against the report: `java/duplicate-code` 0 → 308, `java/line-length` 17188 → 17187, `java/log-forging` 3 → 5, `java/public-member-in-non-public-type` 9251 → 9250 | 387 s / killed after 66 min |

Every report-against-Rust difference is the same as the report-against-jar difference. The committed reports are
out of date against the 0.12.x jar of this commit (`duplicate-code` now runs in the corpora, and the
Juice Shop syntax and taint counts have changed). These are not differences between Rust and the jar.

Java: the Rust `ward` gate hung on the Java corpus. It ran 66 min at about 8.4 GB RSS and the coordinator stopped it.
This is a known hang that is being fixed. The Java corpus was not run again.

Performance (not a parity criterion): Rust was slower than the jar on 4 of 6 corpora, most of all on Kotlin (23×)
and Juice Shop (7×). Another `ward` process was running at the same time, so treat these as rough figures.

## Harness defects found

1. `corpora::parse_report` gets no project from reports whose header is `# Archive sha-256 …` (python, flask,
   got, juice). Those four results are 0 for every rule.
2. `fixtures`: the `example-*` test-only rules are not skipped (33 false mismatches).
3. `fixtures`: `only_file` drops findings on the files of a `project/` folder (12 false `knip-*` mismatches).
4. `fixtures`: findings on the generated `Package.swift` are not filtered (4 false Swift mismatches).
5. `json`: only the first differing byte is printed. The rule-count summary hides every other difference.
6. The committed corpus reports do not match the jar of this commit (see the rerun table), so the corpora check
   would fail for the jar too.


## Update after the harness fixes (2026-12-06)

The six defects are fixed in `crates/ward-parity` (each has a unit or scenario test):

1. `corpora`: reports with `# Archive sha-256 <hash>.` and no name are mapped to their project through
   `corpus/archives.txt` by hash. Both header forms are read.
2. `fixtures`: rules defined in `rules-examples/*.toml` are skipped (33 rules, listed as "test-only example rule").
3. `fixtures`: `knip-*` fixtures keep findings on the project's `package.json`.
4. `fixtures`: findings on the generated `Package.swift` are dropped.
5. `json`: every differing field is listed with both values, not the first differing byte.
6. Reports: see below. `corpora --reference <jar cmd>` compares Rust with the jar on the same tree.

### Fixtures (Rust binary, `--jobs 3`)

`fixtures: 6180 analysed, 14 rule(s) with a mismatch, 288 rule(s) skipped`. The 14 are the 9 Android rules, the 4
Cargo and .NET build-policy rules, and `swift/typesafe-array-init` (the jar misses the same position, so it is a
fixture the harness cannot feed, not a Rust gap). Nothing else.

### JSON (26 projects)

Every project differs only in: the two summary strings (`ward` rule count 2729 against 2720 from the Android
rules; `secrets` summary text), `broken-typescript` and `broken-javascript` (the formatter does not fail on a syntax
error), and `turborepo-multi-language` (the jar needs a `ward.toml` per member). No finding differs.

### Corpora: the reports were not out of date

Regenerating through the jar's own smoke tests (`-Dward.benchmark.write=true`) left every report unchanged except
Java, which gained a line for the new rule `ward:java/inverted-length-guard` (0 findings). The numbers in the
"Harness defects" section above (`duplicate-code`, Juice Shop `syntax`, Python 2573, Java `log-forging` 5) are not
differences from the jar's smoke tests. They come from the CLI.

The CLI and the engine-API smoke tests differ by design: the CLI resolves across files, the smoke tests do not.
Example: on healthchecks the CLI reports 2573 `python/missing-function-docstring`, the smoke test 2524; the 49 extra
are in `hc/integrations/*/transport.py`. Comparing the Rust CLI with the committed reports therefore cannot reach
zero. The reference to use is the jar CLI on the same tree: `ward-parity corpora --reference "java -jar
ward-cli/target/ward.jar" ...`.

Rust CLI against jar CLI, same tree, same rules: got, Juice Shop, Python, Flask, Swift and Kotlin all
**identical** per rule. Java (jar CLI on the same tree, Rust finished in under the 2400 s limit): **2 rules differ**, nothing else:
`java/line-length` jar CLI 17187, Rust 17188; `java/public-member-in-non-public-type` jar CLI 9250, Rust 9251.

The two Java rules that are off by one stay as the jar's smoke test reports them (`line-length` 17188,
`public-member-in-non-public-type` 9251), which is what Rust gives; the jar CLI gives one less on each. The report
lines change if the other session decides the jar is wrong.

### The candidate job

`.github/workflows/parity.yml` runs the candidate job only if `vars.PARITY_CANDIDATE` is set. It needs two
repository variables: `PARITY_CANDIDATE_BUILD` (the build command, for example `cargo build --release -p ward-cli`)
and `PARITY_CANDIDATE` (the binary relative to the repository root, `target/release/ward`). The job now passes
`--reference` to `corpora` (the jar CLI), so the corpus step compares Rust with the jar. Until the real gaps above are closed, it fails.
