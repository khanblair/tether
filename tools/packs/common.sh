#!/usr/bin/env bash
# Shared download and metadata logic for runtime pack builders.
set -euo pipefail

PACK_TOOLS_DIR="$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(CDPATH= cd -- "$PACK_TOOLS_DIR/../.." && pwd)"
RUNTIMES_ROOT="${RUNTIMES_ROOT:-$REPO_ROOT/runtimes}"
PINS_FILE="$PACK_TOOLS_DIR/pins.json"

pack_pin() {
  local name="$1"
  python3 - "$PINS_FILE" "$name" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as stream:
    pins = json.load(stream)
pin = pins[sys.argv[2]]
print(pin["url"])
print(pin["sha256"])
print(pin["version"])
print(",".join(pin["programs"]))
PY
}

download_pack() {
  local name="$1" url sha256 version programs
  mapfile -t pin < <(pack_pin "$name")
  url="${pin[0]}"
  sha256="${pin[1]}"
  version="${pin[2]}"
  programs="${pin[3]}"
  if [ "$url" = "UNPINNED" ] || [ "$sha256" = "UNPINNED" ]; then
    echo "pack $name is UNPINNED; add its upstream URL and SHA-256 to $PINS_FILE" >&2
    return 2
  fi
  case "$sha256" in
    (????????????????????????????????????????????????????????????????) ;;
    (*) echo "pack $name has an invalid SHA-256 pin" >&2; return 2 ;;
  esac

  local target_dir="$RUNTIMES_ROOT/$name"
  local target="$target_dir/$name.wasm"
  local temporary
  mkdir -p "$target_dir"
  temporary="$(mktemp "$target_dir/.download.XXXXXX")"
  trap 'rm -f "$temporary"' RETURN
  curl --fail --location --proto '=https' --tlsv1.2 --output "$temporary" "$url"
  local actual
  if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "$temporary" | awk '{print $1}')"
  else
    actual="$(shasum -a 256 "$temporary" | awk '{print $1}')"
  fi
  if [ "$actual" != "$sha256" ]; then
    echo "pack $name download hash mismatch" >&2
    return 1
  fi
  mv "$temporary" "$target"
  python3 - "$target_dir/metadata.json" "$name" "$version" "$url" "$sha256" "$programs" <<'PY'
import json
import sys

metadata = {
    "id": sys.argv[2],
    "version": sys.argv[3],
    "source_url": sys.argv[4],
    "source_sha256": sys.argv[5],
    "programs": sys.argv[6].split(","),
}
with open(sys.argv[1], "w", encoding="utf-8") as stream:
    json.dump(metadata, stream, indent=2, sort_keys=True)
    stream.write("\n")
PY
  echo "built $target"
}
