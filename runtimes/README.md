# Runtime packs

The sandbox packs are CPython, QuickJS, and SQLite WASI modules. The builder
scripts download exact upstream artifacts into one folder per pack. Each folder
has a WASM file and metadata. A pack that needs support files, such as the
Python standard library, lists them as mounted folders in its metadata.
`manifest.sh` hashes every file, including the mounted ones, and signs the
manifest with the `PACK_SIGNING_KEY` environment variable.

`tools/packs/pins.json` holds the upstream URL and SHA-256 of each pack. Python
(a zip) and QuickJS are pinned. SQLite is still `UNPINNED`, and its build
script refuses to download until a pin exists. A zip pin names the entry
module, the mounted folders, and the environment the pack runs with. The build
refuses a zip with a parent path, an absolute path, a backslash, a symlink, a
missing mount folder, or more than 200 MB of content.

Run `tools/packs/self-test.sh` to check signing, tamper detection, and the zip
rules without network access.
