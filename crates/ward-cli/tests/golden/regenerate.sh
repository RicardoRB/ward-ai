#!/bin/sh
# Rewrites the golden files from the 0.12.x jar: golden/regenerate.sh <path to ward.jar>
# Output of the jar only; never edit a golden by hand. The JSON goldens carry <ROOT> for the project
# directory and zero for every durationMs (the same normalisation as crates/ward-parity).
set -eu
jar=$1
here=$(cd "$(dirname "$0")" && pwd)
work=$(cd "$(mktemp -d)" && pwd -P)
trap 'rm -rf "$work"' EXIT
cp -R "$here/../fixtures/commands" "$work/p"
cd "$work/p"
git init -q
ward() { java -jar "$jar" "$@" 2>/dev/null || true; }
norm() { sed -e "s#$work/p#<ROOT>#g" -e 's/"durationMs":[0-9]*/"durationMs":0/g'; }
ward --help > "$here/help-root.txt"
ward check --help > "$here/help-check.txt"
ward format --help > "$here/help-format.txt"
ward --version > "$here/version.txt"
ward check | norm > "$here/check-default.txt"
ward check --format json | norm > "$here/check-default.json"
ward check --profile pre-push | norm > "$here/check-pre-push.txt"
ward check --profile edit --path src/app.py --format json | norm > "$here/check-edit-one-path.json"
ward check --profile edit --path docs/index.md --path docs/b.md | norm > "$here/check-edit-docs.txt"
ward check --profile edit --path lint.cfg --format json | norm > "$here/check-edit-full.json"
ward check --gate lint,off --format json | norm > "$here/check-named.json"
ward check --fail-fast --format json | norm > "$here/check-fail-fast.json"
ward check --profile nope --format json | norm > "$here/check-unknown-profile.json"
ward check --gate nope | norm > "$here/check-unknown-gate.txt"
ward check --severity info | norm > "$here/check-severity-info.txt"
ward check --severity info --format json | norm > "$here/check-severity-info.json"
