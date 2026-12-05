#!/bin/sh
# Runs the 0.12.x jar and the binary on the same project and compares their reports:
#   golden/compare.sh <path to ward.jar> [<path to the ward binary>]
# The text header (the version) and the project directory and run times are normalised away.
set -eu
jar=$1
here=$(cd "$(dirname "$0")" && pwd)
binary=${2:-$here/../../../../target/debug/ward}
work=$(cd "$(mktemp -d)" && pwd -P)
trap 'rm -rf "$work"' EXIT
cp -R "$here/../fixtures/commands" "$work/p"
cd "$work/p"
git init -q
norm() { sed -e "s#$work/p#<ROOT>#g" -e 's/"durationMs":[0-9]*/"durationMs":0/g' -e '1s/^Ward .*$/Ward <VERSION>/'; }
status=0
while read -r line; do
  # shellcheck disable=SC2086
  java -jar "$jar" $line 2>/dev/null | norm > "$work/jar.out" || true
  # shellcheck disable=SC2086
  "$binary" $line 2>/dev/null | norm > "$work/bin.out" || true
  if cmp -s "$work/jar.out" "$work/bin.out"; then echo "same: ward $line"; else echo "DIFFERENT: ward $line"; diff "$work/jar.out" "$work/bin.out" || true; status=1; fi
done <<'CASES'
check
check --format json
check --profile pre-push
check --profile edit --path src/app.py --format json
check --profile edit --path docs/index.md --path docs/b.md
check --gate lint,off --format json
check --fail-fast --format json
check --severity info
check --severity info --format json
check --profile nope --format json
CASES
exit $status
