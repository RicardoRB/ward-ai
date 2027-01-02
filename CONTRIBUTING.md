# Contributing to Ward

Thanks for helping. Ward is in alpha, so bug reports, live harness checks and docs are as useful as
code.

## Ways to help

- **Report a bug or ask for a feature** with the [issue templates](https://github.com/RicardoRB/ward-ai/issues/new/choose).
- **Verify an agent integration** you already use (Cursor, Codex, Gemini CLI, Copilot CLI, and
  others). Issues labeled [`help wanted`](https://github.com/RicardoRB/ward-ai/labels/help%20wanted)
  describe the steps.
- **Improve the docs.** Issues labeled
  [`good first issue`](https://github.com/RicardoRB/ward-ai/labels/good%20first%20issue) are a
  good start and need no Rust.

## Docs changes

The site lives in `website/` (Astro Starlight; pages under `website/src/content/docs/`).
It needs Node 22.

```bash
cd website
npm ci
npm run dev     # preview at http://localhost:4321/ward-ai/
npm run build   # also validates internal links
```

## Code changes

Ward is a Cargo workspace. `rust-toolchain.toml` pins the toolchain (with `rustfmt` and
`llvm-tools-preview`), so with [rustup](https://rustup.rs/) installed the first `cargo` command
installs it.

```bash
cargo build --release -p ward-cli                       # build target/release/ward
cargo test --workspace                                  # run all tests
cargo test -p ward-cli --test agent_skills              # run one test target
ward check --profile pre-commit                         # Ward's rules and the compile check, as CI does
ward format                                             # format the sources
```

The Java and Kotlin type tests (`crates/ward-lang-jvm/tests`) read the class files of a JDK and
fail without one. Ward finds it through `JAVA_HOME`, then the `java` on the `PATH`, then
`/usr/libexec/java_home` on macOS. The committed expectations match Temurin 25.0.5, the JDK that CI
installs, so use that version. Ward itself runs no JVM: at run time it reads the same JDK, when one
is found, only to give the Java and Kotlin rules the types of JDK classes.

Before you open a pull request, run Ward on Ward itself with the binary you built:

```bash
target/release/ward check --profile pre-push
```

### Repository layout

- `crates/ward-cli`: the `ward` binary (commands, `ward init`, gate runner) and its integration
  tests under `crates/ward-cli/tests`.
- `crates/ward-analysis-api`, `crates/ward-analysis-engine`: the analysis contracts and the engine.
- `crates/ward-frontend-core`: what the parsers and formatters of every language share.
- `crates/ward-frontend-node`: the parsers and formatters of TypeScript, JavaScript and Vue
  scripts. `crates/ward-frontend`: those of the other languages.
- `crates/ward-architecture`: the layer test of the workspace itself
  (infrastructure → application → domain).
- `crates/ward-lang-*`: the rules, checks and taint specifications of each language
  (`jvm` for Java and Kotlin, `node`, `python`, `swift`, `csharp`, `rust`, `android`, `openapi`).
- `crates/ward-native-gates`: the native gates (secrets, vulnerabilities, licenses, build policy,
  coverage, API compatibility).
- `crates/ward-parity`, `crates/ward-regex-parity`: harnesses that compare the binary, and its
  regular expressions, with 0.12.x.
- `crates/*/resources`: the data compiled into the binary (rule files, taint specifications,
  bundled schemas, license texts).
- `testdata/`: fixtures, catalogs, parity reports and corpus pins that the tests read.

The repository shares its Git hooks in `.githooks/`: `pre-commit` and `pre-push` run the matching
Ward profile on the files you commit or push, with `WARD_JOBS=auto` unless you set it. They need a
`ward` on your `PATH`. Turn them on once per clone:

```bash
git config core.hooksPath .githooks
```

Read [AGENTS.md](AGENTS.md) first. It covers the package layout, the patterns to copy, and the
static-analysis rules. In short:

- Fix static-analysis findings at the cause. Do not add suppressions, remove a rule from `ward-rules.toml` or raise a limit in it.
- New behavior needs tests that assert it.
- CLI changes update the matching page under `website/`; `ward init` changes also update `skills/`.

## Pull requests

1. Fork, then branch from `main`.
2. Keep each pull request to one change, with a [Conventional Commits](https://www.conventionalcommits.org/)
   title (`fix:`, `feat:`, `docs:` …).
3. Link the issue it closes.
4. Add a line to the changelog for each user-visible change. The entry goes in the section for the
   workspace version in `Cargo.toml` (without `-SNAPSHOT`), in [CHANGELOG.md](CHANGELOG.md). A pull request check fails when that section is missing.

## Releases

Releases are tags on `main` (`vX.Y.Z`). The release workflow publishes the tag's `CHANGELOG.md`
section as the GitHub release notes, followed by the list of merged pull requests. Before tagging:

1. Set the workspace version in `Cargo.toml` to `X.Y.Z` (no `-SNAPSHOT`) and the version in
   `.claude-plugin/plugin.json` to the same value (`crates/ward-cli/tests/agent_skills.rs` checks
   that they match).
2. In `CHANGELOG.md`, rename the section to `## [X.Y.Z] - YYYY-MM-DD`, and add its compare link at the bottom.
3. Tag `vX.Y.Z` on `main`. The release fails before publishing when the tag does not match the
   `Cargo.toml` version or `CHANGELOG.md` has no section for the tag. It publishes the archives
   that `rust-package.yml` builds for every platform, with their checksums.

After it publishes, the workflow writes the new version to the Homebrew tap (`ward-ai-hq/homebrew-tap`)
and the Scoop bucket (`ward-ai-hq/scoop-bucket`) from the templates under `packaging/`. It needs the
secret `WARD_PACKAGES_TOKEN`, a token that can write the contents of those two repositories only; without
it the job warns and does nothing. A failure there leaves the release as it is: fix the cause and run the
failed job again, but only while that release is still the latest one.

By contributing you agree that your work is licensed under the [Apache 2.0 License](LICENSE).
Report vulnerabilities privately through
[GitHub Security Advisories](https://github.com/RicardoRB/ward-ai/security/advisories/new), not in
a public issue.
