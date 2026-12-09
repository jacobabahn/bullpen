#!/bin/sh
set -e
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
spock=${SPOCK:-spock}
cd "$here"
"$spock" check acp_mirror.spock --quiet
[ "$1" = "--traces" ] || exit 0
out=${2:-$(mktemp -d)}
BULLPEN_SPOCK_TRACES=$out python3 "$root/tests/run.py" test_acp
for f in $(find "$out" -name '*.jsonl' | sort); do
  if "$spock" trace trace.spock "$f" --model trace >/dev/null 2>&1; then
    echo "match    ${f#$out/}"
  else
    echo "diverges ${f#$out/}"
  fi
done
