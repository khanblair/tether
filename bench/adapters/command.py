#!/usr/bin/env python3
"""Run the adapter command supplied by TETHER_BENCH_ADAPTER_COMMAND."""

import os
import shlex
import subprocess
import sys


command = os.environ.get("TETHER_BENCH_ADAPTER_COMMAND")
if not command:
    print("TETHER_BENCH_ADAPTER_COMMAND is not set", file=sys.stderr)
    raise SystemExit(2)
result = subprocess.run(shlex.split(command), cwd=os.environ["TETHER_BENCH_WORKSPACE"], check=False)
raise SystemExit(result.returncode)
