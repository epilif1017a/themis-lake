# Consumption (Metrics, Dashboards, Reporting, Self-Service)

## Summary

Consumption standards govern how data leaves the lakehouse and reaches a decision-maker: defined metrics, dashboards, scheduled reports, and self-service exploration. The same gold-layer contract applies to all four — the difference is delivery mode, not data source.

> [!IMPORTANT]
> **Metric / KPI definitions live in this file, not in an ai-dev-kit skill.** Use the [`create-metric`](../../skills/create-metric/) skill to add a new KPI — it wraps the definition contract below. Do not define KPIs ad-hoc in a dashboard or notebook; the semantic layer is the single source of truth.

## Principles

- **Single source of truth**. Every KPI has one canonical definition in the semantic layer. Recomputing it in a dashboard or report is the most common source of conflicting numbers.
- **Gold-only consumption surface**. BI tools, scheduled reports, and self-service users connect to gold or the semantic layer. Bronze and silver are off-limits — exposure of pre-conformed data leaks PII and breaks accuracy guarantees.
- **Ownership is non-optional**. Every metric, dashboard, and recurring report has a named owner. Orphaned content rots silently and is the most common cause of "the number is wrong" incidents.
- **Freshness is a contract, not a comment**. SLA on each artefact — refresh cadence and acceptable staleness — declared in code, alerted on breach.

> [!IMPORTANT]
> **GDPR Art. 5(1)(d) (Accuracy):** Personal data must be "accurate and, where necessary, kept up to date". A dashboard or report showing stale customer attributes after an erasure or rectification request is a breach of the accuracy principle, not just a UX problem. Wire erasure cascades through to the gold layer and invalidate caches on the same SLA as you propagate them.

> [!WARNING]
> **GDPR Art. 22 (Automated individual decision-making):** If a dashboard's output triggers an automated decision producing legal or similarly significant effects (credit, hiring, pricing, eligibility), Art. 22 applies — the data subject has the right to human intervention, to express their view, and to contest the decision. Document the decision flow and the human-review path. A "dashboard recommends, system auto-applies" loop is in scope even if a human nominally clicks a button.

> [!IMPORTANT]
> **EU AI Act Art. 50 (Transparency to natural persons):** Where Art. 50 applies — chatbot interactions, emotion recognition, biometric categorisation, deepfakes, and AI-generated/manipulated text published to inform the public on matters of public interest (Art. 50(4)) — the AI nature of the content must be disclosed clearly and distinguishably to the natural person, at the latest at the time of first interaction or exposure. Internal analytics summaries (Genie, AI/BI commentary) are not strictly in Art. 50 scope, but treat the disclosure pattern as the default: any AI-generated text in a dashboard is co-located with a visible "AI-generated" label so the obligation is met automatically when an internal dashboard turns into an external one.

---

## Metrics

### Definition contract

| Field | Required | Notes |
| --- | --- | --- |
| `name` | yes | `snake_case`, globally unique (e.g., `monthly_active_users`) |
| `display_name` | yes | Human-readable label |
| `formula` | yes | Semantic-layer expression — SQL or dbt/Cube/LookML |
| `grain` | yes | Time grain (daily, weekly, monthly) |
| `dimensions` | yes | Allowed slice-by dimensions — anything else is undefined behaviour |
| `owner` | yes | Team or individual (DRI) |
| `freshness_sla` | yes | Max acceptable staleness from event time |
| `source_tables` | yes | Gold tables backing the metric |
| `tags` | optional | Business domain, regulatory tags (e.g., `gdpr_art22 = true`) |
| `deprecation` | optional | `deprecated_from`, `replacement`, `sunset_date` |

### Rules

- Metrics live in the semantic layer, version-controlled, reviewed.
- Composition over duplication: `conversion_rate = orders / sessions` references the leaf metrics — it doesn't recompute from raw.
- Deprecation is explicit: mark deprecated, set a sunset date, redirect dashboards before deletion. Silent deletion breaks downstream BI.
- Alert on SLA breach: stale metrics page the owner, not the consumer.

---

## Dashboards

### Layout convention

- **Row 1**: title, date-range selector, key filters.
- **Row 2**: 3–5 single-value KPI cards.
- **Row 3+**: time-series → breakdowns → tables.
- 12 tiles max per page. >10s load time is a defect.

### Chart selection

| Question type | Chart |
| --- | --- |
| Trend over time | Line |
| Part-of-whole (≤5 segments) | Stacked bar or donut |
| Comparison across categories | Horizontal bar |
| Distribution | Histogram or box plot |
| Single value with context | KPI card with sparkline |

### Refresh cadence

| Dashboard type | Refresh | Cache TTL |
| --- | --- | --- |
| Executive | Daily 06:00 UTC | 24h |
| Operational | Hourly | 1h |
| Real-time | Streaming / 5 min | none |

### Rules

- Use semantic colours for status (green=good, red=bad); categorical palettes for dimensions.
- "Last refreshed" timestamp visible on every dashboard.
- Annotate known anomalies (outages, migrations, holidays) on time series.
- Archive dashboards with zero views in 90 days. Owners get one nudge before archival.
- Certified vs exploratory content is visually distinguishable.

---

## Reporting (scheduled outputs)

### Cadence framework

| Cadence | Use case | Delivery window | Audience |
| --- | --- | --- | --- |
| Real-time | Alerting, anomalies | Immediate | On-call, ops |
| Daily | Operational KPIs | Before 08:00 local | Team leads |
| Weekly | Sprint metrics, summaries | Monday AM | Managers |
| Monthly | Business reviews, close | By business day 3 | Directors, finance |
| Quarterly | OKR, strategic reviews | Within 1 week of quarter end | Executives |

### Rules

- Automated, orchestrator-driven (Airflow, Workflows). No cron-on-a-laptop.
- Pre-distribution DQ gate: abort and alert if source freshness/volume checks fail.
- Self-documenting: every report carries `generated_at_utc`, data freshness, owner, methodology link.
- Idempotent: re-running for the same period produces identical output.
- Circuit breaker: 3 consecutive failures escalates to owner.

> [!IMPORTANT]
> **GDPR Art. 5(1)(c) (Data minimisation) + Art. 32 (Security of processing):** Scheduled reports are a recurring egress channel. Minimise: only include the attributes the recipient needs; only address the recipients with a documented purpose. Secure: encrypted transport (TLS), recipient verification on every send (a stale distribution list is a breach waiting to happen). Reports containing personal data sent over plain SMTP fail Art. 32.

---

## Self-service

### Access tiers

| Tier | Role | Access | Publish? |
| --- | --- | --- | --- |
| Explorer | Business user | Pre-built dashboards, filtered views | No |
| Analyst | Data-literate user | Gold + semantic layer + ad-hoc | Team-scoped |
| Power user | Senior analyst | Gold + silver read-only, custom models | Org-wide w/ review |
| Developer | Data engineer/scientist | All layers | Via CI/CD |

### Rules

- Semantic layer is the analyst's interface — not raw gold tables. Joins, business logic, RLS live there.
- Tool consolidation: more than 2 BI tools for the same use case fragments truth. Pick, certify, sunset alternatives.
- Office-hours channel for analyst support — reduces shadow-IT dashboards.
- Quarterly review: identify heavy queries, popular datasets, abandoned content.

> [!WARNING]
> **GDPR Art. 5(1)(b) (Purpose limitation) + Art. 25(2) (Data protection by default):** Self-service does not authorise repurposing personal data. An analyst exploring "for a new use case" is conducting new processing, which requires a fresh lawful basis under Art. 6 (and Art. 9 for special-category data). Enforce at the platform level: row-level security in the semantic layer, masking at the catalog, purpose tags surfaced in the BI tool. "Everyone can query gold" without purpose limitation breaks Art. 5(1)(b).

---

## Anti-patterns

- Two dashboards computing "revenue" with slightly different filters and no owner to reconcile.
- Metric definitions buried in dashboard SQL or notebook code instead of the semantic layer.
- Reports pulled directly from bronze/silver bypassing gold contracts.
- Daily reports nobody reads — check open/click rates quarterly; sunset the ignored ones.
- Self-service without a semantic layer — every analyst rewrites the same join.
- BI-tool permissions used as the primary access control without Unity Catalog enforcement underneath — one misconfigured share exposes everything.
- AI-generated insights shown without Art. 50 disclosure.
- Stale distribution lists for personal-data reports.
