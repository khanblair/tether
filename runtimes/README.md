# Runtime packs

The sandbox packs are CPython, QuickJS, and SQLite WASI modules. The builder
scripts download exact upstream artifacts into one folder per pack. Each folder
has a WASM file and metadata. `manifest.sh` signs the manifest with the
`PACK_SIGNING_KEY` environment variable.

The current source pins are placeholders. The build scripts refuse to download
until each upstream URL and SHA-256 value in `tools/packs/pins.json` is filled.
