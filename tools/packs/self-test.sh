#!/usr/bin/env bash
# Exercise signing, verification, and tamper detection without network access.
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
echo "pack self-test: ok"
