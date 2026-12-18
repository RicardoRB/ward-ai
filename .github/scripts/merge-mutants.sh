#!/bin/sh
# Merges the outcomes of the mutation shards into mutants.out/outcomes.json, the file the cargo-mutants
# gate of ward.toml reads. The summary job runs it as that gate's command, so the minimums are the ones of
# ward.toml and no score is computed here.
set -eu
mkdir -p mutants.out
jq -s '{outcomes: (map(.outcomes) | add)}' mutants-shard-*/outcomes.json > mutants.out/outcomes.json
if [ "${FULL:-}" != true ] && [ -f mutants-equivalent.txt ]; then
  # A run of a diff mutates only the changed lines, so an entry for another line is not stale: keep the
  # entries this run can match, and the ones without a reason, which the gate reports.
  jq -r '.outcomes[].scenario.Mutant.name' mutants.out/outcomes.json > mutants.out/names.txt
  awk -F' -- ' 'NR == FNR { seen[$0] = 1; next } !/ -- / || $1 in seen' mutants.out/names.txt mutants-equivalent.txt > mutants.out/equivalent.txt
  cp mutants.out/equivalent.txt mutants-equivalent.txt
fi
