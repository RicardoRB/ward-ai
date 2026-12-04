#!/bin/sh
# Proves that the JSON check catches a candidate that differs from the reference: the candidate is
# a wrapper around the jar that turns one line number of the output into another.
# Usage: altered-candidate.sh <path to ward.jar>   (run from the repository root)
set -eu
jar=$1
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
parity=${PARITY:-$root/crates/ward-parity/target/release/ward-parity}
wrapper=$(mktemp)
trap 'rm -f "$wrapper"' EXIT
cat > "$wrapper" <<EOF
#!/bin/sh
java -jar "$jar" "\$@" | sed 's/"line":\([0-9]*\)/"line":9\1/'
EOF
chmod +x "$wrapper"
if out=$("$parity" json --reference "java -jar $jar" --candidate "$wrapper" \
    --projects "$here/../projects.txt" --intended "$here/../intended-differences.txt" 2>&1); then
  echo "the altered candidate was not caught" >&2
  echo "$out" >&2
  exit 1
fi
echo "$out" | grep -q '^DIFFERENT' || { echo "no DIFFERENT line in the report" >&2; echo "$out" >&2; exit 1; }
echo "$out" | grep DIFFERENT | head -3
echo "altered candidate caught"
