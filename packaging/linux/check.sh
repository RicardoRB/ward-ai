#!/bin/sh
# Installs a Ward package, runs it, removes it and checks that no file is left. It changes the system
# it runs on: run it as root in a throwaway container.
#
#   packaging/linux/check.sh <deb|rpm> <package file> <version>
set -eu

[ $# -eq 3 ] || { echo "usage: $0 <deb|rpm> <package file> <version>" >&2; exit 2; }
format=$1
package=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
version=$3
case "$format" in
  deb | rpm) ;;
  *) echo "unsupported format: $format" >&2; exit 2 ;;
esac

fail() {
  echo "check: $*" >&2
  exit 1
}

# Every path outside the folders that change on their own.
files() {
  find / \( -path /proc -o -path /sys -o -path /dev -o -path /run -o -path /tmp -o -path /var \) -prune \
    -o -print | LC_ALL=C sort
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT INT TERM

# The Debian image drops /usr/share/doc on install, which a normal system does not.
if [ "$format" = deb ]; then
  rm -f /etc/dpkg/dpkg.cfg.d/docker
fi

files > "$work/before"

case "$format" in
  deb) apt-get install -y "$package" ;;
  rpm) dnf install -y --disablerepo='*' "$package" ;;
esac

# Fedora finds it through /usr/sbin, a link to /usr/bin.
[ "$(readlink -f "$(command -v ward)")" = /usr/bin/ward ] || fail "ward on the PATH is not /usr/bin/ward"
out=$(ward --version)
echo "$out"
[ "$out" = "ward $version" ] || fail "expected version $version, got $out"
for file in LICENSE NOTICE THIRD-PARTY-LICENSES; do
  [ -s "/usr/share/doc/ward/$file" ] || fail "/usr/share/doc/ward/$file is missing or empty"
done
marker=$(cat /usr/share/ward/package)
[ "$marker" = "$format" ] || fail "/usr/share/ward/package says '$marker', not '$format'"

case "$format" in
  deb) apt-get remove -y ward ;;
  rpm) dnf remove -y --disablerepo='*' ward ;;
esac

files > "$work/after"
# Fedora has no diff. A line with no indent is a path that is gone, an indented one is left over.
changes=$(LC_ALL=C comm -3 "$work/before" "$work/after")
[ -z "$changes" ] || fail "removing the package changed these paths:
$changes"
echo "check: $format installs, runs and leaves no file"
