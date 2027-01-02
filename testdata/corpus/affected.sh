#!/bin/sh
# Usage: affected.sh < changed-paths      (run from the repository root)
# Reads the files a pull request changes, one path per line, and prints one line per corpus that the
# change can affect: "<corpus> <rule ids, comma separated>" or "<corpus> *" for every rule of the corpus.
# A <corpus> is a `name` of the `corpus` job of .github/workflows/rust.yml. Prints nothing when no
# changed file can change a corpus report.
#
#   crates/ward-lang-<l>/resources/rules/**.toml   the rule ids written in the file (read from it);
#                                                  a file without ids (modifier tables) means every rule of <l>
#   crates/ward-lang-<l>/{src,resources}/**        every rule of <l> (checks, taint specs, tables)
#   crates/ward-lang-<l>/tests/*corpus*            every rule of <l>
#   crates/ward-analysis-{api,engine}, ward-frontend{,-core} src, engine resources and corpus support tests
#                                                  every rule of every language: a shared change moves any report
#   crates/ward-frontend-node src                 every Node rule: only the Node rules read its parsers
#   crates/ward-cli/src/infrastructure/analysis/** and ward-cli corpus tests   every Node rule
#   testdata/benchmark/<corpus>-*, testdata/corpus/archives.txt                 every rule of that corpus (all for the archives)
#
# A rule file with `semgrep` in its path is never opened: it counts as every rule of its language.
set -eu
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
all="python java swift node kotlin csharp typescript javascript rust"

mark() { # mark <corpus> <ids|*>
  if [ "$2" = "*" ]; then echo '*' >"$tmp/$1.all"; else echo "$2" >>"$tmp/$1.ids"; fi
}
mark_all() { for corpus in $1; do mark "$corpus" '*'; done; }

corpora_of_crate() {
  case $1 in
    jvm) echo "java kotlin" ;;
    node) echo "typescript javascript node" ;;
    python|swift|rust|csharp) echo "$1" ;;
  esac
}

corpora_of_id() {
  case $1 in
    ward:java/*) echo java ;;
    ward:kotlin/*) echo kotlin ;;
    ward:typescript/*) echo "typescript node" ;;
    ward:javascript/*) echo "javascript node" ;;
    ward:python/*) echo python ;;
    ward:swift/*) echo swift ;;
    ward:rust/*) echo rust ;;
    ward:csharp/*) echo csharp ;;
  esac
}

rule_file() { # rule_file <path> <crate language>
  case $1 in *semgrep*) mark_all "$(corpora_of_crate "$2")"; return ;; esac
  [ -f "$1" ] || return 0 # a deleted rule has no row to compare
  ids=$(sed -n 's/^id = "\(ward:[^"]*\)".*/\1/p' "$1")
  if [ -z "$ids" ]; then mark_all "$(corpora_of_crate "$2")"; return; fi
  for id in $ids; do
    for corpus in $(corpora_of_id "$id"); do mark "$corpus" "$id"; done
  done
}

while read -r path || [ -n "$path" ]; do
  case $path in
    crates/ward-lang-*/resources/rules/*.toml)
      crate=${path#crates/ward-lang-}; crate=${crate%%/*}
      rule_file "$path" "$crate" ;;
    crates/ward-lang-*/src/*|crates/ward-lang-*/resources/*|crates/ward-lang-*/tests/*corpus*)
      crate=${path#crates/ward-lang-}; crate=${crate%%/*}
      mark_all "$(corpora_of_crate "$crate")" ;;
    crates/ward-analysis-api/src/*|crates/ward-analysis-engine/src/*|crates/ward-analysis-engine/resources/*|crates/ward-analysis-engine/tests/support/*|crates/ward-frontend/src/*|crates/ward-frontend-core/src/*)
      mark_all "$all" ;;
    crates/ward-frontend-node/src/*)
      mark_all "typescript javascript node" ;;
    crates/ward-cli/src/infrastructure/analysis/*|crates/ward-cli/tests/*corpus*)
      mark_all "typescript javascript node" ;;
    testdata/corpus/archives.txt)
      mark_all "$all" ;;
    testdata/benchmark/*)
      name=${path##*/}
      case $name in
        python-*|flask-*) mark_all python ;;
        java-*) mark_all java ;;
        kotlin-*) mark_all kotlin ;;
        swift-*) mark_all swift ;;
        csharp-*) mark_all csharp ;;
        typescript-*) mark_all typescript ;;
        javascript-*) mark_all javascript ;;
        got-*|juice-shop-*) mark_all node ;;
        rust-*) mark_all rust ;;
      esac ;;
  esac
done

for corpus in $all; do
  if [ -f "$tmp/$corpus.all" ]; then
    echo "$corpus *"
  elif [ -f "$tmp/$corpus.ids" ]; then
    echo "$corpus $(sort -u "$tmp/$corpus.ids" | paste -sd, -)"
  fi
done
