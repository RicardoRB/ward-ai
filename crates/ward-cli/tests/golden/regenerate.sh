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
ward detect --help > "$here/help-detect.txt"
ward sbom --help > "$here/help-sbom.txt"
ward licenses --help > "$here/help-licenses.txt"
ward loop --help > "$here/help-loop.txt"
java -jar "$jar" vulnerabilities 2>&1 >/dev/null | grep -v '^WARNING' > "$here/help-vulnerabilities.txt" || true
ward vulnerabilities update --help > "$here/help-vulnerabilities-update.txt"
for sub in "" list show enable disable; do
  name=rules${sub:+-$sub}
  if [ -z "$sub" ]; then java -jar "$jar" rules 2>&1 >/dev/null | grep -v '^WARNING' > "$here/help-$name.txt" || true
  else ward rules "$sub" --help > "$here/help-$name.txt"; fi
done
java -jar "$jar" vulnerabilities 2>&1 >/dev/null | grep -v '^WARNING' > "$here/help-vulnerabilities.txt" || true
ward rules list --language openapi > "$here/rules-list-openapi.txt"
ward rules list --language swift --preset strict --format json > "$here/rules-list-swift-strict.json"
ward rules list --category build > "$here/rules-list-build.txt"
ward rules list --preset none --language android > "$here/rules-list-android-none.txt"
ward rules show ward:java/cyclomatic-complexity > "$here/rules-show-integer.txt"
ward rules show ward:java/cyclomatic-complexity --format json > "$here/rules-show-integer.json"
ward rules show ward:csharp/command-injection --format json > "$here/rules-show-enum.json"
ward rules show ward:build/minimum-build-tool-version > "$here/rules-show-build.txt"
ward rules show ward:python/bare-except > "$here/rules-show-plain.txt"
ward detect | norm > "$here/detect-commands.txt"
mkdir "$work/empty"
(cd "$work/empty" && ward detect > "$here/detect-none.txt")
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
ward check --format sarif | norm > "$here/check-sarif.json"

# A Python project: the `ward` and `ward-format` gates with findings, sections and counts.
rm -rf "$work/py"
cp -R "$here/../fixtures/python" "$work/py"
cd "$work/py"
git init -q
norm() { sed -e "s#$work/py#<ROOT>#g" -e 's/"durationMs":[0-9]*/"durationMs":0/g'; }
ward check | norm > "$here/python-check.txt"
ward check --format json | norm > "$here/python-check.json"
ward check --max-findings 2 | norm > "$here/python-max-findings.txt"
ward check --max-findings 2 --format json | norm > "$here/python-max-findings.json"
ward check --max-findings 0 --format json | norm > "$here/python-max-findings-all.json"
ward check --severity error --max-findings 1 | norm > "$here/python-severity-error.txt"
ward check --severity info --format json | norm > "$here/python-severity-info.json"
ward check --profile edit --path m2.py --format json | norm > "$here/python-edit-one-file.json"
ward check --profile edit --path m2.py --path unformatted.py | norm > "$here/python-edit-two-files.txt"
ward check --profile edit --path README.md --format json | norm > "$here/python-edit-other-file.json"
ward check --format sarif | norm > "$here/python-sarif.json"
ward check --format sarif --severity info --max-findings 1 | norm > "$here/python-sarif-info-capped.json"
ward check --profile edit --path m2.py --format sarif | norm > "$here/python-sarif-edit.json"
ward detect | norm > "$here/detect-python.txt"

# Project detection of every toolchain: a fixture, optionally with the directory to start from.
for case in maven-spring maven-both maven-modules:a gradle-android-mod node-turbo node-turbo:packages/a node-pnpmws node-pythonmember node-pythonmember:svc python-venv python-uvws python-uvws:pkgs/a cargo-ws cargo-ws:crates/a swiftpm xcode tuist dotnet-sln dotnet-sln:src/A sources-mixed go; do
  dir=${case%%:*}
  sub=${case#*:}
  [ "$sub" = "$case" ] && sub=.
  rm -rf "$work/d"
  cp -R "$here/../fixtures/detect/$dir" "$work/d"
  git -C "$work/d" init -q
  (cd "$work/d/$sub" && ward detect | sed -e "s#$work/d#<ROOT>#g" > "$here/detect-$(echo "$case" | tr ':/' '--').txt")
done
