#!/usr/bin/env bash
# Rust `ward` against the 0.12.x GraalVM native image and jar (#1078). One command runs it all:
#
#   benchmark/rust-vs-0.12.sh [prepare|measure|report|all]      (default: all)
#
# Needs: hyperfine, python3, curl, tar, git, gh (or curl for a public repository), cargo, a JDK 25
# (Temurin, the CI pin) on PATH. Nothing it downloads or builds is committed: everything lives in
# $WARD_BENCH_DIR (default ~/.cache/ward-benchmark, keep its path free of spaces).
#
# Environment:
#   WARD_OLD_VERSION   the 0.12.x release to compare with (default 0.12.4)
#   WARD_BENCH_DIR     work directory
#   RUNS               timed runs per measurement (default 10, the minimum the issue asks for)
#   WARMUP             warm-up runs (default 1)
#   SLOW_SECONDS       a measurement whose first run takes longer is timed SLOW_RUNS times instead
#                      of RUNS, with that first run as its only warm-up (default 30 s and 3 runs:
#                      the jar needs hours for the large corpora otherwise); the report states the
#                      number of runs of every cell
#   WORKLOADS          space-separated subset of workload names (default: all)
#
# Workloads: the pinned corpora of corpus/archives.txt (read from the release tag) that the issue
# names, one C# and one Rust project from the same manifest, and this repository (tracked files).
# Every binary gets its own copy of every project, with the same ward.toml and ward-rules.toml
# (gates format, ward, secrets, build-policy; preset standard: the strict preset needs
# about a quarter of an hour per cold run on Commons Lang even for the native image), so
# no binary reads a cache another one wrote. Nothing of a project is built or installed.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
VERSION=${WARD_OLD_VERSION:-0.12.4}
WORK=${WARD_BENCH_DIR:-$HOME/.cache/ward-benchmark}
RUNS=${RUNS:-10}
WARMUP=${WARMUP:-1}
SLOW_SECONDS=${SLOW_SECONDS:-30}
SLOW_RUNS=${SLOW_RUNS:-3}
# The corpus manifest and fetch script are read from the release tag, like the jar, so the script keeps
# working after #1059 deletes the Java code and its test resources from the branch.
CORPUS_DIR=ward-cli/src/test/resources/corpus
CORPUS_WORKLOADS="spring-petclinic spring-petclinic-kotlin sample-food-truck okio got alamofire healthchecks ctfd newtonsoft-json ripgrep commons-lang juice-shop"
ALL_WORKLOADS="$CORPUS_WORKLOADS ward-repo"
WORKLOADS=${WORKLOADS:-$ALL_WORKLOADS}
TOOLS="native jar rust"
RESULTS=$WORK/results

case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) PLATFORM=macos-aarch64 ;;
  Linux-x86_64) PLATFORM=linux-x86_64 ;;
  *) echo "unsupported platform $(uname -s)-$(uname -m)" >&2; exit 2 ;;
esac

native_cmd() { echo "$WORK/native/ward"; }
jar_cmd() { echo "java -jar $WORK/jar/ward.jar"; }
rust_cmd() { echo "$ROOT/target/release/ward"; }
tool_cmd() { "$1_cmd"; }

load1() {
  if [ -r /proc/loadavg ]; then cut -d' ' -f1 /proc/loadavg; else sysctl -n vm.loadavg | tr -d '{}' | awk '{print $1}'; fi
}

# ---------------------------------------------------------------------------------- prepare
prepare_native() {
  [ -x "$WORK/native/ward" ] && [ "$("$WORK/native/ward" --version)" = "ward $VERSION" ] && return
  mkdir -p "$WORK/native"
  asset=ward-$PLATFORM.tar.gz
  gh release download "v$VERSION" -R RicardoRB/ward-ai -p "$asset" -p "$asset.sha256" -D "$WORK/native" --clobber
  (cd "$WORK/native" && { shasum -a 256 -c "$asset.sha256" 2>/dev/null || sha256sum -c "$asset.sha256"; } && tar -xzf "$asset")
  "$WORK/native/ward" --version
}

prepare_jar() {
  [ -f "$WORK/jar/ward.jar" ] && return
  # The release has only native binaries, so the jar is built from the release tag.
  git -C "$ROOT" rev-parse -q --verify "refs/tags/v$VERSION" >/dev/null || git -C "$ROOT" fetch -q origin "tag" "v$VERSION"
  rm -rf "$WORK/jar-src" && mkdir -p "$WORK/jar-src" "$WORK/jar"
  git -C "$ROOT" archive "v$VERSION" | tar -x -C "$WORK/jar-src"
  (cd "$WORK/jar-src" && ./mvnw -q -ntp -DskipTests package)
  cp "$WORK/jar-src/ward-cli/target/ward.jar" "$WORK/jar/ward.jar"
}

prepare_rust() {
  (cd "$ROOT" && cargo build --release -p ward-cli -p ward-parity)
  git -C "$ROOT" checkout -- Cargo.lock 2>/dev/null || true
}

prepare_corpora() {
  git -C "$ROOT" rev-parse -q --verify "refs/tags/v$VERSION" >/dev/null || git -C "$ROOT" fetch -q origin "tag" "v$VERSION"
  MANIFEST=$WORK/archives.txt
  git -C "$ROOT" show "v$VERSION:$CORPUS_DIR/archives.txt" > "$MANIFEST"
  git -C "$ROOT" show "v$VERSION:$CORPUS_DIR/fetch-corpora.sh" > "$WORK/fetch-corpora.sh"
  : > "$WORK/manifest.txt"
  for name in $CORPUS_WORKLOADS; do grep -E "^[a-z]+ $name " "$MANIFEST" >> "$WORK/manifest.txt"; done
  sh "$WORK/fetch-corpora.sh" "$WORK/manifest.txt" "$WORK/cache" "$WORK/corpora"
  mkdir -p "$WORK/src"
  while read -r group name sha _; do
    top=$(tar -tzf "$WORK/cache/$sha.tar.gz" | sed -n 1p | cut -d/ -f1)
    rm -rf "$WORK/src/$name"; ln -s "$WORK/corpora/$group/$top" "$WORK/src/$name"
  done < "$WORK/manifest.txt"
  # This repository: tracked files of HEAD without the test fixtures (thousands of deliberately
  # odd files; the jar needs over half an hour for them) and the website.
  rm -rf "$WORK/src/ward-repo" && mkdir -p "$WORK/src/ward-repo"
  (cd "$ROOT" && git ls-files -z -- . ':!ward-cli/src/test/resources' ':!website' | tar --null -T - -cf -) | tar -C "$WORK/src/ward-repo" -xf -
}

write_ward_files() {
  cat > "$1/ward.toml" <<'EOF'
version = 2
[checks.format]
enabled = true
uses = "ward-format"
profiles = ["default", "pre-commit"]
[checks.ward]
enabled = true
uses = "ward"
profiles = ["default", "pre-commit"]
[checks.secrets]
enabled = true
uses = "secrets"
profiles = ["default", "pre-commit"]
[checks.build-policy]
enabled = true
uses = "build-policy"
profiles = ["default"]
EOF
  printf 'version = 1\n[select]\npreset = "standard"\n' > "$1/ward-rules.toml"
}

# The rules the Rust build has and the 0.12 release lacks (added to the branch since the release):
# the Rust copy of every project excludes them, so that all three run the same rule set. The old
# programs reject an exclude of a rule they do not know, so only the Rust copy gets it.
extra_rules() {
  # diff exits 1 when the lists differ, which is the case this function exists for
  { diff <("$WORK/native/ward" rules list 2>/dev/null | cut -f1 | sort) <("$(rust_cmd)" rules list 2>/dev/null | cut -f1 | sort) || true; } \
    | sed -n 's|^> ward:\([a-z]*\)/\(.*\)$|"\1.\2",|p' | tr -d '\n'
}

prepare_projects() {
  EXTRA=$(extra_rules)
  echo "rules only in the Rust build, excluded from its copies: ${EXTRA:-none}" | tee "$RESULTS/extra-rules.txt"
  for w in $WORKLOADS; do
    for t in $TOOLS; do
      d=$WORK/proj/$w/$t
      [ -f "$d/ward.toml" ] && continue
      mkdir -p "$d"
      tar -C "$WORK/src/$w/" -cf - . | tar -C "$d" -xf -
      write_ward_files "$d"
      [ "$t" = rust ] && [ -n "$EXTRA" ] && printf 'exclude = [%s]\n' "${EXTRA%,}" >> "$d/ward-rules.toml"
    done
  done
}

do_prepare() {
  mkdir -p "$WORK" "$RESULTS"
  prepare_native; prepare_jar; prepare_rust; prepare_corpora; prepare_projects
}

# ---------------------------------------------------------------------------------- measure
# hf <json-file> <hyperfine args...>: hyperfine, tried twice (a run killed from outside, which a shared
# machine does now and then, must not end a measurement that takes hours).
hf() {
  local file=$1; shift
  hyperfine "$@" --export-json "$file" > /dev/null || hyperfine "$@" --export-json "$file" > /dev/null || true
}

# bench <result-name> <workload> <tool> <cold 0|1> <args...>: wall time (hyperfine), peak memory and,
# for the cold gate run, the findings as JSON (the report compares them across the programs).
bench() {
  local name=$1 w=$2 t=$3 cold=$4; shift 4
  local d=$WORK/proj/$w/$t out=$RESULTS/$w
  local cmd; cmd="$(tool_cmd "$t") $* -C $d"
  mkdir -p "$out"
  local prep="rm -rf $d/.ward/cache"
  echo "load $(load1)" > "$out/$t-$name.load"
  local runs=$RUNS warm=$WARMUP t0 t1
  $prep
  if [ "$cold" = 1 ]; then
    # The first run is timed by hand and is the warm-up: it tells whether the measurement is slow.
    t0=$(date +%s); $cmd > /dev/null 2>&1 || true; t1=$(date +%s)
    if [ $((t1 - t0)) -gt "$SLOW_SECONDS" ]; then runs=$SLOW_RUNS; warm=0; fi
    hf "$out/$t-$name.json" -N -i --warmup "$warm" --runs "$runs" --prepare "$prep" "$cmd"
    $prep
  else
    $cmd > /dev/null 2>&1 || true   # fills the cache and the file cache for the timed runs
    t0=$(date +%s); $cmd > /dev/null 2>&1 || true; t1=$(date +%s)
    if [ $((t1 - t0)) -gt "$SLOW_SECONDS" ]; then runs=$SLOW_RUNS; warm=0; fi
    hf "$out/$t-$name.json" -N -i --warmup "$warm" --runs "$runs" "$cmd"
  fi
  # one more run for the peak memory, in the same cache state
  local extra=""; [ "$name" = gate-cold ] && extra="--format json --output $out/$t-findings.json"
  if [ "$(uname -s)" = Darwin ]; then /usr/bin/time -l -o "$out/$t-$name.mem" $cmd $extra > /dev/null 2>&1 || true
  else /usr/bin/time -v -o "$out/$t-$name.mem" $cmd $extra > /dev/null 2>&1 || true; fi
  echo "$(date +%T) $w $t $name done"
}

do_measure() {
  mkdir -p "$RESULTS"
  for t in $TOOLS; do
    hyperfine -N --warmup 3 --runs 30 --export-json "$RESULTS/version-$t.json" "$(tool_cmd $t) --version" > /dev/null
  done
  for w in $WORKLOADS; do
    for t in $TOOLS; do bench gate-cold "$w" "$t" 1 check --gate ward; done
    for t in $TOOLS; do bench gate-cached "$w" "$t" 0 check --gate ward; done
    for t in $TOOLS; do bench format "$w" "$t" 0 format --check; done
    for t in $TOOLS; do bench pre-commit "$w" "$t" 0 check --profile pre-commit; done
  done
}

# ---------------------------------------------------------------------------------- report
machine_info() {
  {
    echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "os=$(uname -srm)"
    if [ "$(uname -s)" = Darwin ]; then
      echo "cpu=$(sysctl -n machdep.cpu.brand_string)"; echo "cores=$(sysctl -n hw.ncpu)"; echo "memory_gb=$(( $(sysctl -n hw.memsize) / 1073741824 ))"
    else
      echo "cpu=$(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2 | sed 's/^ //')"; echo "cores=$(nproc)"; echo "memory_gb=$(( $(awk '/MemTotal/{print $2}' /proc/meminfo) / 1048576 ))"
    fi
    echo "load_now=$(load1)"
    echo "java=$(java -version 2>&1 | sed -n 2p)"
    echo "rustc=$(rustc --version)"
    echo "hyperfine=$(hyperfine --version)"
    echo "native_version=$("$WORK/native/ward" --version)"
    echo "jar_version=$(java -jar "$WORK/jar/ward.jar" --version)"
    echo "rust_version=$("$ROOT/target/release/ward" --version)"
    echo "rust_commit=$(git -C "$ROOT" rev-parse --short HEAD)"
    echo "size_native=$(wc -c < "$WORK/native/ward")"
    echo "size_jar=$(wc -c < "$WORK/jar/ward.jar")"
    echo "size_rust=$(wc -c < "$ROOT/target/release/ward")"
    echo "workloads=$WORKLOADS"
    echo "runs=$RUNS"; echo "warmup=$WARMUP"
  } > "$RESULTS/machine.txt"
}

do_report() {
  machine_info
  python3 -I "$ROOT/benchmark/report.py" "$RESULTS" "$WORK/src" > "$ROOT/benchmark/rust-vs-0.12.md"
  echo "wrote benchmark/rust-vs-0.12.md"
}

stage=${1:-all}
case "$stage" in
  prepare) do_prepare ;;
  measure) do_measure ;;
  report) do_report ;;
  all) do_prepare; do_measure; do_report ;;
  *) echo "usage: $0 [prepare|measure|report|all]" >&2; exit 2 ;;
esac
