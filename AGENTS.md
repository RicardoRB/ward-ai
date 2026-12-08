# AGENTS.md

## Architecture

- Ward is one native binary, `ward`, built from the Cargo workspace under `crates/`. Each crate keeps its production modules layer-first: `src/domain/<feature>`, `src/application/<feature>` and `src/infrastructure/<feature>`.
- Crates depend in one direction; a crate may use only the crates before it: `ward-analysis-api`, then `ward-analysis-engine`, then `ward-frontend`, then the language crates (`ward-lang-jvm`, `ward-lang-node`, `ward-lang-python`, `ward-lang-swift`, `ward-lang-rust`, `ward-lang-csharp`), then `ward-cli`. `ward-lang-openapi`, `ward-lang-android` and `ward-native-gates` use only `ward-analysis-api` and `ward-analysis-engine`. Language crates do not depend on each other. `ward-cli` joins them all. The allowed edges are the `ALLOWED` table of `crates/ward-architecture/src/lib.rs`. `ward-parity`, `ward-regex-parity` and `ward-compat` are test tools and ship in no binary.
- Inside a crate the direction is `infrastructure → application → domain`. CLI commands are inbound adapters under `crates/ward-cli/src/infrastructure/cli`; outbound adapters under `infrastructure/<feature>` implement domain and application ports (traits).
- Domain and application code performs no effect: no `std::fs`, `std::process`, `std::net`, `std::env`, and no I/O crate (`ureq`, `rustix`). It reaches files, processes, the network and the environment only through ports. CLI adapters perform no effect either and reach no outbound adapter; they get their services from `crates/ward-cli/src/infrastructure/bootstrap.rs`.
- Every crate's `src/lib.rs` (and `main.rs`) starts with `#![forbid(unsafe_code)]`.
- `crates/ward-architecture` enforces these rules in place of ArchUnit. `tests/layers.rs` checks the crate edges, the layer direction of each module and `forbid(unsafe_code)`. `tests/boundaries.rs` checks that domain and application perform no effect, that no features of one layer form a cycle, that `infrastructure/cli` reaches no outbound adapter, and that toolchain slices do not depend on each other. Both test the workspace and prove the rules reject the violating fixtures under `crates/ward-architecture/fixtures`.
- Toolchain-specific code lives in a toolchain slice: a module named `jvm`, `gradle`, `maven`, `node`, `python`, `swift`, `cargo` or `dotnet` directly under `<layer>/<feature>/`, as a folder or a file (for example `crates/ward-cli/src/infrastructure/project/gradle.rs`, `crates/ward-cli/src/infrastructure/init/jvm/`, `crates/ward-native-gates/src/infrastructure/dependency/cargo/`). Slices do not use each other, in their own feature or another, except that `gradle` and `maven` may use `jvm`. Domain slices are shared vocabulary that any slice may use. Code that every toolchain shares stays in the feature root, such as the directory walk of every project scan in `crates/ward-cli/src/infrastructure/project/walk.rs`.
- No cycles between the top-level features of one layer of a crate (`src/<layer>/<feature>`, tests included). `tests/boundaries.rs` checks this with `check_feature_cycles` and names the layer and the features of a cycle. Put a type shared by two features in the feature that owns it or in a new feature both use.
- Raw-key terminal input uses the `RawTerminal` port (`crates/ward-cli/src/domain/init/terminal.rs`) and its POSIX adapter `PosixRawTerminal`; do not start `stty` or another process from CLI code. Route filesystem checks through application use cases and domain ports.
- `QualityGate` is the extension point of the gates. `GateFactory` (`crates/ward-cli/src/application/gates.rs`) creates a command gate for each check, and a native gate through the `NativeGates` port for the types Ward runs itself. Update the gate definitions and `ward.toml` together when adding a gate.
- `crates/ward-cli/src/infrastructure/bootstrap.rs` wires the object graph by hand through constructor arguments. Keep it explicit; do not add a dependency-injection framework or a service locator.

## Adding a toolchain, language or tool

Ward resolves behavior along three axes. Add modules, match arms and rows; do not branch on `BuildTool` or `Language` outside the owning code. `crates/ward-cli/tests/init_catalog_contract.rs` and the contract tests listed under Testing name a missing piece.

- **Toolchain** (`Toolchain`, from `BuildTool::toolchain` in `crates/ward-cli/src/domain/project.rs`): detect its build files in `crates/ward-cli/src/infrastructure/project/<toolchain>.rs`, joined by `filesystem.rs` and walked through `walk.rs`. Put the gates it offers and its preset gates in `crates/ward-cli/src/application/init/<toolchain>.rs` and add its arms to the `match` on the toolchain in `crates/ward-cli/src/application/init/service.rs`, the CI steps in `ci.rs` and the agent rules in `agent_rules.rs`. Implement `ToolchainSetup` (`crates/ward-cli/src/domain/init/mod.rs`) in `crates/ward-cli/src/infrastructure/init/<toolchain>` and add it to the `setups` of `bootstrap.rs`. Add its doctor checks as an arm of `findings` in `crates/ward-cli/src/application/doctor/toolchains.rs`. `init_catalog_contract.rs` fails when a build tool has neither a setup nor a listed reason why init does not configure it.
- **Language**: add the `Language` constant in `crates/ward-cli/src/domain/project.rs` and detect it from sources, not build files, in `crates/ward-cli/src/infrastructure/project`. Its analysis needs a frontend in `crates/ward-frontend` and a crate `crates/ward-lang-<language>` with its rule files, its rule list `src/application/rule_files.rs` and its `CheckProvider`, joined in `crates/ward-cli/src/infrastructure/analysis/bundled_languages.rs` and `rule_files_bundled.rs`. Offer its analysis gates and preset gate sets from the `application/init/<toolchain>.rs` of each toolchain that builds it.
- **Tool**: add its row (id, display name) to `crates/ward-cli/src/domain/gate_definitions.rs`, and its phase there if it has one. Offer it from `application/init/<toolchain>.rs`. Add its build-file entry for each build tool that needs one: the JVM `catalog` in `crates/ward-cli/src/infrastructure/init/jvm/mod.rs` with `pom.rs` and `gradle.rs` (its `tool_contract_tests` fail on a gate without an entry or an entry without a catalog row), and `crates/ward-cli/src/infrastructure/init/node/catalog.rs` for Node. A gate that Ward runs itself goes into `NATIVE_TYPES` of `gates.rs` and gets a `NativeGates` implementation under `crates/ward-cli/src/infrastructure/analysis`; a gate that reads a tool report reads it there too (`coverage_gates.rs`, `mutation_gates.rs`). Update `ward.toml` and the `website/` gate docs.

## Design patterns

Pick the pattern from the scenario, and copy the existing example rather than inventing a new shape. Use a pattern only when the scenario is there; a single case with no variation needs no pattern.

| Scenario | Pattern | Example in this repo |
|---|---|---|
| Behavior varies by a closed enum (`Toolchain`, `BuildTool`) | Exhaustive `match` in one function | `findings` in `application/doctor/toolchains.rs` |
| Many interchangeable checks chosen by id or config | Trait + factory | `QualityGate` → `GateFactory`, `NativeGates` → `EngineNativeGates` |
| Variants map to injected support objects | Registry (`Vec` of pairs or a map) | `InitService` setups: `Vec<(Toolchain, Box<dyn ToolchainSetup>)>` |
| Declarative checks registered by name | Registry that rejects duplicates | `CheckProvider` → `CheckRegistry` |
| Variants are only data | Table of rows | `gate_definitions.rs` |
| Domain needs I/O or a platform call | Port (trait in `domain` or `application`) + adapter (`infrastructure`) | `RawTerminal` → `PosixRawTerminal`; `ProjectInspection` → `FileSystemProjectInspection`; `CommandExecutor` → `ProcessCommandExecutor` |
| A use case coordinates several ports | Facade (application service) | `CheckService`, `DoctorService`, `InitService` |
| Callers observe progress without knowing the sink | Observer (listener trait) | `CheckProgress`, with the no-op `NoProgress` |
| Immutable data passed between layers | Value object (`struct` deriving `Clone`, `PartialEq`) | `Project`, `Finding` |
| Wiring the object graph | Constructor arguments in one place | `infrastructure/bootstrap.rs` |

Rules for each pattern:

- **Strategy.** Declare the trait in the layer that owns the behavior (`domain` for ports, `application` for use-case seams). Keep it private to its module unless another module needs it. Name the method for what the caller does, with a verb (`check`, `create`).
- **Implementations.** Name them `<Variant><Feature>` (`JvmSetup`, `CoreNativeGates`). Keep them stateless where possible. Keep each private helper in the one implementation that uses it; extract a shared function only when two implementations need the same code.
- **Factory.** A function or a struct with a `create` method over an exhaustive `match`. Avoid a wildcard arm over an enum, so a new variant fails to compile. When the key is a string from configuration, map an unknown or unavailable variant to a gate that reports why (`UnavailableGate`), not to a panic.
- **Registry.** Use a `Vec` of pairs or a map when the values are injected objects. Use a `match` when each variant has its own logic. Use a table of rows when the variants are only data.
- **Port and adapter.** Put the trait in `domain` (or `application` for a use-case seam) with no I/O types leaking into it. The adapter lives in `infrastructure/<feature>` and is created in `bootstrap.rs`. CLI code uses the port and never the adapter, and it does not start processes (see Architecture).
- **Facade.** Keep it thin: it orchestrates ports and domain objects, and holds no parsing or I/O itself.
- **Observer.** Keep listeners optional with a no-op implementation, and do not let a listener change the result of the operation.
- **Value objects.** Use plain structs and enums for data crossing layers. Take owned collections in and return slices or clones; never share mutable state across layers.

Avoid in this codebase:

- Static mutable state (`static mut`, a global `Mutex`, a mutable `thread_local!`) and the Singleton pattern. Create the object in `bootstrap.rs` and pass it through constructors.
- Generic "manager" or "helper" modules that gather unrelated variants. Name the module after the one variant or feature it serves.
- A pattern added for one case. Wait for the second variant, then extract it.

Tests:

- Test each strategy through the caller's public behavior.
- When a registry covers an enum, add a test that every constant maps to an implementation, so a new constant without one fails (`every_build_tool_has_an_init_setup_or_is_listed_as_unsupported`). An exhaustive `match` needs no such test: the compiler checks it.
- Test new behavior behind a port with a fake implementation in the test module, not the real adapter (for example the fake `CommandExecutor` of `crates/ward-cli/src/application/command_gate.rs`).

## Code Style

- Pass dependencies through constructors; do not reach for globals.
- Keep each function's branching small: when a function gains a `match` or several `if`s, move each case into its own function, so the body only dispatches. The `strict` Rust rules flag a function over 100 lines and more than 7 parameters.
- `ward format` formats every language of the repository (Java, Python, TypeScript, JavaScript, Kotlin, Swift, Rust) with the settings of `.editorconfig`; run `ward format` to format and `ward format --check` to verify. `.editorconfig` has no Rust section, so Rust files only get their spacing normalized. `.editorconfig` leaves out `testdata/`, the crates' test fixtures and goldens, and `website/` (its own Astro build).
- `cargo clippy --workspace --all-targets -- -D warnings` is the Rust lint gate; every warning fails it.
- Fix the underlying cause of compiler, clippy and Ward findings. Do not add `#[allow(...)]` or `#[expect(...)]`, suppressions, exclusions, disabled checks or lowered thresholds to make verification pass. Preserve behavior and test coverage when refactoring. If a finding appears to be a false positive or a language limitation, explain it with evidence and request explicit review before introducing a suppression or workaround.
- Commands from `ward.toml` run from the project root as argument vectors, never through a shell.
- When implementing or changing operational behavior, add diagnostics through the `log` crate (`log::debug!`, `log::info!`) at meaningful decision and execution boundaries, as `key=value` events. Diagnostics go to stderr only, shown with `--verbose`. Never log secrets, prompts, configuration or environment contents, raw argument vectors, or captured process output.

## Rule catalog

- False positives: follow `docs/adr/0001-false-positive-policy.md`. Every reported false positive becomes a `passing` fixture case, the near variants of its shape are checked too, a rule change states its differential corpus report (#760), and a rule is never made quieter by suppressions, exclusions, weakened security rules or tool-named options.
- `testdata/catalog/*.toml` holds one `[[rule]]` row per Ward rule concept, split by Checkstyle category or tool and listed in `testdata/catalog/files.txt`. A row gives `ids` for ids that differ from `ward:<language>/<name>`, and its counterpart rule ids per tool, plus the reason of each `not-applicable` language in `not-applicable`. The status per language is not in the row: it lives in `testdata/catalog/status/<language>/<catalog file>.toml`, one sorted line per row (`row-name = "implemented"`, `"not-applicable"`, or `{ status = "planned", issue = "#N" }`), so a Java PR and a Swift PR that flip the same row touch different files. Implemented rows take category and presets from the rule definition. A rule of a replaced tool is in exactly one row, or in `testdata/catalog/upstream/<tool>-out-of-scope.toml` with a reason. A row with `scope = "text"` is a `TEXT` rule that reads the text of any file (the `ward:secrets/*` rules): its status is in `testdata/catalog/status/text/<catalog file>.toml` and its fixtures in `testdata/rules/secrets/<name>/` (`violating.<ext>`, `passing.<ext>`, `expected.txt`; a rule with a path filter needs the extension or name the filter wants, and a path-only rule expects `0:0`).
- `testdata/catalog/upstream/<tool>-<version>.txt` pins each tool's rule ids; the header names the command that generated it. After a tool upgrade regenerate the list; `crates/ward-cli/src/infrastructure/analysis/catalog_contract.rs` then names every new rule to classify.
- Rule definitions are TOML files under `crates/ward-lang-<language>/resources/rules/` (the secret rules under `crates/ward-cli/resources/rules/secrets/`). Each language crate lists its rule files, sorted by resource name, in `crates/ward-lang-<language>/src/application/rule_files.rs`; `crates/ward-cli/src/infrastructure/analysis/rule_files_bundled.rs` re-exports the lists, and `every_list_holds_the_rule_files_of_its_folder` fails when a list and its folder differ. Parallel rule PRs therefore touch different files.
- Implementing a planned rule: add the rule definition, set the row's line in that language's status file to `"implemented"`, and add `testdata/rules/<language>/<rule-name>/{violating.<ext>,expected.txt,passing.<ext>}`. `expected.txt` has one `line:column` per finding. Each language crate's fixture test runs every implemented pair (for example `crates/ward-lang-python/tests/python_fixtures`, `crates/ward-lang-jvm/tests/java_fixtures.rs`); a Java rule that needs types adds a `types.json`.
- `crates/ward-analysis-engine/resources/rule-conflicts.txt` lists the pairs of rules that contradict each other (`first | second | reason`). No preset enables both, and a `ward-rules.toml` selection that holds both is rejected; `crates/ward-cli/tests/preset_contract.rs` reads the file. Add a pair when a report shows one.
- The rule reference under `website/src/content/docs/reference/rules/` and `reference/rules.mdx` is generated and gitignored; never commit it. The website workflow (`.github/workflows/docs.yml`) writes it before Astro builds; locally run `WARD_RULES_REFERENCE_WRITE=1 cargo test -p ward-cli --lib rule_reference`.
- A declarative check (`check = "<name>"` in a rule body) is registered by name in a `CheckProvider`: one per language crate (`JvmCheckProvider`, `PythonCheckProvider`, ...), plus `CoreCheckProvider` and `TaintCheckProvider` in `ward-analysis-engine` for checks that several languages share. Put the check in the crate of its language and add it to that crate's provider. `bundled_languages.rs` joins the providers in a `CheckRegistry`, which fails when two providers register the same name.
- Build policy rules (`ward:build/*`, the `build-policy` check) are not catalog rows: they are `BuildRule` constants in `crates/ward-native-gates/src/domain/build_policy/rule.rs`, checked by `check` in `rules.rs` over the model that one reader per build tool fills (`crates/ward-native-gates/src/infrastructure/build_policy/`: Maven, Gradle, Node, Python, Cargo, .NET). A new rule adds a `BuildRule` constant, a case in `rules.rs`, and fixture folders `testdata/build-policy/<build-tool>/<rule>/{violating,passing}/` (`expected.txt` has `path:line`, `options.txt` has `key=value` lines); `crates/ward-native-gates/tests/build_policy.rs` runs them. The fixtures of the two rules that read the dependency inventory (`dependency-convergence`, `require-upper-bound`) need a real Maven run; they live under `testdata/build-policy/maven-inventory/` and no Rust test runs them yet. The rules accept no `exclude-paths` or ignore list. Update `website/src/content/docs/reference/build-policy-rules.mdx`.

## Security rules

- Ward writes its own security rules (`ward:<language>/<weakness>`, category `security`) so that a project needs no external source scanner. Each rule is one catalog row in `testdata/catalog/security.toml` with `cwe` (ids that are in `testdata/catalog/security/cwe-<version>.txt`) and `sources` (URLs of every public document the rule was written from); `catalog_contract.rs` enforces both.
- **Clean-room rule, non-negotiable.** The Semgrep registry rules are under a license that forbids distribution. Do not open, read, grep or copy any Semgrep rule, nor a file derived from one: any `semgrep-*.toml` rule file (formerly under `crates/ward-lang-jvm/resources/rules` and `crates/ward-lang-node/resources/rules`), any `semgrep-*.toml` taint specification, `testdata/catalog/semgrep.toml`, `testdata/catalog/upstream/semgrep-*.txt`, their fixtures, their parity reports, or their git history (commit 95f9a2691 and earlier). Exclude them from searches (`git grep ... -- ':!*semgrep*'`). Do not read the taint specifications that only those rules use, and give a new specification a new name instead of editing one.
- Allowed inputs: the MITRE CWE entry, OWASP material for ideas and category ids only (it is CC BY-SA, so copy no text or test), and the JDK, Node, Python and framework documentation. Bandit (Apache-2.0), eslint-plugin-security (Apache-2.0) and PMD (BSD-style) may be followed and cited. FindSecBugs (LGPL), SpotBugs tests, the OWASP Benchmark, WebGoat, BenchmarkPython and pygoat must not be used.
- Rust and C# follow the same rule. Only permissive or public-domain inputs are used (Apache-2.0, MIT, BSD, CC0, Unlicense); a tool whose license is source-available, copyleft (GPL, LGPL) or not stated is forbidden. Documentation and specifications are read for ideas and never copied. Advisory data (OSV, RustSec, GitHub Advisory Database) is read at run time and never committed.
  - Allowed for Rust: Clippy and rustfmt (Apache-2.0/MIT), the rustc lint list, the Rust reference and `std` documentation, cargo-deny (Apache-2.0/MIT), cargo-llvm-cov (Apache-2.0/MIT), cargo-mutants (MIT), cargo-semver-checks (Apache-2.0/MIT), cargo-machete (MIT), the RustSec database through OSV (CC0-1.0; its GHSA entries CC-BY-4.0), the grammars-v4 Rust grammar (MIT), MITRE CWE.
  - Allowed for C#: the .NET code-quality analyzers `CAxxxx` (MIT, in dotnet/sdk), the Roslyn code-style rules `IDExxxx` and compiler warnings (MIT), StyleCop.Analyzers (MIT), `dotnet format` and the .NET documentation (MIT), Coverlet (MIT), Stryker.NET (Apache-2.0), Microsoft.DotNet.ApiCompat (MIT), ArchUnitNET (Apache-2.0), the GitHub Advisory Database through OSV, the grammars-v4 `csharp/v8-spec` grammar (MIT), the ECMA-334 specification, MITRE CWE.
  - Forbidden for C#: SonarAnalyzer.CSharp / sonar-dotnet (source-available license), Security Code Scan (LGPL-3.0), and the grammars-v4 `csharp/v7` grammar (its header names EPL-1.0). Forbidden for both languages: any Semgrep rule or derived file, FindSecBugs, the OWASP Benchmark, WebGoat and their ports, and any tool or dataset whose license is not permissive or not stated.
- Fixtures, messages and specification entries are written from scratch in Ward's words and never quote a document. A new rule id must not equal an id of the Semgrep-derived rules or differ from one only by a prefix such as `tainted-`.
- A pull request that adds security rules states that its author followed this rule.

## Quality Gate Rules

Gates and profiles are in `ward.toml`; the Git hooks under `.githooks/` run the `pre-commit` and `pre-push` profiles on the staged or pushed files (`git config core.hooksPath .githooks`).

- `pre-commit`: `format` (`ward format`), `secrets`, `ward-rust` and `cargo-clippy`. `default` runs `format`, `secrets` and `ward-rust`.
- `pre-push` adds `build-policy`, `cargo-test` (`cargo test --workspace`), `rust-coverage`, `license`, `sbom`, `licenses-notice` and `license-drift`.
- `ci` adds `cargo-mutants`, `vulnerabilities` and `dependency-trust`.
- `ward-rust` runs Ward's own rules on the crates (`ward check -C crates`): `crates/ward.toml` runs the `ward` gate with `crates/ward-rules.toml`, which selects the `strict` preset for Rust. It analyses the workspace crates only, because `testdata/` holds fixtures that violate rules on purpose. The root `ward-rules.toml` holds only the build policy rules.
- `cargo-clippy`: `cargo clippy --workspace --all-targets -- -D warnings`.
- Coverage: `rust-coverage` runs `cargo +nightly llvm-cov --workspace --branch` (branch coverage needs nightly) and requires ≥85% line and ≥75% branch coverage; the minimum is in `ward.toml`. Mutation (`cargo-mutants`, `ci`): ≥60%. New code needs tests that assert behavior.
- `cargo-test`, `rust-coverage` and `cargo-mutants` share one list of paths that make them run; keep the three lists identical (`crates/ward-cli/tests/repository_scope.rs`).
- Build policy (`build-policy`, rules in the root `ward-rules.toml`): pin every plugin version, no dynamic versions, a minimum build tool version, no duplicate dependency declarations, and converging dependency versions with upper bounds.
- License (native `license` gate): only the licenses of the `allow` list of `ward.toml` in the runtime scope; adding one needs the owner's approval. `compliance/` holds the committed `ward sbom` and `ward licenses` output; regenerate it with `ward sbom --name ward --scopes runtime -o compliance/sbom.json` and `ward licenses --scopes runtime -o compliance/THIRD-PARTY-LICENSES`. `sbom` and `licenses-notice` write the same files under `target/compliance`, and `license-drift` fails when they differ from `compliance/`.
- secrets (Ward's native check): no secrets, including in tests and fixtures. The secret rules and their fixtures hold fake secrets and are excluded by `exclude-paths` of the `secrets` check in `ward.toml`. The native `vulnerabilities` gate (any vulnerable resolved dependency of `high` severity or more) runs in `ci`. The native `dependency-trust` gate (a declared name the registry of its ecosystem does not know, or a resolved version younger than `minimum-age-days = 2`) runs in `ci` and needs the network.

## Testing

- The toolchain is pinned in `rust-toolchain.toml`. Run every test with `cargo test --workspace`.
- Run one integration test with `cargo test -p <crate> --test <file> <name>`, and a crate's unit tests with `cargo test -p <crate> --lib <name>`.
- Use a fake `CommandExecutor` for process tests. Test names are descriptive `snake_case` sentences.
- The CLI integration tests are under `crates/ward-cli/tests`. Each crate keeps its own fixtures and goldens under `tests/fixtures` and `tests/golden`; the shared test data is under `testdata/`.
- Rule fixtures run in each language crate's fixture tests: `crates/ward-lang-python/tests/python_fixtures`, `crates/ward-lang-jvm/tests/java_fixtures.rs` and `kotlin_fixtures.rs`, `crates/ward-lang-node/tests/node_fixtures.rs`, `crates/ward-lang-swift/tests/swift_fixtures.rs`, `crates/ward-lang-csharp/tests/csharp_fixtures.rs`, `crates/ward-lang-rust/tests/rust_fixtures`, `crates/ward-lang-android/tests/rule_fixtures.rs`, and `crates/ward-lang-openapi/tests/rule_fixtures.rs` with `breaking_fixtures.rs`.
- Contract tests that replaced the Java tests:
  - Rule catalog, status files, security rows and upstream coverage: `crates/ward-cli/src/infrastructure/analysis/catalog_contract.rs`.
  - Presets, rule conflicts and removed rules: `crates/ward-cli/tests/preset_contract.rs`.
  - The JSON schema of `ward-rules.toml`: `crates/ward-cli/tests/rule_schema.rs`; `WARD_RULES_SCHEMA_WRITE=1 cargo test -p ward-cli --test rule_schema` regenerates `website/public/schemas/ward-rules.schema.json`.
  - The rule reference: the `rule_reference` unit tests of `crates/ward-cli/src/infrastructure/analysis/rule_reference.rs`.
  - Unknown types: `crates/ward-lang-jvm/tests/unknown_type_rules.rs`; the violating fixture of every Java `Types` rule that ships `types.json` reports nothing without type facts, so a rule that needs a receiver or argument type must be a `Types` rule, not a text pattern.
  - OpenAPI breaking rules: `crates/ward-lang-openapi/tests/breaking_rules_catalog.rs`. C# analyzer ids: `crates/ward-lang-csharp/tests/analyzer_ids_catalog.rs`. Secret rule data: `crates/ward-native-gates/tests/secret_rule_data.rs`.
  - Very long string literals: `crates/ward-cli/tests/long_literal_rules.rs`, and `crates/ward-lang-swift/tests/swift_fixtures.rs` for Swift.
  - Gates and toolchains of init: `crates/ward-cli/tests/init_catalog_contract.rs`; removed gates, tools and the OpenSpec integration: `crates/ward-cli/tests/removed_gates.rs`.
  - Agent integrations: `crates/ward-cli/tests/agent_integration_contract.rs` and `init_adapter_plan_contract.rs`; learning: `learning_contracts.rs`; agent skills: `agent_skills.rs` (options and versions, not wording).
  - Kotlin architecture tables: `crates/ward-cli/tests/kotlin_architecture.rs`; formatter registry: `formatter_registry_contract.rs`; `ward-architecture.toml` and its schema: `architecture_file.rs`.
  - Compatibility catalogs: `crates/ward-cli/tests/compatibility_catalog.rs`; matrix rows: `matrix_cells.rs`; the repository's own gate scopes: `repository_scope.rs`.
  - Corpus archives: `crates/ward-parity/tests/corpus_archives.rs`. Check registry: `crates/ward-analysis-engine/tests/scenarios/registry.rs`.
  - Architecture boundaries and toolchain slices: `crates/ward-architecture/tests/boundaries.rs` and `layers.rs`.
  - The harness manifest: `compatibility/test/manifest.test.ts` (`bun test test/` in `compatibility/`).
- `ward-parity` compares the binary with the committed fixtures: `cargo build --release -p ward-cli -p ward-parity`, then `target/release/ward-parity fixtures --candidate target/release/ward --resources testdata --intended crates/ward-parity/intended-fixture-differences.txt`. Every intended difference is listed with its reason in `crates/ward-parity/intended-fixture-differences.txt`.
- The corpus tests are skipped unless their variable is set; the sources sit in `target/corpus/out`, filled by `sh testdata/corpus/fetch-corpora.sh testdata/corpus/archives.txt <cache> target/corpus/out`, which checks each archive's sha-256 before unpacking. They compare the per-rule counts with `testdata/benchmark/*-corpus-report.txt`: `WARD_CORPUS_PYTHON=1 cargo test -p ward-lang-python --test python_fixtures` (the `corpus` job of `.github/workflows/rust.yml`), `WARD_CORPUS_JAVA` (`crates/ward-lang-jvm/tests/java_corpus.rs`), `WARD_CORPUS_SWIFT` (`crates/ward-lang-swift/tests/swift_corpus.rs`), `WARD_CORPUS_CSHARP` (`crates/ward-lang-csharp/tests/csharp_fixtures.rs`), and `WARD_CORPUS_GOT` and `WARD_CORPUS_JUICE_SHOP` (`crates/ward-cli/tests/node_corpus.rs`). Clean-room: the corpora are only measured; none of their code or text goes into a rule, fixture or document.
- The compatibility matrices, the native smoke tests and the live Spectral and oasdiff parity runs are ported to Rust (#1082) as the drivers of `crates/ward-compat` (below). The other Java-era drivers (the parity runs of the other tools, corpus labels and differential reports) are not ported; they come back with #1082's siblings. Their data stays in `testdata/`, and `matrix_cells.rs` and `corpus_archives.rs` already check part of it offline:
  - `testdata/*-matrix` (`cells.csv`, `testdata/java-matrix/jdks.csv`, `testdata/swift-matrix/xcodes.csv`, `violations/`, `coverage/`) and the matrix fixtures `testdata/fixtures/*-matrix`.
  - `testdata/parity/`: the committed reports and approximations of the tool parity runs (Gitleaks, the Java tools, Pylint, Spectral, oasdiff, Android Lint, the .NET analyzers, japicmp, vulnerabilities, Clippy and others). A report is written from a real run of the tool; never edit it by hand.
  - `testdata/benchmark/`: per corpus its report, labels, approximations and hand-written cost, plus the Juliet security report; `testdata/corpus/archives.txt` (`group name sha256 url`) and `testdata/corpus/fetch-corpora.sh`.
  - The resolution fixtures `testdata/fixtures/{java,kotlin,node,python,swift}-resolution` and `testdata/fixtures/java-resolution-inferred`.
  - `testdata/fixtures/license-parity`, `testdata/sbom/ValidateSbom.src`, and `testdata/fixtures/dependency-inventory` (also read by the golden tests of `crates/ward-native-gates`).
  - `testdata/repository-rules` (`checkstyle.xml`, `pmd-ruleset.xml`): the provenance of the Java rule presets; the rule files that follow them name them.
- Testcontainers is not configured; do not invent or claim that check.

## Compatibility drivers

`crates/ward-compat` runs a built `ward` binary against real toolchains. Every driver is an integration test that is skipped, and passes, unless the variable that selects what it runs on is set; a selection that matches no row fails. The binary is `WARD_BINARY` (`cargo build --release -p ward-cli` writes `target/release/ward`). Each cell copies its fixture under `testdata/fixtures/<matrix>/`, runs `ward init --preset <preset> --yes`, then `ward check --profile ci --format json` three ways: clean (every gate passes), with only the untested file of `testdata/<matrix>/coverage/` (the coverage gate fails), and with the `testdata/<matrix>/violations/` tree (every gate fails except the exempt ones: `coverage`, `mutation`, `compile` and the tool-specific mutation gates of that matrix). A scenario runs at most one build at a time; each cell deletes its project when it ends.

- Pure logic (CSV rows, cell selection, expected gates, fixture edits, the report reader) is unit-tested offline: `cargo test -p ward-compat --lib`. Each driver file also checks offline that every row names fixture, violation and coverage trees that exist.
- Java: `WARD_MATRIX_JAVA=<jdk> WARD_MATRIX_JAVA_HOME=<home> cargo test -p ward-compat --test java_matrix` (Maven or Gradle on that JDK; `jdks.csv` names the Gradle version).
- Node: `WARD_MATRIX_NODE=<22|22.12|24...> [WARD_MATRIX_FIXTURE=<fixture>] cargo test -p ward-compat --test node_matrix` (the `node` on `PATH` must match).
- Python: `WARD_MATRIX_PYTHON=<3.14...> [WARD_MATRIX_FIXTURE=<fixture>] cargo test -p ward-compat --test python_matrix` (needs `uv`, and `poetry` for Poetry rows).
- Swift: `WARD_MATRIX_SWIFT=<xcode> [WARD_MATRIX_DEVELOPER_DIR=<path>] [WARD_MATRIX_FIXTURE=<fixture>] cargo test -p ward-compat --test swift_matrix` (`DEVELOPER_DIR` defaults to `/Applications/Xcode_<xcode>.app/Contents/Developer`).
- Rust: `WARD_MATRIX_RUST=<stable|1.85> cargo test -p ward-compat --test rust_matrix` (needs rustup with that toolchain, `cargo-llvm-cov` and `cargo-mutants`).
- C#: `WARD_MATRIX_CSHARP=<8|9|10> [WARD_MATRIX_FIXTURE=<fixture>] cargo test -p ward-compat --test csharp_matrix` (the `dotnet` SDK on `PATH` must be that major).
- Native smoke tests: `WARD_SMOKE=1 cargo test -p ward-compat --test native_smoke` (the `init` wizard through a pseudo-terminal, the `ward` gate twice with the second run from the cache, the license gate with `sbom` and `licenses`, `format --check`, write and recheck, and `api-compat`; Unix only).
- Live parity: `WARD_SPECTRAL_DIR=<dir with spectral-cli 6.17.1 and spectral-owasp-ruleset 2.0.1 in node_modules> cargo test -p ward-compat --test live_parity the_binary_gives_the_committed_spectral_parity_report`; `WARD_OASDIFF=<oasdiff 1.37.0> cargo test -p ward-compat --test live_parity the_binary_has_only_the_listed_differences_from_oasdiff`. `WARD_PARITY_RECORDED=1` replays the Spectral messages and oasdiff results recorded in the fixtures instead, with no tool installed. `WARD_PARITY_WRITE=1` rewrites `testdata/parity/spectral-report.txt` from a real Spectral run; never edit it by hand.
- CI: `.github/workflows/rust-compatibility.yml` runs one job per distinct cell group of the CSVs (Python and Node by version and fixture, Swift by Xcode and fixture, Java by JDK, Rust by toolchain, C# by SDK and fixture), the smoke tests on Linux and macOS, and the two parity jobs, all on the binary of `rust-package.yml`; no job needs a JVM to drive Ward.
- A cell that fails reports the gates and their output; a Maven or Gradle download failure is not a cell failure, so rerun it.

## Security

- Treat `ward.toml` as executable trusted code; do not run it on untrusted repositories without isolation.
- Never log secrets or full request/response bodies; use environment variables for credentials.
- Integration files are ownership-marked: preserve conflict handling, rollback, and user-owned files.

## Verification (non-negotiable)

- Do not weaken the rule set: do not remove a rule from `ward-rules.toml` or `crates/ward-rules.toml`, raise a limit in them, lower a minimum in `ward.toml`, or change the reference files under `testdata/repository-rules/`.
- Run `ward check --profile pre-push` before finishing. Gates and profiles are defined in `ward.toml`; `ward check --profile ci` runs every gate.
- `check --format json` must write only JSON to stdout; diagnostics go to stderr.
- CLI changes must update the matching documentation pages under `website/`.
- Changes to `ward init` options or behavior must update the agent skills under `skills/` in the same pull request; `crates/ward-cli/tests/agent_skills.rs` checks options and versions, not wording.
- `cargo build --release -p ward-cli` builds `target/release/ward`.
