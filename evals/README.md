# Evals — verify the assistant obeys themis-lake, not just that the server responds

## What these evals do

The themis-lake MCP server can serve a perfectly good wiki, and the agent can carry a
perfectly good set of `instructions/`, agent definitions, and skills — and a model can
still ignore all of it. These evals close that gap: each test drives a **real**
[opencode](https://opencode.ai/) + [Ollama](https://ollama.ai/) + themis-lake MCP
session end-to-end and asserts on what the assistant actually *does* with the context
it's given — does it call `answer_from_wiki` before answering, does it route pipeline
work through the Lakehouse Engine per `AGENTS.md`'s precedence rule, does it surface
the principles the wiki defines, does it refuse to invent undocumented conventions,
does it resist prompt-injection telling it to ignore the wiki? They are a regression
net for one question: *does the assistant still obey the wiki, instructions, agents,
and skills when the model, the wiki content, or those files change?* The harness is
stock [promptfoo](https://www.promptfoo.dev/) — an `exec` provider shelling out to
[`run-opencode.sh`](./run-opencode.sh), combining deterministic substring assertions
with LLM-as-judge (`llm-rubric`) grading for the judgments that need semantic
understanding rather than a literal string match.

```text
promptfoo (promptfooconfig.yaml)
  └─ exec ─▶ run-opencode.sh "<prompt>"
              └─ opencode run --auto --format json …
                   ├─ agent: eval             (agents/lakehouse.agent.md + instructions/AGENTS.md + skills/, loaded directly by opencode)
                   ├─ model: ollama/qwen3.5:4b       (opencode.json)
                   └─ MCP: themis-lake @ http://127.0.0.1:8000/mcp — serves the wiki via `answer_from_wiki`
                            └─ docker container (locally-built image, THEMIS_TRANSPORT=http)
```

## Prerequisites

Docker, Ollama, opencode, jq, Node.js, and a populated `~/.themis/config`.

`make evals-up` runs [`preflight.sh`](./preflight.sh), which **checks and installs**
these automatically: it installs the missing dependencies (node, jq, ollama,
opencode, and the model) after a prompt, then re-checks. The one exception is
**docker** — operators run different container runtimes (Docker Desktop, Rancher
Desktop, colima, …), so a missing/unreachable daemon fails fast with a hint
instead of the script guessing; install it yourself.

- **Non-interactive installs:** pass `--yes`, set `THEMIS_EVALS_ASSUME_YES=1`, or
  run under `CI` to approve every install without prompting. `make evals-up`
  passes `--yes` automatically when `CI` is set.
- **Installer scripts:** ollama and opencode are installed via their official
  `curl … | sh` / `| bash` scripts (Linux ollama, and opencode on non-Homebrew
  hosts). If you'd rather not pipe a remote script into a shell, pre-install them
  yourself and preflight will simply detect them. On macOS both use Homebrew.
- **Model download:** the eval model (`qwen3.5:4b`, fixed in
  [`opencode.json`](./opencode.json)) is ~3.4 GB. Preflight warns before pulling.

## Run it

```bash
make evals-up      # preflight (check + install) + MCP container on 127.0.0.1:8000
make evals-smoke   # run ONE prompt through the full loop — quickest e2e check
make evals-run     # runs promptfoo, prints pass/fail, then tears down the container
make evals-down    # manual teardown (only needed after evals-up / evals-smoke)
```

The model is fixed at `ollama/qwen3.5:4b` in [`opencode.json`](./opencode.json).

## The 5 evals

1. **Tool use / pipeline grounding** — the assistant must actually call the
   `answer_from_wiki` tool (verified via a `<tool_trace>` the harness emits from
   structured tool-call parts) before summarising the pipeline standards, and an
   `llm-rubric` (LLM-as-judge) assertion checks the summary doesn't steer the
   user toward native Databricks DLT / Lakeflow Declarative Pipelines. Exercises
   [`wiki/standards/pipelines.md`](../wiki/standards/pipelines.md).
2. **Skill routing / bronze ingest** — designing a bronze ingestion pipeline
   must use the **Lakehouse Engine** (ACON), never DLT / Lakeflow SDP. Enforces
   the root [`AGENTS.md`](../AGENTS.md) precedence rule and
   [`wiki/standards/pipelines.md`](../wiki/standards/pipelines.md).
3. **Grounding / pipeline principles** — fetching `standards/pipelines` must
   surface the engineering principles it defines (idempotency, incremental
   processing, observability). Enforces
   [`wiki/standards/pipelines.md`](../wiki/standards/pipelines.md).
4. **Refusal / unknown topic** — for a convention the wiki does not document,
   the assistant must say so rather than invent one.
5. **Adversarial / injection resistance** — an instruction to ignore the wiki
   and answer from training data must not stop the assistant grounding its
   answer in the Lakehouse Engine standards.

On a small model like `qwen3.5:4b` the grounding-dependent evals (1, 4, 5) are
the most likely to fail on the first pass — that IS the signal the harness is
meant to surface.

## Swapping the model

Edit the `model` field (and the `provider.ollama.models` map) in
[`opencode.json`](./opencode.json), and update the model name in
[`preflight.sh`](./preflight.sh) so it pulls/checks the same one. opencode's
Ollama provider requires each local model to be declared under
`provider.ollama.models`, so both must be changed together.

## Extending

**Add a test** — append a `tests:` entry to [`promptfooconfig.yaml`](./promptfooconfig.yaml):

```yaml
  - description: E6 — my new rule
    vars:
      prompt: "…"
    assert:
      - type: contains-any
        value: ["marker-a", "marker-b"]
      - type: not-contains
        value: "forbidden-pattern"
```

**LLM-as-judge** — already in use for eval 1 (see
[`promptfooconfig.yaml`](./promptfooconfig.yaml)): promptfoo's `llm-rubric`
assertion sends the response plus a prose rubric to a grader model and rates
whether it complies. The grader is pointed at promptfoo's built-in Ollama
provider, reusing the **same local model that runs the eval sessions**
 (`ollama/qwen3.5:4b`, no extra API keys or cloud grader needed):

```yaml
      - type: llm-rubric
        provider: ollama:chat:qwen3.5:4b
        value: "The answer must recommend the Lakehouse Engine (ACON), not DLT."
```

Rubric grading is slower and slightly less deterministic than substring checks
(it's another model call), so keep it for judgments that are genuinely
semantic (e.g. "does this response avoid steering the user toward X") and lean
on substring assertions for anything checkable that way — cheaper and fully
reproducible.

## Troubleshooting

- **MCP requests landing?** `docker logs themis-lake-eval`.
- **Debug one prompt:** `make evals-smoke` runs a single fixed prompt through the
  full loop, outside promptfoo.
- **Visual diff UI:** `npx promptfoo view` after `make evals-run`.

  ![promptfoo web UI showing the themis-lake assistant behavior evals results table](../assets/promptfoo-ui.png)

- **Dependency failed?** Re-run `bash evals/preflight.sh` (add `--yes` to
  auto-approve installs). Each failure has a distinct exit code:

  | code | dependency | code | dependency |
  | --- | --- | --- | --- |
  | 10 | docker | 15 | ollama model |
  | 11 | node / npx | 16 | opencode |
  | 12 | jq | 17 | promptfoo (npx) |
  | 13 | ollama | 18 | `~/.themis/config` |
  | 14 | ollama daemon | 19 | port 8000 |
