#!/usr/bin/env bash
# Build or verify the signed runtime pack manifest.
set -euo pipefail

PACK_TOOLS_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
REPO_ROOT="$(CDPATH= cd -- "$PACK_TOOLS_DIR/../.." && pwd)"
RUNTIMES_ROOT="${RUNTIMES_ROOT:-$REPO_ROOT/runtimes}"

build_manifest() {
  python3 - "$RUNTIMES_ROOT/manifest.json" "$RUNTIMES_ROOT" <<'PY'
import hashlib
import json
import os
import sys

output, root = sys.argv[1:]


def file_entry(relative, full):
    with open(full, "rb") as stream:
        data = stream.read()
    return {
        "path": relative,
        "size_bytes": len(data),
        "sha256": hashlib.sha256(data).hexdigest(),
    }


def mount_files(directory, mount):
    path = mount["path"]
    if (path.startswith("/") or "\\" in path or "\0" in path
            or ".." in path.split("/")):
        raise SystemExit(f"mount path rejected: {path}")
    base = os.path.join(directory, path)
    if os.path.islink(base) or not os.path.isdir(base):
        raise SystemExit(f"missing mount folder: {base}")
    entries = []
    for current, dirnames, filenames in os.walk(base):
        for name in dirnames + filenames:
            full = os.path.join(current, name)
            if os.path.islink(full):
                raise SystemExit(f"symlink in mount folder rejected: {full}")
            if name in filenames:
                relative = os.path.relpath(full, directory).replace(os.sep, "/")
                entries.append(file_entry(relative, full))
    return entries


packs = []
for name in sorted(os.listdir(root)):
    directory = os.path.join(root, name)
    metadata_path = os.path.join(directory, "metadata.json")
    wasm_path = os.path.join(directory, f"{name}.wasm")
    if not os.path.isfile(metadata_path):
        continue
    if not os.path.isfile(wasm_path):
        raise SystemExit(f"missing runtime module: {wasm_path}")
    with open(metadata_path, encoding="utf-8") as stream:
        metadata = json.load(stream)
    files = [file_entry(f"{name}.wasm", wasm_path)]
    mounts = metadata.get("mounts", [])
    for mount in mounts:
        files.extend(mount_files(directory, mount))
    files.sort(key=lambda entry: entry["path"])
    pack = {
        "id": name,
        "version": metadata["version"],
        "programs": metadata["programs"],
        "entry": f"{name}.wasm",
        "files": files,
    }
    if mounts:
        pack["mounts"] = [{"guest": mount["guest"], "path": mount["path"]}
                          for mount in mounts]
    if metadata.get("env"):
        pack["env"] = metadata["env"]
    packs.append(pack)
if not packs:
    raise SystemExit("no runtime packs found")
manifest = {"format": 1, "packs": packs}
temporary = output + ".tmp"
with open(temporary, "w", encoding="utf-8") as stream:
    json.dump(manifest, stream, separators=(",", ":"), sort_keys=True)
    stream.write("\n")
os.replace(temporary, output)
PY
}

key_der() {
  local output="$1"
  python3 - "$output" <<'PY'
import base64
import os
import sys

try:
    seed = base64.b64decode(os.environ["PACK_SIGNING_KEY"], validate=True)
except (KeyError, ValueError) as error:
    raise SystemExit(f"invalid PACK_SIGNING_KEY: {error}")
if len(seed) != 32:
    raise SystemExit("PACK_SIGNING_KEY must be a base64 Ed25519 seed")
der = bytes.fromhex("302e020100300506032b657004220420") + seed
with open(sys.argv[1], "wb") as stream:
    stream.write(der)
PY
}

public_key_der() {
  local output="$1"
  python3 - "$output" <<'PY'
import base64
import os
import sys

try:
    public = base64.b64decode(os.environ["PACK_PUBLIC_KEY"], validate=True)
except (KeyError, ValueError) as error:
    raise SystemExit(f"invalid PACK_PUBLIC_KEY: {error}")
if len(public) != 32:
    raise SystemExit("PACK_PUBLIC_KEY must be a base64 Ed25519 public key")
der = bytes.fromhex("302a300506032b6570032100") + public
with open(sys.argv[1], "wb") as stream:
    stream.write(der)
PY
}

verify_files() {
  python3 - "$1" "$RUNTIMES_ROOT" <<'PY'
import hashlib
import json
import os
import sys

with open(sys.argv[1], encoding="utf-8") as stream:
    manifest = json.load(stream)
root = sys.argv[2]
for pack in manifest["packs"]:
    for entry in pack["files"]:
        path = os.path.join(root, pack["id"], entry["path"])
        if not os.path.isfile(path):
            raise SystemExit(f"missing pack file: {path}")
        with open(path, "rb") as stream:
            data = stream.read()
        if len(data) != entry["size_bytes"]:
            raise SystemExit(f"pack file size mismatch: {path}")
        if hashlib.sha256(data).hexdigest() != entry["sha256"]:
            raise SystemExit(f"pack file hash mismatch: {path}")
PY
}

sign_manifest() {
  [ -n "${PACK_SIGNING_KEY:-}" ] || {
    echo "PACK_SIGNING_KEY is required to sign the manifest" >&2
    return 2
  }
  mkdir -p "$RUNTIMES_ROOT"
  build_manifest
  local temporary
  temporary="$(mktemp -d)"
  trap 'rm -rf "$temporary"' RETURN
  key_der "$temporary/key.der"
  openssl pkeyutl -sign -rawin -inkey "$temporary/key.der" -keyform DER \
    -in "$RUNTIMES_ROOT/manifest.json" -out "$RUNTIMES_ROOT/manifest.sig"
  openssl pkey -in "$temporary/key.der" -inform DER -pubout -outform DER \
    -out "$temporary/public.der" 2>/dev/null
  PACK_PUBLIC_KEY="$(python3 - "$temporary/public.der" <<'PY'
import base64
import sys
with open(sys.argv[1], "rb") as stream:
    der = stream.read()
print(base64.b64encode(der[-32:]).decode())
PY
)" verify_manifest
  rm -rf "$temporary"
  echo "signed $RUNTIMES_ROOT/manifest.json"
}

verify_manifest() {
  local public_key="${PACK_PUBLIC_KEY:-}"
  [ -n "$public_key" ] || {
    echo "PACK_PUBLIC_KEY is required to verify the manifest" >&2
    return 2
  }
  local temporary
  temporary="$(mktemp -d)"
  trap 'rm -rf "$temporary"' RETURN
  PACK_PUBLIC_KEY="$public_key" public_key_der "$temporary/public.der"
  openssl pkeyutl -verify -rawin -pubin -inkey "$temporary/public.der" -keyform DER \
    -in "$RUNTIMES_ROOT/manifest.json" -sigfile "$RUNTIMES_ROOT/manifest.sig" >/dev/null
  verify_files "$RUNTIMES_ROOT/manifest.json"
  rm -rf "$temporary"
  echo "verified $RUNTIMES_ROOT/manifest.json"
}

case "${1:-}" in
  sign) sign_manifest ;;
  verify) verify_manifest ;;
  *) echo "usage: tools/packs/manifest.sh {sign|verify}" >&2; exit 2 ;;
esac
