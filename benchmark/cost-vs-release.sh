#!/usr/bin/env bash
# The cost of the branch's `ward` against the last release (#1288, the limits of #1218). Needs hyperfine,
# python3, GNU time (`/usr/bin/time -v`; BSD `time -l` on macOS for a local smoke run), curl, tar, gh (or
# WARD_OLD), cargo and the toolchain of rust-toolchain.toml with its rust-src component.
#
#   benchmark/cost-vs-release.sh        measures, writes benchmark/cost-vs-release.md, exits 1 over the limit
#
# Environment:
#   WARD_OLD_VERSION  the release to compare with (default 0.13.1)
#   WARD_OLD          a binary to use instead of downloading the release (smoke runs)
#   WARD_NEW          the branch's binary (default target/release/ward, built here when missing)
#   RUNS              rounds; every round runs each binary once per scenario, order swapped each round (default 5)
#   SCENARIOS         default "crates-cold crates-warm corpus-cold corpus-warm"
#   CLIPPY            1 adds the row "0.13.1 + clippy" to crates-cold (default 1)
#   WARD_BENCH_DIR    work directory (default ~/.cache/ward-cost; keep its path free of spaces)
# The limit and its allowance are in benchmark/cost_vs_release.py. Corpus sources are only unpacked and read.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
SELF=$ROOT/benchmark/cost-vs-release.sh
VERSION=${WARD_OLD_VERSION:-0.13.1}
WORK=${WARD_BENCH_DIR:-$HOME/.cache/ward-cost}
RUNS=${RUNS:-5}
SCENARIOS=${SCENARIOS:-"crates-cold crates-warm corpus-cold corpus-warm"}
CLIPPY=${CLIPPY:-1}
RESULTS=$WORK/results
CORPUS=tokio   # the largest Rust project of testdata/corpus/archives.txt

# The edit of a warm run: one statement before the first `let` of a function body in the first file that has one.
apply_edit() { awk '!d && /^    let /{print "    let _cost_edit = 0;"; d=1} {print}' "$1.orig" > "$1"; }

# warm-step <ward> <project> <file>: put the file back, run once to seed the cache, edit the file again.
if [ "${1:-}" = warm-step ]; then
  cp "$4.orig" "$4"; "$2" check -C "$3" > /dev/null 2>&1 || true; apply_edit "$4"; exit 0
fi

case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) PLATFORM=macos-aarch64; TIME=(/usr/bin/time -l) ;;
  Linux-x86_64) PLATFORM=linux-x86_64; TIME=(/usr/bin/time -v) ;;
  *) echo "unsupported platform $(uname -s)-$(uname -m)" >&2; exit 2 ;;
esac

prepare_old() {
  if [ -n "${WARD_OLD:-}" ]; then OLD=$WARD_OLD; return; fi
  OLD=$WORK/old/ward; asset=ward-$PLATFORM.tar.gz
  [ -x "$OLD" ] && [ "$("$OLD" --version)" = "ward $VERSION" ] && return
  mkdir -p "$WORK/old"
  gh release download "v$VERSION" -R RicardoRB/ward-ai -p "$asset" -p "$asset.sha256" -D "$WORK/old" --clobber
  (cd "$WORK/old" && { shasum -a 256 -c "$asset.sha256" 2>/dev/null || sha256sum -c "$asset.sha256"; } && tar -xzf "$asset")
}

prepare_new() {
  NEW=${WARD_NEW:-$ROOT/target/release/ward}
  if [ -z "${WARD_NEW:-}" ]; then (cd "$ROOT" && cargo build --release -p ward-cli); NEW=${CARGO_TARGET_DIR:-$ROOT/target}/release/ward; fi
}

# project <name> <source dir> <ward args...>: a copy of the project for each binary, so no binary reads the other's cache.
project() {
  local name=$1 src=$2 d
  for t in old new; do
    d=$WORK/proj/$name/$t; rm -rf "$d"; mkdir -p "$d"
    tar -C "$src" --exclude=target --exclude=.ward -cf - . | tar -C "$d" -xf -
  done
}

corpus_ward_files() {
  for t in old new; do
    printf 'version = 2\n[checks.ward]\nenabled = true\nuses = "ward"\nprofiles = ["default"]\n' > "$WORK/proj/corpus/$t/ward.toml"
    printf 'version = 1\n[select]\npreset = "standard"\n' > "$WORK/proj/corpus/$t/ward-rules.toml"
  done
}

prepare_projects() {
  rm -rf "$WORK/proj"
  project crates "$ROOT/crates"
  case " $SCENARIOS " in *" corpus-"*)
    grep -E "^rust $CORPUS " "$ROOT/testdata/corpus/archives.txt" > "$WORK/manifest.txt"
    sh "$ROOT/testdata/corpus/fetch-corpora.sh" "$WORK/manifest.txt" "$WORK/cache" "$WORK/corpora"
    read -r _ _ sha _ < "$WORK/manifest.txt"
    project corpus "$WORK/corpora/rust/$(tar -tzf "$WORK/cache/$sha.tar.gz" | sed -n 1p | cut -d/ -f1)"
    corpus_ward_files ;;
  esac
  for w in crates corpus; do
    [ -d "$WORK/proj/$w" ] || continue
    for t in old new; do
      f=$(cd "$WORK/proj/$w/$t" && grep -rl --include=*.rs '^    let ' . | LC_ALL=C sort | awk 'NR == 1')
      cp "$WORK/proj/$w/$t/$f" "$WORK/proj/$w/$t/$f.orig"
      echo "$WORK/proj/$w/$t/$f" > "$WORK/proj/$w/$t.edit"
    done
  done
}

# measure <scenario>: RUNS rounds of hyperfine with one run of every binary each, the order swapped every other round.
measure() {
  local scenario=$1 w=${1%-*} mode=${1#*-} args="" clippy=0
  [ "$w" = corpus ] && args="--gate ward"
  [ "$scenario" = crates-cold ] && [ "$CLIPPY" = 1 ] && clippy=1
  local ct=$WORK/clippy-target
  for t in old new clippy; do rm -f "$RESULTS/$scenario.$t.time"; done
  for round in $(seq 1 "$RUNS"); do
    local order="old new"; [ $((round % 2)) = 0 ] && order="new old"
    local hf=(-N -i --warmup 0 --runs 1) cmds=()
    for t in $order; do
      local bin=$OLD d=$WORK/proj/$w/$t; [ "$t" = new ] && bin=$NEW
      if [ "$mode" = cold ]; then hf+=(--prepare "rm -rf $d/.ward/cache")
      else hf+=(--prepare "$SELF warm-step $bin $d $(cat "$d.edit")"); fi
      cmds+=("${TIME[*]} -a -o $RESULTS/$scenario.$t.time $bin check $args -C $d")
    done
    if [ "$clippy" = 1 ]; then
      hf+=(--prepare "rm -rf $ct")
      cmds+=("${TIME[*]} -a -o $RESULTS/$scenario.clippy.time env CARGO_TARGET_DIR=$ct cargo clippy --manifest-path $ROOT/Cargo.toml --workspace --all-targets -- -D warnings")
    fi
    hyperfine "${hf[@]}" "${cmds[@]}" > /dev/null
    echo "$(date +%T) $scenario round $round done"
  done
}

mkdir -p "$WORK" "$RESULTS"
prepare_old; prepare_new; prepare_projects
[ "$CLIPPY" = 1 ] && (cd "$ROOT" && cargo fetch --locked)
for s in $SCENARIOS; do measure "$s"; done
{ echo "old=$("$OLD" --version)"; echo "new=$("$NEW" --version) $(git -C "$ROOT" rev-parse --short HEAD)"; echo "runs=$RUNS"
  echo "os=$(uname -srm)"; echo "rustc=$(rustc --version)"; echo "hyperfine=$(hyperfine --version)"; } > "$RESULTS/machine.txt"
status=0
python3 -I "$ROOT/benchmark/cost_vs_release.py" "$RESULTS" "$ROOT/benchmark/cost-vs-release.md" || status=$?
[ -n "${GITHUB_STEP_SUMMARY:-}" ] && { echo "### Cost against $VERSION"; cat "$ROOT/benchmark/cost-vs-release.md"; } >> "$GITHUB_STEP_SUMMARY"
exit $status
