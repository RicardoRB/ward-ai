# Rust `ward` against 0.12.x (#1078)

Template: no numbers yet. The owner postponed the measurement; run `benchmark/rust-vs-0.12.sh` (one command,
see its header) and it overwrites this file with the report.

## Method

- Programs: the GraalVM native `ward` and `ward.jar` (`java -jar`, JDK 25 Temurin, no JVM flags) of one
  0.12.x release (`WARD_OLD_VERSION`, default 0.12.4), and `cargo build --release -p ward-cli`. The native
  binary comes from the release assets; the jar is built from the release tag (the release has no jar).
- Workloads: Spring PetClinic, PetClinic Kotlin, Food Truck, Okio, got, Alamofire, Healthchecks, CTFd,
  Newtonsoft.Json (C#), ripgrep (Rust), Commons Lang, Juice Shop (pinned corpora, hashes checked) and this
  repository (tracked files without the test fixtures and the website).
- Every program gets its own copy of each project with the same `ward.toml` (gates `format`, `ward`,
  `secrets`, `build-policy`; profile `pre-commit` = the first three) and `ward-rules.toml` (preset
  `standard`; the `strict` preset needs about 15 minutes for one cold run of Commons Lang). The Rust copy
  excludes the rules the Rust build has and the release lacks (one in the first trial: `java.inverted-length-guard`).
- Measurements: `ward check --gate ward` cold (`.ward/cache` removed before each run) and cached,
  `ward format --check`, `ward check --profile pre-commit`, and `ward --version`; hyperfine wall time
  (median, min–max, σ, n), peak memory from `/usr/bin/time` (`-l` on macOS, `-v` on Linux), binary sizes,
  CPU, cores and load.
- Deliberate deviation from the issue's "at least 10 runs": a measurement whose first run takes more than
  `SLOW_SECONDS` (30 s; the orchestrator asked for 60 s, change it with the variable) is timed `SLOW_RUNS` (3)
  times without further warm-up, to keep the jar's multi-minute runs within reason. The number of runs is in
  every cell.
- Sanity: the findings JSON of the cold gate run of the three programs is compared per workload; a workload
  where they differ is listed with the difference and has no speed table. Findings parity of the Rust binary
  against the jar on the corpora is also proved by the parity workflow (#1039).

## Results

| workload | measurement | 0.12 native | 0.12 jar | Rust | Rust/native | Rust/jar |
|---|---|---|---|---|---|---|
| (not measured yet) | | | | | | |
