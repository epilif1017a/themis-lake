# Pipelines

## Summary

Pipeline standards define how data moves through the lakehouse — from ingestion through transformation to serving — with reliability, observability, and maintainability. Under GDPR Art. 25, the engineering properties below (idempotency, lineage, checkpointing, observability) are the "appropriate technical and organisational measures" you will be asked to demonstrate; under EU AI Act Art. 10, they are the operational layer of data governance for any pipeline that feeds a high-risk AI system.

> [!IMPORTANT]
> **Implementation framework: Lakehouse Engine (ACON).** This file defines the *rules* a pipeline must satisfy. The *tool* you implement them with is the **Lakehouse Engine** — see the [Lakehouse Engine](#lakehouse-engine) section below before writing any code. Do **not** scaffold Databricks DLT / Lakeflow SDP (`@dp.table`, `CREATE OR REFRESH STREAMING TABLE`, `dp.create_auto_cdc_flow`, `@dp.expect*`) for an internal pipeline — DLT/SDP is the `databricks-pipelines` ai-dev-kit skill's domain and is **not** how we build pipelines here. Fetch the upstream engine docs at <https://adidas.github.io/lakehouse-engine-docs/> before writing ACONs.

## Principles

- **Idempotent by design**: Running a pipeline twice for the same input produces the same output. No duplicates, no side effects. MERGE-on-key or deterministic dedup keys — not "we re-run carefully".
- **Incremental by default**: Process only new/changed data. Full refreshes are the exception, declared in code with a reason.
- **Fail fast, recover gracefully**: Validate inputs early, halt on unexpected data, restart from last checkpoint. Partial-state silent recovery is forbidden.
- **Observable**: Every pipeline emits run metadata (rows in/out/rejected, duration, errors) and maintains end-to-end lineage. If you can't answer "what touched this row" in one query, the pipeline is not observable.

> [!IMPORTANT]
> **GDPR Art. 32(1)(b)(c) (Resilience + restoration):** Idempotency and checkpointing are not just engineering hygiene — they are the technical measures that let you "restore the availability and access to personal data in a timely manner in the event of a physical or technical incident". Checkpoint offsets, bookmark tables, and MERGE-keyed writes are auditable evidence. A pipeline that cannot be safely re-run from a known offset fails Art. 32(1)(b); the same pipeline without a tested restore procedure fails Art. 32(1)(d).

## Pipeline Patterns

### Ingestion (Source to Bronze)

- Land data as-is with minimal transformation (schema enforcement only).
- Add metadata columns: `_ingested_at`, `_source_file`, `_batch_id`, `_source_system`.
- Use append-only writes to bronze; never overwrite raw data.
- Checkpoint/bookmark source position for incremental reads (offsets, timestamps, CDC positions). Checkpoint state lives in a durable store, not driver memory.

### Transformation (Bronze to Silver)

- Cleanse: type casting, null handling, deduplication on declared natural keys.
- Conform: apply standard naming, align to canonical schemas declared in the [data_contracts.md](data_contracts.md).
- Enrich: join reference data, resolve keys, attach surrogate keys.
- Validate: apply data quality rules, quarantine failing records to a dedicated table — never drop silently.

### Aggregation (Silver to Gold)

- Apply business logic and aggregations.
- Materialize for query performance (pre-joined, pre-aggregated) — gold is the [consumption.md](consumption.md) surface.
- Maintain SCD Type 2 dimensions where temporal accuracy is required.
- Write using MERGE for upsert semantics — never `INSERT OVERWRITE` against a dimension consumers depend on.

## Orchestration

- Use Databricks Workflows or Apache Airflow for DAG-based orchestration.
- Define dependencies explicitly — no implicit ordering via schedule timing.
- Separate compute from orchestration: orchestrator triggers jobs, doesn't run transformation logic.
- Retry policy: max 3 retries with exponential backoff for transient failures. Non-transient failures (DQ, schema) do not retry — they halt and alert.

## Error Handling

| Error Type | Strategy |
| --- | --- |
| Transient (network, timeout) | Retry with backoff (max 3) |
| Data quality failure | Quarantine bad records to a dedicated table, continue processing good records, alert owner |
| Schema drift | Halt pipeline, alert owner, require explicit contract bump (see [data_contracts.md](data_contracts.md)) |
| Upstream dependency failure | Wait with timeout, then alert |
| Resource exhaustion | Scale up or queue, alert if SLA at risk |

> [!WARNING]
> **GDPR Art. 5(1)(d) (Accuracy) + EU AI Act Art. 10(3) (Relevant, representative, free of errors):** Quarantine is the accuracy control, not a backlog to ignore. Records routed to quarantine are personal data still under processing — they need an owner, a triage SLA, and a documented disposition (correct-and-replay, drop with rationale, escalate). For pipelines feeding high-risk AI systems, Art. 10 requires datasets to be "relevant, sufficiently representative, and to the best extent possible, free of errors" — silently dropped quarantine rows can bias training and inference data without trace.

---

> [!IMPORTANT]
> **Schema drift → contract violation:** A schema-drift halt is a producer-side breach of the [data_contracts.md](data_contracts.md). Resolution is a contract version bump with consumer notification, not a quiet `mergeSchema = true` in the next job run.

## Observability

Every pipeline run emits:

- **Start/end timestamps** and duration.
- **Row counts**: read, written, rejected, quarantined — per stage, not just end-to-end.
- **Data freshness**: lag between source event time and pipeline completion.
- **Quality scores**: percentage of records passing each validation rule.
- **Cost metrics**: DBUs consumed, bytes scanned.
- **Lineage**: input tables/versions, output table/version, code commit SHA, contract version.

> [!IMPORTANT]
> **GDPR Art. 5(2) Accountability + Art. 30 Records of processing + EU AI Act Art. 12 (Automatic logging):** Pipeline run metadata is the operational evidence behind Art. 30 records — it tells you which processing activity ran, on which data categories, at which time, for which purpose. For AI-feeding pipelines, Art. 12 requires automatic logs of events over the lifetime of the system; pipeline run records are part of that log. Persist run metadata to a queryable store with retention matching your Art. 30 register — ephemeral orchestrator UIs do not satisfy either obligation.

## Naming Conventions

- Pipeline names: `<domain>__<source>_to_<target>` (e.g., `marketing__hubspot_to_silver`).
- Job names match pipeline names for traceability.
- Git branch per pipeline for isolated development.

> [!NOTE]
> The `<domain>` prefix is not cosmetic — it maps each pipeline to a processing activity in the Art. 30 register and to a domain owner for [incident_response.md](incident_response.md) routing. A pipeline whose domain is "unclear" has no accountable controller-side owner, which fails Art. 5(2).

## Best Practices

- Pin dependencies and runtime versions — no implicit "latest".
- Use Delta Lake OPTIMIZE and ZORDER on high-query tables post-write.
- Separate development, staging, and production catalogs.
- Schema evolution: allow additive changes (new nullable columns), block breaking changes (drops, type narrowing) without an explicit contract bump per [data_contracts.md](data_contracts.md).
- Keep pipeline code in version control with PR review for all changes.
- Test restore from checkpoint as part of the release pipeline — Art. 32(1)(d) requires regular testing of the measures, not just their existence.

## Anti-patterns

- Pipelines that depend on wall-clock scheduling rather than data availability.
- Business logic in ingestion (bronze) layer.
- No idempotency — reruns create duplicate records, and there is no clean recovery path on incident.
- Silent failures: errors swallowed with no alerting.
- Quarantine tables nobody reads — DQ failures accumulate, accuracy decays, and the Art. 5(1)(d) defence evaporates.
- Schema drift papered over with `mergeSchema = true` instead of a contract bump.
- Monolithic pipelines: 1000+ line scripts that cannot be tested or re-run in isolation.
- Run metadata stored only in the orchestrator UI — gone on retention, useless for Art. 30 evidence or post-incident scope under [incident_response.md](incident_response.md).

---

## Lakehouse Engine

### What this section is

This is a **navigation pointer**, not a copy of the framework's documentation.
The upstream docs are the authoritative source — always fetch them before
answering instead of relying on memory or assumed behavior. APIs, ACON keys,
and algorithm contracts change there, not here.

- Upstream docs (HTML, authoritative): <https://adidas.github.io/lakehouse-engine-docs/>
- Docs index: <https://adidas.github.io/lakehouse-engine-docs/index.html>
- Upstream repo (source + version tags): <https://github.com/adidas/lakehouse-engine>

> [!IMPORTANT]
> **All `lakehouse_engine_usage/...` and `reference/packages/...` paths
> referenced in this section are paths on `adidas.github.io/lakehouse-engine-docs/`,
> NOT files in this repository.** They are remote URLs. You must fetch them
> with `WebFetch` (or an equivalent HTTP tool, or by reading the matching
> `.md` source under `docs/` on `github.com/adidas/lakehouse-engine`) before
> answering. Do not try to open them as local files — they do not exist
> locally and never will. If the upstream site is unreachable, say so
> explicitly and stop; a fabricated ACON is worse than no answer.

### Mandatory checklist (do this BEFORE drafting any code)

Tick every box, in order. The most common failure mode for pipeline tasks is
skipping straight to code with ACON keys invented from memory.

1. **You have read this page.** Good.
2. **Open the upstream docs index over the network**:
   `https://adidas.github.io/lakehouse-engine-docs/index.html`. Use
   `WebFetch` or the equivalent. This is a remote URL — not a local file.
3. **Map intent → algorithm** using the table below, then **fetch the
   algorithm page from `adidas.github.io/lakehouse-engine-docs/`**.
4. **For any non-trivial keys** (reader/writer options, transformer names,
   DQ expectations, terminator types), **fetch the corresponding
   `reference/packages/...` page from `adidas.github.io/lakehouse-engine-docs/`**
   and quote the exact key names.
5. Only **after** all URLs are open, draft the ACON. Cite each upstream
   URL next to the block it informed.

If you cannot reach the upstream docs, **stop and say so**. Do not improvise.

### Precedence over Databricks ai-dev-kit skills

This wiki describes **how this team builds things internally**; the
`databricks-*` skills loaded from the ai-dev-kit MCP server describe
Databricks' generic patterns. When both apply to the same concern, the wiki
wins — `databricks-jobs`, `databricks-dabs`, and `databricks-core` CLI usage
are fine only for **orchestrating, deploying, or executing** a transformation
defined by the wiki, never as a substitute for the transformation itself. To
scaffold an internal pipeline, use the [`create-pipeline`](../../skills/create-pipeline/)
skill — it wraps this section's rules — instead of `databricks-pipelines`.

| Concern | Internal source of truth | ai-dev-kit skill | Verdict |
| --- | --- | --- | --- |
| Pipeline transformation logic | Lakehouse Engine ACON (this section) + [`create-pipeline`](../../skills/create-pipeline/) skill | `databricks-pipelines` (DLT / SDP / `@dp.table` / `CREATE OR REFRESH STREAMING TABLE`) | **Engine wins.** Express transforms as an ACON, not as DLT/SDP datasets. Do not scaffold `@dp.*` or `CREATE OR REFRESH STREAMING TABLE` for an internal pipeline. |
| Data quality inside a pipeline | `dq_specs` in the engine + [testing.md](testing.md) | DLT expectations (`@dp.expect*`, `CONSTRAINT ... EXPECT`) | **Engine wins.** Use `dq_specs` against the engine's DQ Validator. |
| Job orchestration / scheduling | This standard + the engine entrypoint | `databricks-jobs` | **Compose.** Use the engine for transforms; use `databricks-jobs` to run the engine entrypoint on a schedule. |
| DDL on Delta tables | [tables.md](tables.md), [sql_style.md](sql_style.md) | `databricks-core` (CLI execution) | **Wiki wins** for naming/properties; ai-dev-kit CLI is fine for execution. |
| Metrics / KPI definitions | [consumption.md](consumption.md) | — | **Wiki wins.** |

### What it is

The Lakehouse Engine is a configuration-driven Spark framework (Python). It
exposes lakehouse algorithms — data loading, data quality, reconciliation,
sensors, GAB — driven by JSON configurations called **ACONs** (Algorithm
Configurations) instead of imperative Spark code.

### When to consult it (default rule)

**Whenever a task involves ETL/ELT or coding a data pipeline in Spark, check
the Lakehouse Engine first.** It is the preferred implementation for
pipeline work in this project. Only fall back to hand-written Spark
(PySpark, Spark SQL, Structured Streaming code) when the engine cannot
express the requirement.

This applies to: reading from sources, writing to Delta / files / JDBC,
transformations, joins, aggregations, deduplication, SCD handling, data
quality checks, reconciliations, file/table maintenance, and event-driven
triggers.

#### Decision order for any pipeline task

1. **Fetch the engine docs index** (remote URL):
   <https://adidas.github.io/lakehouse-engine-docs/index.html>.
2. **Map the user's intent to an algorithm** using the table below. **Fetch**
   the algorithm page (remote) and check whether its ACON shape covers the
   requirement.
3. **If it fits**: propose an ACON-driven solution and cite the upstream doc
   URL. Do not handwrite Spark code that the engine already abstracts.
4. **If it partially fits**: prefer the engine for the parts it covers and
   note explicitly which sub-step needs custom Spark — keep custom code
   minimal and surgically scoped (e.g. a single custom transformer).
5. **If it does not fit at all**: state *why* (which capability is missing
   from the engine) and only then propose native Spark. Do not silently skip
   the engine.

#### Intent → algorithm → upstream URL

> The "Doc to fetch" column lists **paths under
> `https://adidas.github.io/lakehouse-engine-docs/`**, not local files.
> Prepend the host before fetching.

| Intent | Algorithm | Doc to fetch (under `https://adidas.github.io/lakehouse-engine-docs/`) |
| --- | --- | --- |
| Read → transform → write a dataset (any layer, batch or streaming) | **Data Loader** | `lakehouse_engine_usage/data_loader/data_loader.html` |
| Apply data-quality rules (Great-Expectations-style) inside a pipeline | **DQ Validator / `dq_specs`** | `lakehouse_engine_usage/data_quality/data_quality.html` |
| Reconcile two datasets (row counts, column-level diffs, totals) | **Reconciliator** | `lakehouse_engine_usage/reconciliator/reconciliator.html` |
| Detect new data and trigger downstream work | **Sensors** | `lakehouse_engine_usage/sensors/sensors.html` |
| Build a Gold Analytics Builder aggregation layer | **GAB** | `lakehouse_engine_usage/gab/gab.html` |
| Manage tables/files (DDL, vacuum, optimize helpers) | **Manager Helper** | `lakehouse_engine_usage/managerhelper/managerhelper.html` |

### How to consult the upstream docs

After picking the algorithm, **fetch each of these as a remote URL** —
do not look for them in this repository:

1. **The algorithm page** under `lakehouse_engine_usage/<algorithm>/...html`.
   It documents supported ACON keys, examples, and gotchas.
2. **For exact signatures, classes, or supported parameters**, fetch pages
   under `reference/packages/...` on `adidas.github.io/lakehouse-engine-docs/`.
   Useful entry points (again, remote URLs):
   - `reference/packages/engine.html` — the facade (`load_data`,
     `execute_dq_validation`, `execute_reconciliation`, etc.)
   - `reference/packages/algorithms/` — algorithm implementations
   - `reference/packages/io/` — readers and writers and their options (fetch
     here before assuming a source/sink is unsupported)
   - `reference/packages/transformers/` — built-in transformer functions
     (fetch here before writing a custom transformer)
   - `reference/packages/dq_processors/` — DQ factory, validator, custom
     expectations
   - `reference/packages/terminators/` — notifiers and post-write actions
   - `reference/packages/utils/` — `acon_utils`, `schema_utils`,
     `spark_utils`, extraction/storage helpers
3. **Only after** those pages are open, draft the ACON or code snippet.
   Quote the exact key names from the docs — do not invent.

#### Fallback when the published site is unreachable

The published site reflects `master`. If it's unreachable or the user is
pinned to a specific version, fetch the matching source under `docs/` on
`https://github.com/adidas/lakehouse-engine` at that tag (e.g.
`https://github.com/adidas/lakehouse-engine/blob/<tag>/docs/...`). The
GitHub MCP tool `mcp__github-mcp-server__get_file_contents` works for this
when WebFetch does not. **Do not** answer from memory.

### ACON anatomy (just enough to navigate)

ACONs are JSON dicts passed to engine algorithms. The recurring top-level keys
are:

- `input_specs` — how to read data (mandatory for most algorithms)
- `transform_specs` — list of transformer steps
- `dq_specs` — embedded data-quality checks
- `output_specs` — how to write to the target (mandatory)
- `terminate_specs` — post-write actions (notifiers, optimize, etc.)
- `exec_env` — Spark session overrides

If the user's question is "which keys go inside `<spec>`", that is **always** a
lookup into the corresponding algorithm page plus the matching `reference/`
package on `adidas.github.io/lakehouse-engine-docs/` — not a guess.

### Legitimate reasons to skip the engine

Only fall back to native Spark when one of these is true (state which one):

- The required source/sink is not in `reference/packages/io/` and a custom
  reader/writer would be a larger lift than direct Spark.
- The transformation cannot be expressed via existing transformers and a
  custom transformer would distort the ACON beyond readability.
- The task is exploratory/one-shot analysis, not a productionised pipeline.
- The runtime environment cannot install the engine package (rare — flag
  this as a real blocker, not a preference).

"I find native Spark easier" / "DLT is easier" are **not** valid reasons.

### Guardrails when answering Lakehouse Engine questions

- **Do not paste cached examples.** Fetch the page first; ACON keys evolve.
- **Cite the upstream URL** (`https://adidas.github.io/lakehouse-engine-docs/...`)
  in your answer so the user can verify.
- **If the upstream docs are unreachable**, say so explicitly rather than
  improvising — a fabricated ACON is worse than no answer.
- **Version**: if the user is working against a pinned version, prefer the
  GitHub repo at that tag over the published docs.

### Engine anti-patterns

- Treating the `lakehouse_engine_usage/...` / `reference/packages/...`
  paths above as local files. They are remote URLs — fetch them.
- Jumping straight to PySpark / Spark SQL for a pipeline task without first
  checking whether the engine covers it.
- Scaffolding DLT/SDP (`@dp.table`, `CREATE OR REFRESH STREAMING TABLE`,
  `dp.create_auto_cdc_flow`, …) for an internal pipeline.
- Answering "which transformer does X" from memory instead of fetching
  `reference/packages/transformers/` from `adidas.github.io/lakehouse-engine-docs/`.
- Mixing ACON keys from different algorithms (e.g. `dq_specs` shape inside a
  Reconciliator ACON) — each algorithm page lists its own supported keys.
- Writing a custom transformer or reader before confirming the built-in
  library does not already provide it.
