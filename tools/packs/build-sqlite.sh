#!/usr/bin/env bash
# Download and verify the pinned SQLite WASI runtime pack.
set -euo pipefail
source "$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)/common.sh"
download_pack sqlite
