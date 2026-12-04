# Benchmark suite

The suite measures S2 with small repositories in `fixtures/`. Each JSON file
in `tasks/` names a fixture, an instruction, and a verification command.

There is no headless Tether CLI in this checkout. `run.py` therefore exposes a
documented adapter interface. Set `TETHER_BENCH_ADAPTER_COMMAND` to a command
that edits the workspace named by `TETHER_BENCH_WORKSPACE`. The task JSON path,
model name, and workspace are also available as environment variables. The
command should print one JSON line with optional `turns`, `tokens`, and `cost`.

API keys stay in the environment used by the adapter. The supported provider
names are `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `GEMINI_API_KEY`,
`DEEPSEEK_API_KEY`, and `OPENROUTER_API_KEY`.

Run one model with:

```text
TETHER_BENCH_ADAPTER_COMMAND='your adapter command' \
  python3 bench/run.py --model model-name --adapter command
```

Compare two result files with `python3 bench/compare.py first.json second.json`.
`bench/self_test.py` uses a local fake adapter and proves that some tasks pass
and some fail. A two-model run needs real model credentials and is not included
in this checkout.
