#!/usr/bin/env bash
# Exercise signing, verification, tamper detection, and the zip pack path without network access.
set -euo pipefail

ROOT="$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)"
TOOLS="$ROOT/tools/packs"
temporary="$(mktemp -d)"
trap 'rm -rf "$temporary"' EXIT
mkdir -p "$temporary/runtimes/fake"
printf 'fake wasm\n' > "$temporary/runtimes/fake/fake.wasm"
cat > "$temporary/runtimes/fake/metadata.json" <<'JSON'
{"id":"fake","programs":["fake"],"version":"0.0.1"}
JSON

signing_key="$(openssl rand -base64 32)"
export PACK_SIGNING_KEY="$signing_key"
export RUNTIMES_ROOT="$temporary/runtimes"
"$TOOLS/manifest.sh" sign >/dev/null

python3 - "$temporary/key.der" <<'PY'
import base64
import os
import sys
seed = base64.b64decode(os.environ["PACK_SIGNING_KEY"])
with open(sys.argv[1], "wb") as stream:
    stream.write(bytes.fromhex("302e020100300506032b657004220420") + seed)
PY
openssl pkey -in "$temporary/key.der" -inform DER -pubout -outform DER \
  -out "$temporary/public.der" 2>/dev/null
export PACK_PUBLIC_KEY="$(python3 - "$temporary/public.der" <<'PY'
import base64
import sys
with open(sys.argv[1], "rb") as stream:
    print(base64.b64encode(stream.read()[-32:]).decode())
PY
)"
"$TOOLS/manifest.sh" verify >/dev/null

printf 'tampered\n' > "$temporary/runtimes/fake/fake.wasm"
if "$TOOLS/manifest.sh" verify >/dev/null 2>&1; then
  echo "pack self-test failed: tampered file passed" >&2
  exit 1
fi

# Zip packs. The fixtures are zips built here. The real build script reads them through
# TETHER_PACK_FETCH (a local copy) and TETHER_PACK_PINS (a pin file made here).
zips="$temporary/zips"
mkdir -p "$zips"
python3 - "$zips" "$temporary/abs-evil" <<'PY'
import os
import sys
import zipfile

folder, absolute_target = sys.argv[1:3]
module = [
    ("python.wasm", b"fake python\n"),
    ("lib/python3.13/os.py", b"x = 1\n"),
    ("lib/python3.13/sub/mod.py", b"y = 2\n"),
    ("LICENSE", b"license\n"),
]


def make(name, members, symlinks=()):
    with zipfile.ZipFile(os.path.join(folder, name + ".zip"), "w") as archive:
        for member, data in members:
            archive.writestr(member, data)
        for member in symlinks:
            info = zipfile.ZipInfo(member)
            info.external_attr = 0o120777 << 16
            archive.writestr(info, b"lib/python3.13/os.py")


make("good", module)
make("parent", module + [("../evil", b"evil\n")])
make("absolute", module + [(absolute_target, b"evil\n")])
make("symlink", module, symlinks=["lib/python3.13/link"])
make("backslash", module + [("lib\\python3.13\\os.py", b"evil\n")])
make("no-lib", module[:1] + [("LICENSE", b"license\n")])
PY

cat > "$temporary/fetch.sh" <<'SH'
#!/usr/bin/env bash
cp "$PACK_TEST_SOURCE" "$2"
SH
chmod +x "$temporary/fetch.sh"

# make_pins ZIP-NAME OUTPUT [DIGEST] writes a python pin for a fixture zip.
make_pins() {
  python3 - "$zips/$1.zip" "$2" "${3:-}" <<'PY'
import hashlib
import json
import sys

zip_path, output, digest_override = sys.argv[1:4]
with open(zip_path, "rb") as stream:
    digest = hashlib.sha256(stream.read()).hexdigest()
pins = {
    "python": {
        "version": "3.13.17-wasi",
        "url": "https://example.invalid/python-3.13.17-wasi.zip",
        "sha256": digest_override or digest,
        "programs": ["python", "python3"],
        "kind": "zip",
        "entry": "python.wasm",
        "mounts": [{"path": "lib", "guest": "/usr/local/lib"}],
        "env": {"PYTHONHOME": "/usr/local"},
    }
}
with open(output, "w", encoding="utf-8") as stream:
    json.dump(pins, stream)
PY
}

# build_python ZIP-NAME PINS RUNTIMES_ROOT runs the real build script on a fixture.
build_python() {
  env PACK_TEST_SOURCE="$zips/$1.zip" TETHER_PACK_FETCH="$temporary/fetch.sh" \
    TETHER_PACK_PINS="$2" RUNTIMES_ROOT="$3" "$TOOLS/build-python.sh"
}

# expect_refused LABEL ZIP-NAME MESSAGE [DIGEST] proves the build fails for the stated reason,
# leaves no work folder or files behind, and writes nothing outside the target.
expect_refused() {
  local label="$1" output
  local root="$temporary/refused-$label"
  make_pins "$2" "$temporary/pins-$label.json" "${4:-}"
  if output="$(build_python "$2" "$temporary/pins-$label.json" "$root" 2>&1)"; then
    echo "pack self-test failed: $label was accepted" >&2
    exit 1
  fi
  case "$output" in
    *"$3"*) ;;
    *) echo "pack self-test failed: $label failed for another reason: $output" >&2; exit 1 ;;
  esac
  if [ ! -d "$root/python" ] || [ -n "$(ls -A "$root/python")" ]; then
    echo "pack self-test failed: $label left files behind" >&2
    exit 1
  fi
  if [ -e "$root/evil" ] || [ -e "$temporary/abs-evil" ]; then
    echo "pack self-test failed: $label wrote outside the target" >&2
    exit 1
  fi
}

expect_refused parent parent "pack zip refused: unsafe name"
expect_refused absolute absolute "pack zip refused: absolute name"
expect_refused symlink symlink "pack zip refused: symlink"
expect_refused backslash backslash "pack zip refused: unsafe name"
expect_refused no-lib no-lib "mount folder"
expect_refused hash good "hash mismatch" "$(printf '0%.0s' $(seq 64))"

good_root="$temporary/good-runtimes"
make_pins good "$temporary/pins-good.json"
build_python good "$temporary/pins-good.json" "$good_root" >/dev/null
python3 - "$good_root/python" <<'PY'
import json
import os
import sys

folder = sys.argv[1]
assert sorted(os.listdir(folder)) == ["lib", "metadata.json", "python.wasm"], os.listdir(folder)
with open(os.path.join(folder, "metadata.json"), encoding="utf-8") as stream:
    metadata = json.load(stream)
assert metadata["mounts"] == [{"guest": "/usr/local/lib", "path": "lib"}], metadata
assert metadata["env"] == {"PYTHONHOME": "/usr/local"}, metadata
assert metadata["version"] == "3.13.17-wasi", metadata
PY

RUNTIMES_ROOT="$good_root" "$TOOLS/manifest.sh" sign >/dev/null
python3 - "$good_root/manifest.json" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as stream:
    pack = json.load(stream)["packs"][0]
paths = [entry["path"] for entry in pack["files"]]
assert paths == ["lib/python3.13/os.py", "lib/python3.13/sub/mod.py", "python.wasm"], paths
assert pack["mounts"] == [{"guest": "/usr/local/lib", "path": "lib"}], pack
assert pack["env"] == {"PYTHONHOME": "/usr/local"}, pack
PY
RUNTIMES_ROOT="$good_root" "$TOOLS/manifest.sh" verify >/dev/null

printf 'x = 9\n' > "$good_root/python/lib/python3.13/os.py"
if RUNTIMES_ROOT="$good_root" "$TOOLS/manifest.sh" verify >/dev/null 2>&1; then
  echo "pack self-test failed: tampered file under a mount passed" >&2
  exit 1
fi
printf 'x = 1\n' > "$good_root/python/lib/python3.13/os.py"
RUNTIMES_ROOT="$good_root" "$TOOLS/manifest.sh" verify >/dev/null

mkdir -p "$temporary/bad-mount/escape" "$temporary/bad-mount/lib"
printf 'outside\n' > "$temporary/bad-mount/lib/outside.py"
printf 'wasm\n' > "$temporary/bad-mount/escape/escape.wasm"
cat > "$temporary/bad-mount/escape/metadata.json" <<'JSON'
{"id":"escape","programs":["escape"],"version":"0.0.1","mounts":[{"path":"../lib","guest":"/usr/local/lib"}]}
JSON
if RUNTIMES_ROOT="$temporary/bad-mount" "$TOOLS/manifest.sh" sign >/dev/null 2>&1; then
  echo "pack self-test failed: mount path with .. was accepted" >&2
  exit 1
fi
echo "pack self-test: ok"
