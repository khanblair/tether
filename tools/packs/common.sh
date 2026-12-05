#!/usr/bin/env bash
# Shared download and metadata logic for runtime pack builders.
set -euo pipefail

PACK_TOOLS_DIR="$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(CDPATH= cd -- "$PACK_TOOLS_DIR/../.." && pwd)"
RUNTIMES_ROOT="${RUNTIMES_ROOT:-$REPO_ROOT/runtimes}"
PINS_FILE="${TETHER_PACK_PINS:-$PACK_TOOLS_DIR/pins.json}"

# Prints one line: url|sha256|version|programs|kind|entry|mounts JSON|env JSON.
# Values never contain a pipe, so empty fields survive the split.
pack_pin() {
  local name="$1"
  python3 - "$PINS_FILE" "$name" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as stream:
    pins = json.load(stream)
pin = pins[sys.argv[2]]
fields = [
    pin["url"],
    pin["sha256"],
    pin["version"],
    ",".join(pin["programs"]),
    pin.get("kind", "wasm"),
    pin.get("entry", ""),
    json.dumps(pin.get("mounts", []), sort_keys=True, separators=(",", ":")),
    json.dumps(pin.get("env", {}), sort_keys=True, separators=(",", ":")),
]
print("|".join(fields))
PY
}

# Downloads one URL to a file. Tests replace curl with TETHER_PACK_FETCH, a command
# that takes the URL and the output path. Production uses HTTPS-only curl.
fetch_pack() {
  local url="$1" output="$2"
  if [ -n "${TETHER_PACK_FETCH:-}" ]; then
    "$TETHER_PACK_FETCH" "$url" "$output"
  else
    curl --fail --location --proto '=https' --tlsv1.2 --output "$output" "$url"
  fi
}

hash_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}

# Refuses every zip entry that is unsafe, then extracts the entry module as
# <work>/<wasm name> and each mounted folder under <work>/.
extract_zip() {
  local archive="$1" work="$2" entry="$3" wasm_name="$4" mounts_json="$5"
  python3 - "$archive" "$work" "$entry" "$wasm_name" "$mounts_json" <<'PY'
import json
import os
import re
import sys
import zipfile

archive_path, work, entry, wasm_name, mounts_json = sys.argv[1:6]
LIMIT = 200 * 1024 * 1024
mounts = [mount["path"] for mount in json.loads(mounts_json)]


def refuse(message):
    raise SystemExit(f"pack zip refused: {message}")


def check_name(name):
    if "\\" in name or "\0" in name:
        refuse(f"unsafe name {name!r}")
    if name.startswith("/") or re.match(r"^[A-Za-z]:", name):
        refuse(f"absolute name {name!r}")
    parts = name.rstrip("/").split("/")
    if any(part in ("", ".", "..") for part in parts):
        refuse(f"unsafe name {name!r}")


with zipfile.ZipFile(archive_path) as archive:
    infos = archive.infolist()
    by_name = {}
    total = 0
    for info in infos:
        check_name(info.filename)
        if info.filename in by_name:
            refuse(f"duplicate name {info.filename!r}")
        by_name[info.filename] = info
        if (info.external_attr >> 16) & 0o170000 == 0o120000:
            refuse(f"symlink {info.filename!r}")
        total += info.file_size
        if total > LIMIT:
            refuse("uncompressed total is over 200 MB")
    entry_info = by_name.get(entry)
    if entry_info is None or entry_info.is_dir():
        refuse(f"entry {entry!r} is missing")
    for mount in mounts:
        if not any(name.startswith(mount + "/") and not info.is_dir()
                   for name, info in by_name.items()):
            refuse(f"mount folder {mount!r} is missing")
    selected = [
        info for info in infos
        if not info.is_dir() and (
            info.filename == entry
            or any(info.filename.startswith(mount + "/") for mount in mounts))
    ]
    written = 0
    for info in selected:
        if info.filename == entry:
            destination = os.path.join(work, wasm_name)
        else:
            destination = os.path.join(work, *info.filename.split("/"))
        os.makedirs(os.path.dirname(destination), exist_ok=True)
        with archive.open(info) as source, open(destination, "xb") as target:
            while True:
                chunk = source.read(1 << 20)
                if not chunk:
                    break
                written += len(chunk)
                if written > LIMIT:
                    refuse("uncompressed total is over 200 MB")
                target.write(chunk)
PY
}

write_metadata() {
  local output="$1" name="$2" version="$3" url="$4" sha256="$5" programs="$6"
  local mounts_json="$7" env_json="$8"
  python3 - "$output" "$name" "$version" "$url" "$sha256" "$programs" "$mounts_json" "$env_json" <<'PY'
import json
import sys

output, name, version, url, sha256, programs, mounts_json, env_json = sys.argv[1:9]
metadata = {
    "id": name,
    "version": version,
    "source_url": url,
    "source_sha256": sha256,
    "programs": programs.split(","),
}
mounts = json.loads(mounts_json)
if mounts:
    metadata["mounts"] = mounts
env = json.loads(env_json)
if env:
    metadata["env"] = env
with open(output, "w", encoding="utf-8") as stream:
    json.dump(metadata, stream, indent=2, sort_keys=True)
    stream.write("\n")
PY
}

# Fetches and checks the upstream file, then lays out the pack inside <work>.
stage_pack() {
  local name="$1" work="$2" url="$3" sha256="$4" version="$5" programs="$6"
  local kind="$7" entry="$8" mounts_json="$9" env_json="${10}"
  if [ "$kind" = "zip" ]; then
    fetch_pack "$url" "$work/archive.zip" || return 1
    check_sha256 "$work/archive.zip" "$sha256" "$name" || return 1
    extract_zip "$work/archive.zip" "$work" "$entry" "$name.wasm" "$mounts_json" || return 1
    rm -f "$work/archive.zip"
  else
    fetch_pack "$url" "$work/$name.wasm" || return 1
    check_sha256 "$work/$name.wasm" "$sha256" "$name" || return 1
  fi
  write_metadata "$work/metadata.json" "$name" "$version" "$url" "$sha256" "$programs" \
    "$mounts_json" "$env_json" || return 1
}

check_sha256() {
  local actual
  actual="$(hash_file "$1")" || return 1
  if [ "$actual" != "$2" ]; then
    echo "pack $3 download hash mismatch" >&2
    return 1
  fi
}

download_pack() {
  local name="$1" line
  line="$(pack_pin "$name")" || return 2
  local url sha256 version programs kind entry mounts_json env_json
  IFS='|' read -r url sha256 version programs kind entry mounts_json env_json <<<"$line"
  if [ "$url" = "UNPINNED" ] || [ "$sha256" = "UNPINNED" ]; then
    echo "pack $name is UNPINNED; add its upstream URL and SHA-256 to $PINS_FILE" >&2
    return 2
  fi
  case "$sha256" in
    (????????????????????????????????????????????????????????????????) ;;
    (*) echo "pack $name has an invalid SHA-256 pin" >&2; return 2 ;;
  esac

  local target_dir="$RUNTIMES_ROOT/$name"
  mkdir -p "$target_dir"
  local work status=0
  work="$(mktemp -d "$target_dir/.work.XXXXXX")"
  stage_pack "$name" "$work" "$url" "$sha256" "$version" "$programs" \
    "$kind" "$entry" "$mounts_json" "$env_json" || status=$?
  if [ "$status" -eq 0 ]; then
    # Replace the old pack files, so a stale support file cannot stay in a mounted folder.
    local item
    for item in "$work"/*; do
      rm -rf "$target_dir/${item##*/}"
      mv "$item" "$target_dir/" || status=$?
    done
  fi
  rm -rf "$work"
  if [ "$status" -ne 0 ]; then
    return "$status"
  fi
  echo "built $target_dir/$name.wasm"
}
