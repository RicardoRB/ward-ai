#!/bin/sh
# Merges the outcomes of the mutation shards into mutants.out/outcomes.json, the file the cargo-mutants
# gate of ward.toml reads. The summary job runs it as that gate's command, so the minimums are the ones of
# ward.toml and no score is computed here. MUTANTS_OUTCOMES names the one file that already holds them all:
# what mutants.py writes, with a sample weighted by the mutants of the change.
set -eu
mkdir -p mutants.out
if [ -n "${MUTANTS_OUTCOMES:-}" ]; then set -- "$MUTANTS_OUTCOMES"; else set -- mutants-shard-*/outcomes.json; fi
jq -s '{outcomes: (map(.outcomes) | add)}' "$@" > mutants.out/outcomes.json
if [ "${FULL:-}" != true ] && [ -f mutants-equivalent.txt ]; then
  # A run of a diff mutates only the changed lines, so an entry for another line is not stale: keep the
  # entries this run can match, and the ones without a reason, which the gate reports.
  jq -r '.outcomes[].scenario.Mutant.name' mutants.out/outcomes.json > mutants.out/names.txt
  awk -F' -- ' 'NR == FNR { seen[$0] = 1; next } !/ -- / || $1 in seen' mutants.out/names.txt mutants-equivalent.txt > mutants.out/equivalent.txt
  cp mutants.out/equivalent.txt mutants-equivalent.txt
fi
