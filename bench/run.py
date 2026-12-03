#!/usr/bin/env python3
"""Run the Tether task suite through a desktop adapter."""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import tempfile
import time


ROOT = Path(__file__).resolve().parent
TASKS = ROOT / "tasks"
ADAPTER = ROOT / "adapters" / "command.py"


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--model", required=True, help="model specification passed to the adapter")
    parser.add_argument("--adapter", default=os.environ.get("TETHER_BENCH_ADAPTER", "command"))
    parser.add_argument("--task", action="append", dest="task_ids", help="run only this task id")
    parser.add_argument("--output", type=Path, help="result JSON path")
    return parser.parse_args()


def load_tasks(task_ids: list[str] | None) -> list[dict]:
    wanted = set(task_ids or [])
    tasks = []
    for path in sorted(TASKS.glob("*.json")):
        with path.open(encoding="utf-8") as stream:
            task = json.load(stream)
        if wanted and task["id"] not in wanted:
            continue
        task["path"] = str(path)
        tasks.append(task)
    if wanted and {task["id"] for task in tasks} != wanted:
        raise SystemExit("unknown task id")
    if not tasks:
        raise SystemExit("no benchmark tasks selected")
    return tasks


def adapter_command(name: str) -> list[str]:
    if name != "command":
        raise SystemExit("only the command adapter is available in this checkout")
    if not os.environ.get("TETHER_BENCH_ADAPTER_COMMAND"):
        raise SystemExit("set TETHER_BENCH_ADAPTER_COMMAND for the command adapter")
    return [sys.executable, str(ADAPTER)]


def run_task(task: dict, model: str, command: list[str]) -> dict:
    fixture = ROOT / task["fixture"]
    started = time.perf_counter()
    with tempfile.TemporaryDirectory(prefix=f"tether-bench-{task['id']}-") as directory:
        workspace = Path(directory) / "repo"
        shutil.copytree(fixture, workspace)
        environment = os.environ.copy()
        environment.update(
            {
                "TETHER_BENCH_TASK": task["path"],
                "TETHER_BENCH_WORKSPACE": str(workspace),
                "TETHER_BENCH_MODEL": model,
            }
        )
        adapter = subprocess.run(
            command, cwd=workspace, env=environment, capture_output=True, text=True, check=False
        )
        verification = subprocess.run(
            shlex.split(task["verification"]),
            cwd=workspace,
            env=environment,
            capture_output=True,
            text=True,
            check=False,
        )
        metrics = parse_metrics(adapter.stdout)
        passed = adapter.returncode == 0 and verification.returncode == 0
        return {
            "id": task["id"],
            "passed": passed,
            "turns": metrics["turns"],
            "tokens": metrics["tokens"],
            "cost": metrics["cost"],
            "wall_time_seconds": round(time.perf_counter() - started, 4),
            "approvals": 0,
            "quality_findings": [],
            "adapter_returncode": adapter.returncode,
            "verification_returncode": verification.returncode,
            "verification_output": verification.stdout[-2_000:],
            "error": (adapter.stderr + verification.stderr)[-2_000:],
        }


def parse_metrics(output: str) -> dict[str, int | float]:
    for line in reversed(output.splitlines()):
        try:
            value = json.loads(line)
        except json.JSONDecodeError:
            continue
        if isinstance(value, dict):
            return {
                "turns": int(value.get("turns", 1)),
                "tokens": int(value.get("tokens", 0)),
                "cost": float(value.get("cost", 0.0)),
            }
    return {"turns": 1, "tokens": 0, "cost": 0.0}


def write_results(path: Path, model: str, tasks: list[dict]) -> None:
    passed = sum(task["passed"] for task in tasks)
    result = {
        "schema_version": 1,
        "date": dt.date.today().isoformat(),
        "model": model,
        "summary": {"passed": passed, "total": len(tasks), "success_rate": passed / len(tasks)},
        "tasks": tasks,
    }
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8") as stream:
        json.dump(result, stream, indent=2, sort_keys=True)
        stream.write("\n")


def main() -> int:
    options = arguments()
    tasks = load_tasks(options.task_ids)
    command = adapter_command(options.adapter)
    output = options.output or ROOT / "results" / f"{dt.date.today().isoformat()}-{options.model}.json"
    results = [run_task(task, options.model, command) for task in tasks]
    write_results(output, options.model, results)
    print(json.dumps({"output": str(output), "tasks": len(results), "passed": sum(x["passed"] for x in results)}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
