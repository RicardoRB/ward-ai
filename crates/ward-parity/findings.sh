#!/bin/sh
# Which findings does a change move? (#1422) Run from anywhere in the repository.
#
#   crates/ward-parity/findings.sh <language>...     build the two binaries (or reuse them) and compare
#       --base <rev>    compare with this branch or commit (default: the newest origin/x.y.z branch);
#                       the base binary is built from its merge base with the change
#       --head <rev>    compare this commit in place of the working copy
#       --source <rev>  analyse the testdata/ and crates/ of this commit in place of the change's
#   crates/ward-parity/findings.sh affected < paths  the languages the changed paths can affect
#   crates/ward-parity/findings.sh build <rev> <out> build the `ward` of a commit into <out>
#   crates/ward-parity/findings.sh parity <out>     build the comparing program into <out>
#
# <language>: java kotlin typescript javascript python swift rust csharp android openapi secrets build
# WARD_FINDINGS_DIR (default target/findings) holds the builds; WARD_BASE_BINARY, WARD_HEAD_BINARY and
# WARD_PARITY_BINARY name programs that are already built.
set -eu

all="java kotlin typescript javascript python swift rust csharp android openapi secrets build"

# The languages one changed path can affect. testdata/ is analysed by both binaries alike, so it
# changes no comparison; a path under crates/ that is not listed counts for every language.
languages_of() {
  case $1 in
    crates/ward-parity/findings.sh|crates/ward-parity/src/findings/*|.github/workflows/findings.yml) echo "$all" ;;
    crates/ward-parity/*|crates/ward-architecture/*|crates/ward-compat/*|crates/ward-regex-parity/*) ;;
    crates/*/tests/*|*.md) ;;
    crates/ward-cli/resources/rules/secrets/*) echo secrets ;;
    crates/ward-lang-jvm/*) echo "java kotlin" ;;
    crates/ward-lang-node/*|crates/ward-frontend-node/*) echo "typescript javascript" ;;
    crates/ward-lang-python/*) echo python ;;
    crates/ward-lang-swift/*) echo swift ;;
    crates/ward-lang-rust/*) echo rust ;;
    crates/ward-lang-csharp/*) echo csharp ;;
    crates/ward-lang-openapi/*) echo openapi ;;
    crates/ward-lang-android/*) echo android ;;
    crates/ward-native-gates/*) echo "secrets build" ;;
    crates/*|Cargo.toml|Cargo.lock|rust-toolchain.toml) echo "$all" ;;
  esac
}

affected() {
  found=" "
  while read -r path || [ -n "$path" ]; do
    for language in $(languages_of "$path"); do found="$found$language "; done
  done
  for language in $all; do
    case $found in *" $language "*) echo "$language" ;; esac
  done
}

if [ "${1:-}" = affected ]; then affected; exit 0; fi

root=$(git rev-parse --show-toplevel)
cache=${WARD_FINDINGS_DIR:-$root/target/findings}
mkdir -p "$cache/bin"
cache=$(cd "$cache" && pwd)

# One profile for both binaries: release without fat LTO, which takes twice as long to link.
# Each source directory has a target directory of its own: cargo takes a source older than an artifact
# as built, so a target shared by two directories gives a binary of the other one's sources.
cargo_compare() { # cargo_compare <source dir> <target dir> <package>
  (cd "$1" && CARGO_TARGET_DIR="$2" cargo build --locked -p "$3" --profile compare \
    --config 'profile.compare.inherits="release"' \
    --config 'profile.compare.lto=false' \
    --config 'profile.compare.codegen-units=16' \
    --config 'profile.compare.incremental=false') >&2
}

checkout() { # checkout <rev> <dir>
  if [ -e "$2/.git" ]; then
    git -C "$2" checkout --quiet --force --detach "$1"
  else
    git -C "$root" worktree prune
    git -C "$root" worktree add --quiet --force --detach "$2" "$1"
  fi
}

# Builds the `ward` of a commit; a commit built before is not built again.
build_revision() { # build_revision <sha> <side>
  side=${WARD_FINDINGS_SIDE:-$2}
  binary="$cache/bin/ward-$1"
  if [ ! -x "$binary" ]; then
    echo "building ward of $1" >&2
    checkout "$1" "$cache/src-$side"
    cargo_compare "$cache/src-$side" "$cache/target-$side" ward-cli
    cp "$cache/target-$side/compare/ward" "$binary"
  fi
  echo "$binary"
}

commit() { git -C "$root" rev-parse --verify --quiet "$1^{commit}" || { echo "no commit $1" >&2; exit 2; }; }

if [ "${1:-}" = parity ]; then
  target=$cache/target-work
  cargo_compare "$root" "$target" ward-parity
  cp "$target/compare/ward-parity" "$2"
  exit 0
fi

if [ "${1:-}" = build ]; then
  sha=$(commit "$2")
  binary=$(build_revision "$sha" base)
  cp "$binary" "$3"
  exit 0
fi

base=""
head=""
source=""
languages=""
while [ $# -gt 0 ]; do
  case $1 in
    --base) base=$2; shift 2 ;;
    --head) head=$2; shift 2 ;;
    --source) source=$2; shift 2 ;;
    -*) echo "unknown option $1" >&2; exit 2 ;;
    *) case " $all " in *" $1 "*) languages="$languages $1" ;; *) echo "unknown language $1; one of $all" >&2; exit 2 ;; esac; shift ;;
  esac
done
[ -n "$languages" ] || { echo "name a language: $all" >&2; exit 2; }

if [ -z "$base" ]; then
  base=$(git -C "$root" for-each-ref --format='%(refname:short)' 'refs/remotes/origin/[0-9]*.[0-9]*.[0-9]*' --sort=-version:refname | head -1)
  [ -n "$base" ] || { echo "no origin/x.y.z branch: name one with --base" >&2; exit 2; }
fi
started=$(date +%s)
change=$root
if [ -n "$head" ]; then
  head_sha=$(commit "$head")
  checkout "$head_sha" "$cache/change"
  change=$cache/change
fi
base_sha=$(git -C "$change" merge-base "$(commit "$base")" HEAD)

base_binary=${WARD_BASE_BINARY:-$(build_revision "$base_sha" base)}
if [ -n "${WARD_HEAD_BINARY:-}" ]; then
  head_binary=$WARD_HEAD_BINARY
elif [ -n "$head" ]; then
  head_binary=$(build_revision "$head_sha" head)
else
  cargo_compare "$root" "$cache/target-work" ward-cli
  head_binary=$cache/target-work/compare/ward
fi
parity=${WARD_PARITY_BINARY:-}
if [ -z "$parity" ]; then
  cargo_compare "$root" "$cache/target-work" ward-parity
  parity=$cache/target-work/compare/ward-parity
fi

analysed=$change
if [ -n "$source" ]; then
  analysed=$cache/source
  rm -rf "$analysed"
  mkdir -p "$analysed"
  git -C "$root" archive "$(commit "$source")" testdata crates | tar -x -C "$analysed"
fi

echo "base $base_sha, change ${head_sha:-the working copy}, sources ${source:-of the change}; ready after $(($(date +%s) - started)) s" >&2
# The Rust fixture cases are checked outside the repository, with its toolchain all the same.
if command -v rustup >/dev/null 2>&1; then
  RUSTUP_TOOLCHAIN=$(cd "$root" && rustup show active-toolchain | cut -d' ' -f1)
  export RUSTUP_TOOLCHAIN
fi
status=0
for language in $languages; do
  "$parity" findings --reference "$base_binary" --candidate "$head_binary" --language "$language" \
    --source "$analysed" --repo "$change" --base "$base_sha" || status=$?
  echo "$language compared after $(($(date +%s) - started)) s" >&2
done
exit $status
