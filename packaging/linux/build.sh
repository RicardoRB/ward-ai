#!/bin/sh
# Makes ward-linux-<arch>.deb and .rpm, each with its .sha256, from a Linux release archive. Ward is
# not built again. Needs nfpm on the PATH.
#
#   packaging/linux/build.sh <version> <x86_64|aarch64> <archive.tar.gz> <output dir>
set -eu

[ $# -eq 4 ] || { echo "usage: $0 <version> <x86_64|aarch64> <archive.tar.gz> <output dir>" >&2; exit 2; }
version=$1
arch=$2
archive=$3
out=$4
case "$arch" in
  x86_64) goarch=amd64 ;;
  aarch64) goarch=arm64 ;;
  *) echo "unsupported architecture: $arch" >&2; exit 2 ;;
esac
here=$(cd "$(dirname "$0")" && pwd)

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT INT TERM
tar -xzf "$archive" -C "$stage" ward LICENSE NOTICE THIRD-PARTY-LICENSES
cp "$here/marker/deb" "$stage/marker-deb"
cp "$here/marker/rpm" "$stage/marker-rpm"

mkdir -p "$out"
for format in deb rpm; do
  package="ward-linux-$arch.$format"
  WARD_VERSION="$version" WARD_ARCH="$goarch" WARD_STAGE="$stage" \
    nfpm package --config "$here/nfpm.yaml" --packager "$format" --target "$out/$package"
  (cd "$out" && sha256sum "$package" > "$package.sha256")
done
