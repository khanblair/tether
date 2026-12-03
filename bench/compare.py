#!/usr/bin/env python3
"""Print a compact comparison of two benchmark result files."""

import argparse
import json
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("results", nargs=2, type=Path)
    options = parser.parse_args()
    print("model\tpassed\ttotal\tsuccess\twall_seconds\ttokens\tcost")
    for path in options.results:
        with path.open(encoding="utf-8") as stream:
            result = json.load(stream)
        tasks = result["tasks"]
        passed = sum(task["passed"] for task in tasks)
        wall = sum(task["wall_time_seconds"] for task in tasks)
        tokens = sum(task["tokens"] for task in tasks)
        cost = sum(task["cost"] for task in tasks)
        print(
            f"{result['model']}\t{passed}\t{len(tasks)}\t{passed / len(tasks):.1%}\t"
            f"{wall:.2f}\t{tokens}\t{cost:.4f}"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
