---
name: create-pipeline
description: Creates a new data pipeline (ETL/ELT, ingestion, transformation, DQ, reconciliation) in the lakehouse. Use when the user asks to build, define, scaffold, or add any Spark-based data pipeline. Invoke BEFORE starting implementation.
argument-hint: "[pipeline name or short description]"
---

## Role

@themis://wiki/roles/data-engineer

## Why this skill exists

Pipelines in this lakehouse are implemented with the **Lakehouse Engine** (configuration-driven, ACON-based) — *not* hand-written PySpark, and *not* Databricks DLT/SDP. The model has other generic skills available (e.g. `databricks-pipelines`) that target DLT/SDP; those are upstream Databricks patterns and are **not** how this team builds pipelines. This skill exists to make the internal path the default and to force a wiki + upstream-docs lookup before any code is written.

## Mandatory precedence

- **Wiki overrides ai-dev-kit skills.** If both this skill and any `databricks-*` skill (especially `databricks-pipelines`) could apply, follow the wiki. Use `databricks-*` skills only for the layers the wiki delegates to them (e.g. CLI auth, job orchestration, deployment) — never as a substitute for the Lakehouse Engine itself.
- **No ACON keys from memory.** Every ACON key, transformer name, reader/writer option, or terminator must be confirmed against the upstream docs on **<https://adidas.github.io/lakehouse-engine-docs/>** or the upstream repo **<https://github.com/adidas/lakehouse-engine>** before being written. Memory is wrong often enough that fabricated ACONs are the most common failure mode.

## Mandatory pre-flight (do this BEFORE drafting any code)

Tick every box, in order. Do not skip ahead.

1. `answer_from_wiki(paths=["standards/pipelines"])` — read it before writing anything. The Lakehouse Engine section within that file explains the engine and points to upstream docs; the surrounding standard explains the policy the pipeline must satisfy.
2. Open the upstream docs index at **<https://adidas.github.io/lakehouse-engine-docs/index.html>** in a fetch tool (`WebFetch`, `mcp__github-mcp-server__get_file_contents` against `adidas/lakehouse-engine`, or equivalent). These docs are remote — the links inside the wiki page (e.g. `lakehouse_engine_usage/data_loader/data_loader.html`) are **paths on `adidas.github.io/lakehouse-engine-docs/`**, not files in this repo.
3. Map the user's intent → algorithm → algorithm doc URL using the intent table in the [Lakehouse Engine section of standards/pipelines.md](../../wiki/standards/pipelines.md#lakehouse-engine). Open the algorithm page. If you cannot reach upstream, **say so explicitly and stop** — do not improvise an ACON.
4. For any non-trivial keys (specific reader options, transformer names, DQ expectations, terminator types), open the matching page under `reference/packages/...` on the upstream docs site and quote the exact key names.
5. Cross-check with the wiki standards that govern the activity (e.g. `standards/tables`, `standards/testing`, `standards/pii_handling`) per the crosswalk in the framework page.

## Drafting rules

- Produce an ACON as a JSON dict (or Python dict literal) passed to the relevant engine facade (`load_data`, `execute_dq_validation`, `execute_reconciliation`, …). Cite the upstream doc URL next to each non-trivial block.
- Prefer built-in readers/writers/transformers/terminators. Only introduce a custom transformer when no built-in fits — and say which built-in you ruled out and why.
- If part of the requirement falls outside the engine, keep the engine for what it covers and surgically scope the custom Spark — never replace the whole pipeline with hand-written PySpark for convenience.
- Pair the algorithm with the matching wiki standard (e.g. Data Loader → `standards/pipelines` + `standards/data_modeling`; `dq_specs` → `standards/testing`; writes to Delta → `standards/tables`; personal data → `standards/pii_handling`).

## What NOT to do

- Do **not** scaffold a DLT/SDP pipeline (`@dp.table`, `CREATE OR REFRESH STREAMING TABLE`, `dp.create_auto_cdc_flow`, …) for this task. That is the `databricks-pipelines` skill's domain and conflicts with the internal framework.
- Do **not** answer "which transformer does X" or "which `output_specs` key does Y" from memory. Open `reference/packages/transformers/` or `reference/packages/io/` on `adidas.github.io/lakehouse-engine-docs/` and quote it.
- Do **not** mix ACON keys across algorithms. Each algorithm page lists its own supported keys.
- Do **not** treat the wiki page as a self-contained spec. It is a navigation pointer; the source of truth lives upstream.

## Legitimate reasons to fall back to native Spark

Only when one of these is true (state which one):

- Required source/sink is not in `reference/packages/io/` and a custom reader/writer would be a larger lift than direct Spark.
- Transformation cannot be expressed via existing transformers and a custom transformer would distort the ACON.
- Exploratory/one-shot analysis, not a production pipeline.
- Runtime environment cannot install the engine package (rare — flag as a real blocker).

"I prefer raw PySpark" / "DLT is easier" are **not** valid reasons.

## Instructions

Implement the pipeline `$ARGUMENTS` using the Lakehouse Engine, following the mandatory pre-flight above.

Before writing any code, execute `answer_from_wiki` for the required paths and fetch the relevant upstream algorithm page(s) from `adidas.github.io/lakehouse-engine-docs/`. Then propose the ACON, cite the upstream URLs, and call out any sub-step that needs custom Spark (with justification).
