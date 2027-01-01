<div align="center">

# Ward

**The quality gate for AI coding agents.**
Ward checks every change your coding agent makes (lint, format, tests, coverage, architecture,
secrets and vulnerable dependencies) and hands each failure back so the agent fixes it.
One binary, one `ward.toml`, for every language.

[![Release](https://img.shields.io/github/v/release/RicardoRB/ward-ai?sort=semver&label=release)](https://github.com/RicardoRB/ward-ai/releases)
[![Build](https://github.com/RicardoRB/ward-ai/actions/workflows/release.yml/badge.svg)](https://github.com/RicardoRB/ward-ai/actions/workflows/release.yml)
[![Docs](https://github.com/RicardoRB/ward-ai/actions/workflows/docs.yml/badge.svg)](https://ricardorb.github.io/ward-ai/)
[![Coverage](https://img.shields.io/badge/coverage-%E2%89%A585%25%20enforced-brightgreen)](#development)
![Rust](https://img.shields.io/badge/built%20with-Rust-orange)
[![License](https://img.shields.io/badge/license-Apache%202.0-blue)](LICENSE)

[Documentation](https://ricardorb.github.io/ward-ai/) ·
[Quick start](#quick-start) ·
[How it works](#how-it-works) ·
[Report a bug](https://github.com/RicardoRB/ward-ai/issues)

<img src="website/public/ward-layers.svg" alt="Four nested shields around your code: Edit, Commit, Push, and CI. Faster checks sit close to the code, stricter ones further out." width="720">

</div>

> [!NOTE]
> **Ward is in alpha.** Today it supports **Java projects built with Maven or Gradle**,
> **TypeScript and JavaScript projects** built with npm, pnpm, Yarn, or Bun (including Turborepo
> workspaces), **Python projects** managed with uv, Poetry, or pip, **Swift projects** built
> with SwiftPM or Xcode on macOS (Xcode 26 or newer), **Rust projects** built with Cargo,
> **C# projects** built with the .NET SDK, and **Kotlin and Java Android projects** built
> with Gradle and the Android Gradle Plugin. Support for more languages is planned. The CLI
> and configuration may change before `1.0`.

| Language | Build tools | Frameworks |
|---|---|---|
| Java / Kotlin | Maven, Gradle | Any. Spring Boot, Quarkus, Micronaut, Helidon, Dropwizard, Javalin, and Ktor are labeled when detected |
| Kotlin / Java for Android | Gradle with the Android Gradle Plugin | Android app and library modules |
| TypeScript | npm, pnpm, Yarn, Bun | Vue, Svelte, Astro, Angular (others are checked with the same gates) |
| JavaScript | npm, pnpm, Yarn, Bun | Same as TypeScript |
| Python 3.11–3.14 | uv, Poetry, pip | Django, FastAPI, Flask |
| Swift | SwiftPM, Xcode | Any |
| Rust (1.85 or newer, editions 2021 and 2024) | Cargo (crates and workspaces) | Any |
| C# | .NET SDK 8–10 | Any |

<div align="center">
  <a href="https://youtu.be/ETuomU8HxXw">
    <img src="https://img.youtube.com/vi/ETuomU8HxXw/maxresdefault.jpg" alt="Watch the 90-second explanation of Ward on YouTube" width="720">
  </a>
  <br>
  <sub>Ward in 90 seconds (<a href="https://youtu.be/ETuomU8HxXw">watch on YouTube</a>)</sub>
</div>

## Why Ward?

AI coding agents write code faster than anyone can review it. To keep quality up, you end up
repeating the same rules in every prompt: run the tests, keep methods short, don't add
dependencies, don't break the architecture. That guidance costs tokens and time, and the agent still
forgets.

Ward moves those rules out of your prompts and into your project:

- **The rules live in the repository.** `ward.toml` lists the checks (tests, coverage,
  Ward's own lint, format, architecture and security rules, or any command).
- **Most checks need no tool.** Lint, format, architecture, secrets, vulnerable dependencies,
  licenses, build policy, API compatibility and OpenAPI rules run inside Ward, so there is nothing
  extra to install or keep in step.
- **Every agent gets the same feedback.** After each edit, Ward runs the fast checks and hands the
  exact failure back to the agent, which fixes it on its own.
- **Stricter checks run later, automatically.** Commit, push, and CI each add more checks, so
  nothing the agent missed reaches production.

You spend less time guiding the agent and fewer tokens on corrections, because the project itself
tells the agent what "good" means.

## How it works

<p align="center">
  <img src="website/public/ward-layers.svg" alt="Four nested shields around your code: Edit, Commit, Push, and CI. Faster checks sit close to the code, stricter ones further out." width="880">
</p>

Ward checks your code in four layers. Each layer is a **profile** in `ward.toml`. Inner
layers are fast so they can run constantly; outer layers are stricter.

| Layer | Profile | When it runs | What it's for |
|---|---|---|---|
| **1. Edit** | `default` | After every agent edit, on the edited files | Seconds-fast feedback the agent fixes right away |
| **2. Commit** | `pre-commit` | Git `pre-commit` hook | Re-checks the whole project, in case the agent missed something |
| **3. Push** | `pre-push` | Git `pre-push` hook | Adds compile, tests, coverage, and slower analysis before code leaves your machine |
| **4. CI** | `ci` | Your CI pipeline | Every quality and security gate before production |

Each layer includes the checks of the layers inside it. `ward init` generates this layout for you;
move a check between layers by editing its `profiles` list. Read the
[four quality layers guide](https://ricardorb.github.io/ward-ai/getting-started/how-it-works/).

## Quick start

**Using a coding agent?** Paste this prompt into Claude Code, Codex, Cursor, OpenCode, or any other
agent, and it installs Ward and sets it up with you:

```text
Set up Ward (https://github.com/RicardoRB/ward-ai) quality gates in this project.

1. Run `ward --version`. If Ward is missing, ask me first, then install it:
   - Linux, macOS, or Git Bash: curl -fsSL https://raw.githubusercontent.com/RicardoRB/ward-ai/main/install.sh | sh
   - Windows PowerShell: irm https://raw.githubusercontent.com/RicardoRB/ward-ai/main/install.ps1 | iex
2. Read https://raw.githubusercontent.com/RicardoRB/ward-ai/main/skills/ward-init/SKILL.md and follow it
   step by step. Fetch the reference files it links from the same folder.
3. Ask me before changing any file. When setup is done, run `ward check` and show me the result.
```

Or set it up yourself:

**1. Install** on Linux, macOS, or Git Bash (see [installation](https://ricardorb.github.io/ward-ai/getting-started/installation/) for options):

```bash
curl -fsSL https://raw.githubusercontent.com/RicardoRB/ward-ai/main/install.sh | sh
```

On Windows, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/RicardoRB/ward-ai/main/install.ps1 | iex
```

Or with a [package manager](https://ricardorb.github.io/ward-ai/getting-started/installation/#package-managers).
Homebrew, on macOS or Linux:

```bash
brew install ward-ai-hq/tap/ward
```

Scoop, on Windows:

```powershell
scoop bucket add ward https://github.com/ward-ai-hq/scoop-bucket
scoop install ward
```

Debian, Ubuntu, Fedora and RHEL have a signed [`apt` or `dnf` repository](https://ricardorb.github.io/ward-ai/getting-started/installation/#debian-and-ubuntu-apt).

**2. Set up your project.** The wizard asks for a preset, the checks, your coding agent, and the Git
hooks:

```bash
cd your-project
ward init
```

Or in one line, for Claude Code with the `standard` preset:

```bash
ward init --preset standard --integration claude-code --quality-hooks
```

**3. Run the checks** yourself, or just let your agent work:

```bash
ward check                     # layer 1: fast checks
ward format                    # format the sources in Ward style
ward check --profile pre-push  # layer 3: stricter checks
```

Something not working? Run `ward doctor`.

## Let your agent set it up

You don't need to learn every tool's configuration. Ward ships three
[agent skills](https://ricardorb.github.io/ward-ai/integrations/agent-skills/) that set it up
*with* you. They inspect the project, explain each choice, and change files only after you approve.

| Skill | What it does | Try asking |
|---|---|---|
| `ward-init` | Chooses the preset, checks, architecture style, agent integration, and Git hooks for this project, then previews the changes with `ward init --dry-run` | *"Set up Ward quality gates in this project"* |
| `ward-tune` | Fits Ward rules, coverage, and mutation testing rules to your real code. It never weakens a rule without your approval and never adds suppressions | *"Tune the Ward rules to this codebase"* |
| `ward-fix` | Fixes the code so failing gates pass, rule by rule, re-running each gate to prove the fix. It never changes rules or adds suppressions | *"Fix the Ward findings"* |

```text
/plugin marketplace add RicardoRB/ward-ai    # Claude Code
/plugin install ward@ward-ai
```

```bash
npx skills add RicardoRB/ward-ai --skill ward-init ward-tune ward-fix   # other agents
```

## Share with your team

Commit the setup and everyone works with the same rules, whatever agent they use:

- `ward.toml`: the checks and which layer runs each one.
- `ward-rules.toml` and `ward-architecture.toml`: the rules Ward applies and your architecture
  rules.
- The agent hooks that `ward init` or `ward integrate` generated, such as `.claude/` or
  `.opencode/`.
- `AGENTS.md` (optional, `ward init --agent-rules`): the rules written for agents to read.

Git doesn't share the commit and push hooks through the repository: they live in `.git/hooks/` on
each machine. A one-step setup for teammates is on the [roadmap](#project-status).

In CI, run the outermost layer. The [CI/CD guide](https://ricardorb.github.io/ward-ai/guides/ci-cd/)
has ready-to-copy examples for GitHub Actions, GitLab CI, Jenkins, and more:

```bash
ward check --profile ci --format json > ward-report.json
```

## What it checks

| Category | Tools |
|---|---|
| Build and tests | Compiler, JUnit, a coverage minimum that Ward reads from the JaCoCo or lcov report, PIT mutation testing |
| Code quality | Ward rules (lint), `ward format`, the CRAP gate (functions that are both complex and untested), duplicate code detection |
| Architecture | Ward's layer boundaries (Layered, Hexagonal, or Clean), slice cycles and feature independence, your own dependency, naming and location rules in `ward-architecture.toml`, native `no-field-di` and `no-standard-streams` rules (`strict`), native build policy rules (`build-policy`, on Maven including dependency convergence and upper bounds) |
| Security | Ward secret detection, Ward security rules for Java, Kotlin, TypeScript, JavaScript, Python, Swift, Rust and C# (injection, cryptography, cookies and more) and native vulnerability matching against OSV advisories |
| Compliance | Native license check for every toolchain, `ward sbom` (CycloneDX) and `ward licenses`, native API compatibility for Java, Kotlin, Rust and C# |
| REST API contract | Ward's OpenAPI lint rules and breaking-change rules for OpenAPI 3.0 and 3.1 |
| TypeScript and JavaScript | `tsc`, Vitest / Jest / `bun test`, Stryker mutation testing, Ward's TypeScript and JavaScript rules (lint, selected in `ward-rules.toml`), framework checkers (`vue-tsc`, `svelte-check`, `astro check`, `ngc`) |
| Python | Ward rules (lint, selected in `ward-rules.toml`), `ward-format` (format), mypy, pytest, coverage.py, mutmut mutation testing, `manage.py check` for Django |
| Swift | Ward rules (lint, selected in `ward-rules.toml`), `swift build`, `swift test` or `xcodebuild test`, llvm-cov / xccov coverage |
| Rust | Ward rules (lint, selected in `ward-rules.toml`), `ward format`, `cargo test`, `cargo llvm-cov` coverage, `cargo-mutants` mutation testing |
| C# | Ward rules (lint, selected in `ward-rules.toml`), `ward format`, `dotnet build`, `dotnet test`, Cobertura coverage, Stryker.NET mutation testing |
| Android | Android lint (`lintDebug`), Android unit tests (`testDebugUnitTest`), debug unit-test coverage |
| Anything else | Any command you add to `ward.toml` |

Lint, format and architecture rules are Ward's own, for every language, and its security rules cover
Java, Kotlin, TypeScript, JavaScript, Python, Swift, Rust and C#: `ward-rules.toml` selects them, and [`ward format`](https://ricardorb.github.io/ward-ai/commands/format/) applies the format. For TypeScript and JavaScript projects, `ward init`
writes `ward-rules.toml` and the test runner's reporter config, such as `vitest.config.mjs`, and the coverage minimum sits in the `coverage` check of `ward.toml`. See [Node projects](https://ricardorb.github.io/ward-ai/commands/init/#node-projects). See
[quality gates](https://ricardorb.github.io/ward-ai/configuration/gates/).

**Coding agents:** Claude Code, OpenCode, Codex, Cursor, GitHub Copilot CLI, Gemini CLI, Windsurf,
Cline, Factory Droid, and Amp. See [integrations](https://ricardorb.github.io/ward-ai/commands/integrate/).

## Documentation

| Topic | Link |
|---|---|
| Getting started | [Installation](https://ricardorb.github.io/ward-ai/getting-started/installation/) · [How it works](https://ricardorb.github.io/ward-ai/getting-started/how-it-works/) · [Quick start](https://ricardorb.github.io/ward-ai/getting-started/quick-start/) |
| Configuration | [`ward.toml`](https://ricardorb.github.io/ward-ai/configuration/ward-toml/) · [Quality gates](https://ricardorb.github.io/ward-ai/configuration/gates/) · [Rules](https://ricardorb.github.io/ward-ai/configuration/ward-rules/) · [Learning](https://ricardorb.github.io/ward-ai/configuration/learning/) |
| Security | [Secret detection](https://ricardorb.github.io/ward-ai/configuration/secrets/) · [Vulnerabilities](https://ricardorb.github.io/ward-ai/configuration/vulnerabilities/) · [Security rules](https://ricardorb.github.io/ward-ai/reference/security-rules/) · [SBOM and licenses](https://ricardorb.github.io/ward-ai/commands/sbom/) |
| Agents | [Agent skills](https://ricardorb.github.io/ward-ai/integrations/agent-skills/) · [Claude Code](https://ricardorb.github.io/ward-ai/integrations/claude-code/) · [OpenCode](https://ricardorb.github.io/ward-ai/integrations/opencode/) · [Other agents](https://ricardorb.github.io/ward-ai/integrations/native-harnesses/) · [Git hooks](https://ricardorb.github.io/ward-ai/integrations/quality-hooks/) |
| CI/CD | [CI/CD guide](https://ricardorb.github.io/ward-ai/guides/ci-cd/) · [JSON output](https://ricardorb.github.io/ward-ai/reference/json-output/) · [Exit codes](https://ricardorb.github.io/ward-ai/reference/exit-codes/) |
| CLI reference | [`init`](https://ricardorb.github.io/ward-ai/commands/init/) · [`check`](https://ricardorb.github.io/ward-ai/commands/check/) · [`integrate`](https://ricardorb.github.io/ward-ai/commands/integrate/) · [`doctor`](https://ricardorb.github.io/ward-ai/commands/doctor/) · [`loop`](https://ricardorb.github.io/ward-ai/commands/loop/) · [all commands](https://ricardorb.github.io/ward-ai/commands/detect/) |
| Project | [Architecture](https://ricardorb.github.io/ward-ai/architecture/) · [Security](https://ricardorb.github.io/ward-ai/security/) |

## Project status

**Alpha** (`0.14.1`). Ward is one native binary, written in Rust, with no runtime to install
(no JVM; when a JDK is installed, Ward reads its class files to give the Java and Kotlin rules the
types of JDK classes). Releases ship archives for Linux x86_64 and aarch64 (statically linked), macOS Apple
Silicon and Intel, and Windows x86_64 and ARM64 (`ward-<os>-<arch>.tar.gz`, or `.zip` on Windows, each with a
`.sha256` checksum); the install scripts pick the right one. From 0.14.1 they also ship `.deb` and `.rpm` packages, and
Ward is in a Homebrew tap and a Scoop bucket. Only the latest release receives
fixes. See
[CHANGELOG.md](CHANGELOG.md) for what changed in each release.

**Roadmap:**

- Support for more languages beyond Java, Kotlin, TypeScript, JavaScript, Python, Swift, Rust, C#, and Android
- Shared Git hooks (for example through `core.hooksPath`), so teammates get the commit and push
  layers without a setup step
- winget package and container image

**Known limitations:** Ward never installs tools; a missing tool, such as a compiler or a test
runner, is reported as `UNAVAILABLE`. The security rules follow data across files in Java and Kotlin, and inside
one file in TypeScript, JavaScript and Python; the Swift rules match text patterns.
Commands run without a shell, but that is **not a sandbox** (see below).

## Development

```bash
cargo build --release -p ward-cli                     # build target/release/ward
cargo test --workspace                                # run all tests
ward check --profile pre-commit                       # Ward rules (lint) and format
ward check --profile pre-push                         # required before every pull request
```

`rust-toolchain.toml` pins the Rust toolchain, so `rustup` installs it on the first build. Some
Java and Kotlin type tests read the class files of a JDK 25 (see [CONTRIBUTING.md](CONTRIBUTING.md)).

Contributions are welcome: fork, branch, make sure `ward check --profile pre-push` passes, and
open a pull request. Start with [CONTRIBUTING.md](CONTRIBUTING.md); conventions are in [AGENTS.md](AGENTS.md). Report bugs and request features in
[GitHub Issues](https://github.com/RicardoRB/ward-ai/issues) with your `ward --version` and
`ward doctor` output.

To re-record the demo above, follow the steps at the top of
[`.github/assets/ward-demo.tape`](.github/assets/ward-demo.tape).

## Security

> [!WARNING]
> `ward.toml` is **executable code**. `ward check` and every agent hook run its commands with
> your user's privileges. Do not run Ward on untrusted repositories or pull requests outside a
> sandbox.

Report vulnerabilities privately through
[GitHub Security Advisories](https://github.com/RicardoRB/ward-ai/security/advisories/new), not
in a public issue. Read the full [security model](https://ricardorb.github.io/ward-ai/security/).

## License

[Apache License 2.0](LICENSE). Third-party notices, including the libraries Ward is built on, are
in [`NOTICE`](NOTICE), with the projects whose rules and data Ward follows. The tools Ward runs,
such as compilers and test runners, are separate projects under their own licenses and are not
bundled.
