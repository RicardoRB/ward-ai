#!/usr/bin/env bash
# Runs the #1078 benchmark (benchmark/rust-vs-0.12.sh) unattended on a quiet machine: checks the
# prerequisites, waits until the load is low, keeps the machine awake, logs everything, and copies the
# report to one file you can read afterwards.
#
#   benchmark/run-unattended.sh
#
# Close every other program first (IDEs, agents, builds). It takes hours: the 0.12 jar is slow on the
# large corpora. Progress lines ("<time> <workload> <tool> <measurement> done") go to the log.
#
# Environment (all optional):
#   JAVA_HOME     JDK 25 to run the 0.12 jar (default: the Temurin 25 under ~/Library/Java)
#   LOAD_MAX      start when the 1-minute load is below this (default 2.0)
#   LOAD_WAIT     minutes to wait for that load before starting anyway (default 15)
#   RESULT_FILE   where the report is copied (default ~/ward-benchmark-<date>.md)
#   WARD_BENCH_DIR, WARD_OLD_VERSION, RUNS, WARMUP, SLOW_SECONDS, SLOW_RUNS, WORKLOADS: passed on to
#                 rust-vs-0.12.sh (see its header)
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=${WARD_BENCH_DIR:-$HOME/.cache/ward-benchmark}
STAMP=$(date +%Y%m%d-%H%M)
LOG=$WORK/run-$STAMP.log
RESULT_FILE=${RESULT_FILE:-$HOME/ward-benchmark-$STAMP.md}
LOAD_MAX=${LOAD_MAX:-2.0}
LOAD_WAIT=${LOAD_WAIT:-15}

fail() { echo "run-unattended: $*" >&2; exit 1; }
say() { echo "$(date +%T) $*" | tee -a "$LOG"; }
load1() { if [ -r /proc/loadavg ]; then cut -d' ' -f1 /proc/loadavg; else sysctl -n vm.loadavg | tr -d '{}' | awk '{print $1}'; fi; }

# The jar must run on JDK 25 (the CI pin), not on whatever java is first on PATH.
if [ -z "${JAVA_HOME:-}" ] || ! "$JAVA_HOME/bin/java" -version 2>&1 | grep -q '"25\.'; then
  JAVA_HOME=$(ls -d "$HOME"/Library/Java/JavaVirtualMachines/temurin-25*/Contents/Home 2>/dev/null | sort -V | tail -1)
fi
[ -n "$JAVA_HOME" ] && "$JAVA_HOME/bin/java" -version 2>&1 | grep -q '"25\.' || fail "no JDK 25 found; set JAVA_HOME"
export JAVA_HOME PATH="$JAVA_HOME/bin:$HOME/.cargo/bin:$PATH"

for tool in hyperfine gh git cargo python3 curl tar; do
  command -v "$tool" >/dev/null || fail "$tool is not installed"
done
gh auth status >/dev/null 2>&1 || fail "gh is not signed in (gh auth login)"
mkdir -p "$WORK"
free_gb=$(df -Pk "$WORK" | awk 'NR==2 {print int($4 / 1048576)}')
[ "$free_gb" -ge 20 ] || fail "only ${free_gb} GB free under $WORK; the project copies need about 20 GB"

: > "$LOG"
say "log: $LOG"
say "repository: $ROOT ($(git -C "$ROOT" rev-parse --abbrev-ref HEAD) $(git -C "$ROOT" rev-parse --short HEAD))"
say "java: $(java -version 2>&1 | head -1)"

# Wait for a quiet machine, but never forever: the load is recorded per measurement anyway.
waited=0
while awk -v l="$(load1)" -v m="$LOAD_MAX" 'BEGIN { exit !(l >= m) }'; do
  if [ "$waited" -ge "$LOAD_WAIT" ]; then say "load still $(load1) after $LOAD_WAIT min; starting anyway"; break; fi
  say "load $(load1) >= $LOAD_MAX; waiting (minute $waited of $LOAD_WAIT)"
  sleep 60; waited=$((waited + 1))
done
say "starting at load $(load1)"

# A fresh measurement: old results and project copies (with their caches) are removed; the downloaded
# 0.12 binary, the jar and the corpora are kept, since they are pinned and checked.
rm -rf "$WORK/results" "$WORK/proj"

awake=()
command -v caffeinate >/dev/null && awake=(caffeinate -dimsu)
status=0
${awake[@]+"${awake[@]}"} bash "$ROOT/benchmark/rust-vs-0.12.sh" all >> "$LOG" 2>&1 || status=$?

if [ "$status" -eq 0 ] && [ -f "$ROOT/benchmark/rust-vs-0.12.md" ]; then
  { cat "$ROOT/benchmark/rust-vs-0.12.md"; echo; echo '## Machine'; echo; echo '```'; cat "$WORK/results/machine.txt"; echo '```'; } > "$RESULT_FILE"
  say "done: report in $RESULT_FILE (also benchmark/rust-vs-0.12.md); raw results in $WORK/results"
  message="Ward benchmark finished: $RESULT_FILE"
else
  say "FAILED with status $status; see the end of $LOG"
  message="Ward benchmark failed (status $status): $LOG"
fi
command -v osascript >/dev/null && osascript -e "display notification \"$message\" with title \"Ward benchmark\"" || true
exit "$status"
