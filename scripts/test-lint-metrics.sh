#!/usr/bin/env bash
# Unit + e2e checks for scripts/lint-metrics.sh
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
checker="$root/scripts/lint-metrics.sh"
tmpdir="$(mktemp -d)"
trap 'rm -rf "$tmpdir"' EXIT

fail() {
  echo "FAIL: $*" >&2
  exit 1
}

write_rs() {
  local path="$1"
  local lines="$2"
  mkdir -p "$(dirname "$path")"
  python3 - "$path" "$lines" <<'PY'
import sys
from pathlib import Path
path = Path(sys.argv[1])
n = int(sys.argv[2])
path.write_text("".join(f"// line {i}\n" for i in range(n)), encoding="utf-8")
PY
}

# --- unit: new file over 200 fails ---
scan="$tmpdir/unit-new"
mkdir -p "$scan"
write_rs "$scan/src/ok.rs" 10
write_rs "$scan/src/big.rs" 201
printf '# empty\n' > "$tmpdir/empty-baseline.txt"
if VD_LINT_SCAN_ROOT="$scan" VD_LINT_BASELINE="$tmpdir/empty-baseline.txt" "$checker" >/dev/null 2>"$tmpdir/err.txt"; then
  fail "new 201-line file should fail"
fi
grep -q "src/big.rs" "$tmpdir/err.txt" || fail "expected big.rs in error"

# --- unit: baseline file may not grow ---
scan="$tmpdir/unit-grow"
mkdir -p "$scan"
write_rs "$scan/src/legacy.rs" 251
printf '250 src/legacy.rs\n' > "$tmpdir/grow-baseline.txt"
if VD_LINT_SCAN_ROOT="$scan" VD_LINT_BASELINE="$tmpdir/grow-baseline.txt" "$checker" >/dev/null 2>"$tmpdir/err.txt"; then
  fail "grown baseline file should fail"
fi
grep -q "grew past baseline" "$tmpdir/err.txt" || fail "expected grow error"

# --- unit: shrink requires baseline update ---
scan="$tmpdir/unit-shrink"
mkdir -p "$scan"
write_rs "$scan/src/legacy.rs" 220
printf '250 src/legacy.rs\n' > "$tmpdir/shrink-baseline.txt"
if VD_LINT_SCAN_ROOT="$scan" VD_LINT_BASELINE="$tmpdir/shrink-baseline.txt" "$checker" >/dev/null 2>"$tmpdir/err.txt"; then
  fail "shrunk baseline file should require update"
fi
grep -q "update the baseline" "$tmpdir/err.txt" || fail "expected shrink error"

# --- unit: drop to 200 requires baseline removal ---
scan="$tmpdir/unit-drop"
mkdir -p "$scan"
write_rs "$scan/src/legacy.rs" 200
printf '250 src/legacy.rs\n' > "$tmpdir/drop-baseline.txt"
if VD_LINT_SCAN_ROOT="$scan" VD_LINT_BASELINE="$tmpdir/drop-baseline.txt" "$checker" >/dev/null 2>"$tmpdir/err.txt"; then
  fail "file at 200 should leave the baseline"
fi
grep -q "remove it from the baseline" "$tmpdir/err.txt" || fail "expected drop error"

# --- unit: matching baseline passes ---
scan="$tmpdir/unit-ok"
mkdir -p "$scan"
write_rs "$scan/src/ok.rs" 12
write_rs "$scan/src/legacy.rs" 250
printf '250 src/legacy.rs\n' > "$tmpdir/ok-baseline.txt"
VD_LINT_SCAN_ROOT="$scan" VD_LINT_BASELINE="$tmpdir/ok-baseline.txt" "$checker" >/dev/null

# --- e2e: repo baseline matches current tree ---
"$checker"

echo "test-lint-metrics: ok"
