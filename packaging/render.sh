#!/bin/sh
# Fills the Homebrew formula and the Scoop manifest with the version and the checksums of a release.
# It writes <output dir>/homebrew/Formula/ward.rb and <output dir>/scoop/bucket/ward.json, or nothing.
#
#   packaging/render.sh <version> <directory with the .sha256 files> <output dir>
set -eu

fail() {
  echo "render: $*" >&2
  exit 1
}

[ $# -eq 3 ] || fail "usage: $0 <version> <directory with the .sha256 files> <output dir>"
version=$1
checksums=$2
out=$3
here=$(cd "$(dirname "$0")" && pwd)

case "$version" in
  *[!0-9.]*) fail "not a version x.y.z: $version" ;;
esac
printf '%s' "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || fail "not a version x.y.z: $version"

# Prints the digest of <archive>, read from <archive>.sha256: `<hash>  <archive>`, CRLF for Windows.
digest() {
  [ -f "$checksums/$1.sha256" ] || fail "missing $checksums/$1.sha256"
  line=$(tr -d '\r' < "$checksums/$1.sha256")
  hash=${line%% *}
  # Every digit by name: in the shell of macOS the range a-f holds capital letters too.
  case "$hash" in
    *[!0123456789abcdef]*) fail "$1.sha256 holds no sha-256 in lowercase hex digits" ;;
  esac
  [ "${#hash}" -eq 64 ] || fail "$1.sha256 holds no sha-256 in lowercase hex digits"
  [ "$line" = "$hash  $1" ] || fail "$1.sha256 is not the checksum of $1"
  printf '%s' "$hash"
}

macos_aarch64=$(digest ward-macos-aarch64.tar.gz)
macos_x86_64=$(digest ward-macos-x86_64.tar.gz)
linux_aarch64=$(digest ward-linux-aarch64.tar.gz)
linux_x86_64=$(digest ward-linux-x86_64.tar.gz)
windows_x86_64=$(digest ward-windows-x86_64.zip)
windows_aarch64=$(digest ward-windows-aarch64.zip)

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT INT TERM

# render <template> <file>
render() {
  sed -e "s/@VERSION@/$version/g" \
    -e "s/@SHA256_MACOS_AARCH64@/$macos_aarch64/g" \
    -e "s/@SHA256_MACOS_X86_64@/$macos_x86_64/g" \
    -e "s/@SHA256_LINUX_AARCH64@/$linux_aarch64/g" \
    -e "s/@SHA256_LINUX_X86_64@/$linux_x86_64/g" \
    -e "s/@SHA256_WINDOWS_X86_64@/$windows_x86_64/g" \
    -e "s/@SHA256_WINDOWS_AARCH64@/$windows_aarch64/g" \
    "$here/$1" > "$work/$2"
  ! grep -E '@[A-Z0-9_]+@' "$work/$2" >&2 || fail "$1 keeps a placeholder"
}

render homebrew/ward.rb.template ward.rb
render scoop/ward.json.template ward.json

mkdir -p "$out/homebrew/Formula" "$out/scoop/bucket"
cp "$work/ward.rb" "$out/homebrew/Formula/ward.rb"
cp "$work/ward.json" "$out/scoop/bucket/ward.json"
