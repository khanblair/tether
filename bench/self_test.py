#!/usr/bin/env python3
"""Exercise the suite with a local adapter that solves half the tasks."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


FIXES = {
    "t01-add": "def add(left, right):\n    return left + right\n",
    "t03-unique": "def unique(values):\n    return list(dict.fromkeys(values))\n",
    "t05-even": "def is_even(value):\n    return value % 2 == 0\n",
    "t07-palindrome": "def is_palindrome(value):\n    cleaned = ''.join(value.lower().split())\n    return cleaned == cleaned[::-1]\n",
    "t09-temperature": "def celsius_to_fahrenheit(value):\n    return value * 9 / 5 + 32\n",
    "t11-port": "def port(config):\n    return config.get('port', 8080)\n",
}


def fake_adapter() -> int:
    with open(os.environ["TETHER_BENCH_TASK"], encoding="utf-8") as stream:
        task = json.load(stream)
    source = FIXES.get(task["id"])
    if source is not None:
        Path(os.environ["TETHER_BENCH_WORKSPACE"], "target.py").write_text(source, encoding="utf-8")
    print(json.dumps({"turns": 1, "tokens": 42, "cost": 0.001}))
    return 0


def main() -> int:
    if "--fake-adapter" in sys.argv:
        return fake_adapter()
    root = Path(__file__).resolve().parent
    runner = root / "run.py"
    with tempfile.TemporaryDirectory(prefix="tether-bench-self-test-") as directory:
        output = Path(directory) / "result.json"
        environment = os.environ.copy()
        environment["TETHER_BENCH_ADAPTER_COMMAND"] = f"{sys.executable} {Path(__file__).resolve()} --fake-adapter"
        subprocess.run(
            [sys.executable, str(runner), "--model", "fake", "--adapter", "command", "--output", str(output)],
            env=environment,
            check=True,
        )
        with output.open(encoding="utf-8") as stream:
            result = json.load(stream)
    passed = result["summary"]["passed"]
    failed = result["summary"]["total"] - passed
    if passed == 0 or failed == 0:
        raise SystemExit("benchmark self-test expected both passing and failing tasks")
    print(f"benchmark self-test: ok ({passed} passed, {failed} failed)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
