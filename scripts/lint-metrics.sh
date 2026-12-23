#!/usr/bin/env bash
# Enforce the 200-line file cap with a shrinking baseline.
# New Rust files must be <= 200 lines. Existing oversized files may not grow.
# When an oversized file drops to <= 200, it must leave the baseline.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
baseline="${VD_LINT_BASELINE:-$root/scripts/lint-metrics-baseline.txt}"
max_lines="${VD_LINT_MAX_LINES:-200}"
scan_root="${VD_LINT_SCAN_ROOT:-$root}"

if [[ ! -f "$baseline" ]]; then
  echo "missing baseline: $baseline" >&2
  exit 1
fi

python3 - "$scan_root" "$baseline" "$max_lines" <<'PY'
import sys
from pathlib import Path

scan_root = Path(sys.argv[1])
baseline_path = Path(sys.argv[2])
max_lines = int(sys.argv[3])

def skip(path: Path) -> bool:
    parts = set(path.parts)
    return bool(parts & {"target", "target-linux-amd64", "target-linux-amd64-cuda", "target-windows-gnu", "node_modules", ".git"})

current = {}
for path in scan_root.rglob("*.rs"):
    if skip(path):
        continue
    rel = path.relative_to(scan_root).as_posix()
    current[rel] = sum(1 for _ in path.open(encoding="utf-8", errors="ignore"))

baseline = {}
for raw in baseline_path.read_text(encoding="utf-8").splitlines():
    line = raw.strip()
    if not line or line.startswith("#"):
        continue
    count, rel = line.split(None, 1)
    baseline[rel] = int(count)

errors = []
for rel, lines in sorted(current.items()):
    if lines <= max_lines:
        if rel in baseline:
            errors.append(f"{rel}: {lines} lines is within {max_lines}; remove it from the baseline")
        continue
    if rel not in baseline:
        errors.append(f"{rel}: {lines} lines exceeds {max_lines} and is not in the baseline")
        continue
    allowed = baseline[rel]
    if lines > allowed:
        errors.append(f"{rel}: {lines} lines grew past baseline {allowed}")
    elif lines < allowed:
        errors.append(f"{rel}: {lines} lines shrank below baseline {allowed}; update the baseline")

for rel in sorted(baseline):
    if rel not in current:
        errors.append(f"{rel}: baseline entry has no matching file")

if errors:
    print("lint-metrics failed:", file=sys.stderr)
    for err in errors:
        print(f"  {err}", file=sys.stderr)
    sys.exit(1)

print(f"lint-metrics: {sum(1 for n in current.values() if n > max_lines)} files over {max_lines} (ratchet ok)")
PY
