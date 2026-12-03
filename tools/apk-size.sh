#!/usr/bin/env bash
# Shows what is inside an APK or AAB, part by part, and checks its size against a baseline (P12-02).
#
# Usage:
#   tools/apk-size.sh <file>                      print the size table
#   tools/apk-size.sh <file> --name <key> --baseline <json> [--max-growth <percent>] [--max-bytes <bytes>]
#                                                 also fail when the file grew too much (default 10)
#   tools/apk-size.sh --write-baseline <json> <key>=<file> ...
#                                                 record the sizes of the given files
#   tools/apk-size.sh --self-test                 run the checks of this script
#
# The table is Markdown, so CI can append it to the job summary. Sizes are bytes in the zip
# ("in the file") and after unzipping ("on disk"); 1 MB here is 1,048,576 bytes.
set -euo pipefail

self="$0"

report() {
  python3 - "$@" <<'PY'
import json, os, sys, zipfile

MB = 1048576


def part(name):
    if name.startswith("base/"):
        name = name[len("base/"):]
    if name.startswith("lib/"):
        return "/".join(name.split("/")[:2])
    if name.endswith(".dex"):
        return "dex"
    if name in ("resources.arsc", "resources.pb"):
        return "resources table"
    for prefix in ("res/", "assets/"):
        if name.startswith(prefix):
            return prefix
    if name.startswith(("META-INF/", "BUNDLE-METADATA/")):
        return "signing and metadata"
    return "other"


def table(path):
    totals = {}
    with zipfile.ZipFile(path) as archive:
        for info in archive.infolist():
            row = totals.setdefault(part(info.filename), [0, 0])
            row[0] += info.compress_size
            row[1] += info.file_size
    lines = ["| Part | In the file | On disk |", "|---|---|---|"]
    for key, (small, big) in sorted(totals.items(), key=lambda item: -item[1][0]):
        lines.append(f"| {key} | {small / MB:.2f} MB | {big / MB:.2f} MB |")
    size = os.path.getsize(path)
    lines.append(f"| **File size** | **{size / MB:.2f} MB** | |")
    return "\n".join(lines), size


def check(path, size, key, baseline_path, limit, max_bytes):
    if max_bytes is not None and size > max_bytes:
        print(
            f"ERROR: {os.path.basename(path)} is {size} bytes, over the "
            f"{max_bytes} byte cap."
        )
        return 1
    with open(baseline_path) as handle:
        baseline = json.load(handle)
    if key not in baseline:
        print(f"ERROR: no baseline for '{key}' in {baseline_path}. Record one with --write-baseline.")
        return 1
    base = baseline[key]
    growth = 100.0 * (size - base) / base
    line = f"{key}: {size / MB:.2f} MB, baseline {base / MB:.2f} MB, {growth:+.1f}%"
    if growth > limit:
        print(f"ERROR: {line}, over the {limit:g}% limit. Find what grew, or record a new baseline on purpose.")
        return 1
    print(f"OK: {line}")
    return 0


def main(argv):
    if argv and argv[0] == "--write-baseline":
        target, pairs = argv[1], argv[2:]
        sizes = {}
        for pair in pairs:
            key, _, file = pair.partition("=")
            sizes[key] = os.path.getsize(file)
        with open(target, "w") as handle:
            json.dump(sizes, handle, indent=2, sort_keys=True)
            handle.write("\n")
        print(f"Wrote {len(sizes)} baselines to {target}")
        return 0
    path, options = argv[0], argv[1:]
    name = baseline = None
    limit = 10.0
    max_bytes = None
    while options:
        if len(options) < 2:
            print(f"missing value for {options[0]}")
            return 2
        flag, value, options = options[0], options[1], options[2:]
        if flag == "--name":
            name = value
        elif flag == "--baseline":
            baseline = value
        elif flag == "--max-growth":
            limit = float(value)
        elif flag == "--max-bytes":
            max_bytes = int(value)
        else:
            print(f"unknown option {flag}")
            return 2
    if not os.path.isfile(path):
        print(f"ERROR: APK or AAB file not found: {path}")
        return 1
    text, size = table(path)
    print(f"### {os.path.basename(path)}\n\n{text}\n")
    if name and baseline:
        return check(path, size, name, baseline, limit, max_bytes)
    if max_bytes is not None and size > max_bytes:
        return check(path, size, "file", "/dev/null", limit, max_bytes)
    return 0


sys.exit(main(sys.argv[1:]))
PY
}

self_test() {
  local dir; dir="$(mktemp -d)"
  trap 'rm -rf "$dir"' RETURN
  python3 - "$dir" <<'PY'
import os, sys, zipfile
d = sys.argv[1]
MB = 1048576
def make(name, parts):
    with zipfile.ZipFile(os.path.join(d, name), "w", zipfile.ZIP_STORED) as z:
        for entry, size in parts:
            z.writestr(entry, os.urandom(size))
make("base.apk", [("lib/arm64-v8a/libcore.so", 20 * MB), ("classes.dex", 2 * MB)])
make("plus1.apk", [("lib/arm64-v8a/libcore.so", 21 * MB), ("classes.dex", 2 * MB)])
make("plus5.apk", [("lib/arm64-v8a/libcore.so", 25 * MB), ("classes.dex", 2 * MB)])
make("smaller.apk", [("lib/arm64-v8a/libcore.so", 10 * MB), ("classes.dex", 2 * MB)])
make("app.aab", [("base/lib/x86_64/libcore.so", MB), ("base/dex/classes.dex", MB), ("BUNDLE-METADATA/a", 10)])
PY
  "$self" --write-baseline "$dir/b.json" "k=$dir/base.apk" >/dev/null
  "$self" "$dir/base.apk" --name k --baseline "$dir/b.json" >/dev/null || { echo "FAIL: same size should pass"; return 1; }
  "$self" "$dir/plus1.apk" --name k --baseline "$dir/b.json" >/dev/null || { echo "FAIL: +1 MB should pass"; return 1; }
  "$self" "$dir/smaller.apk" --name k --baseline "$dir/b.json" >/dev/null || { echo "FAIL: smaller should pass"; return 1; }
  if "$self" "$dir/plus5.apk" --name k --baseline "$dir/b.json" >/dev/null; then echo "FAIL: +5 MB should fail"; return 1; fi
  if "$self" "$dir/base.apk" --name missing --baseline "$dir/b.json" >/dev/null; then echo "FAIL: a missing key should fail"; return 1; fi
  base_size="$(stat -f '%z' "$dir/base.apk" 2>/dev/null || stat -c '%s' "$dir/base.apk")"
  smaller_size="$(stat -f '%z' "$dir/smaller.apk" 2>/dev/null || stat -c '%s' "$dir/smaller.apk")"
  "$self" "$dir/smaller.apk" --max-bytes "$base_size" >/dev/null || { echo "FAIL: a file under the cap should pass"; return 1; }
  "$self" "$dir/base.apk" --max-bytes "$base_size" >/dev/null || { echo "FAIL: a file at the cap should pass"; return 1; }
  if "$self" "$dir/base.apk" --max-bytes "$((smaller_size - 1))" >/dev/null; then echo "FAIL: an over-cap file should fail"; return 1; fi
  if "$self" "$dir/missing.apk" --max-bytes "$base_size" >/dev/null; then echo "FAIL: a missing file should fail"; return 1; fi
  "$self" "$dir/app.aab" | grep -q "lib/x86_64" || { echo "FAIL: the AAB table should group lib/x86_64"; return 1; }
  "$self" "$dir/app.aab" | grep -q "signing and metadata" || { echo "FAIL: the AAB table should group the metadata"; return 1; }
  echo "apk-size self-test: ok"
}

case "${1:-}" in
  --self-test) self_test ;;
  "") echo "usage: tools/apk-size.sh <file> [--name <key> --baseline <json> [--max-growth <percent>] [--max-bytes <bytes>]]" >&2; exit 2 ;;
  *) report "$@" ;;
esac
