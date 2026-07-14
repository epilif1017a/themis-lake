# Audit

## Summary

Audit capabilities provide tamper-evident records of data access, changes, and administrative actions. They are the operational evidence layer for accountability (GDPR Art. 5(2)), the scoping mechanism for breach response (GDPR Art. 33), and the regulatory log floor for high-risk AI (EU AI Act Arts. 12, 19, 26(6)). Audit logs and lineage are not a nice-to-have — they are how compliance gets demonstrated.

## Principles

- **Log everything, alert selectively**. Capture all access and change events; surface only anomalies and policy violations. Volume is cheap; missing evidence is expensive.
- **Immutable trails**. Audit logs are append-only and stored separately from operational data with independent access controls. A compromise of the lakehouse must not be a compromise of its audit record.
- **Correlation-ready**. Every audit event carries enough context (actor, timestamp, resource, action, source IP, session) to reconstruct an end-to-end flow across systems without manual joins.
- **Retention independence**. Audit-log retention is set by regulatory floors and accountability needs, not by the lifecycle of the data described. The audit log outlives the table it describes.

> [!IMPORTANT]
> **GDPR Art. 30 (Records of processing activities) + Art. 5(2) (Accountability):** Audit logs, lineage, and Unity Catalog tags are the operational evidence behind the Art. 30 register. The controller must be able to demonstrate — not assert — compliance. Treat the audit layer as the proof, not as telemetry.

---

## What to Audit

| Event Category | Examples | Priority |
|---------------|----------|----------|
| Data access | SELECT on restricted tables, export/download, API reads | High |
| Data modification | INSERT, UPDATE, DELETE, MERGE on governed tables | High |
| Schema changes | CREATE/ALTER/DROP TABLE, column additions | Medium |
| Permission changes | GRANT, REVOKE, role assignments | High |
| Administrative actions | Cluster creation, job configuration, policy changes | High |
| Authentication events | Login, failed login, MFA challenges | High |
| Data movement | Cross-region copy, external share, export to file | High |
| AI inference | High-risk model inputs/outputs, prompts, completions, decisions | High |

> [!IMPORTANT]
> **GDPR Art. 30 + Art. 32(1)(d) + Art. 33 scoping:** The categories above are not telemetry preferences — they are the minimum surface needed to (a) produce Art. 30 records of processing, (b) run the Art. 32(1)(d) regular-testing programme for the effectiveness of technical measures, and (c) scope a personal-data breach within the 72-hour clock. If you cannot answer "which data subjects were affected, by which actor, at which time" from the audit log alone, you cannot meet Art. 33. See [incident_response.md](incident_response.md) for the clock.
>
> [!CAUTION]
> **EU AI Act Art. 12 (Automatic recording of events):** High-risk AI systems must automatically record events ("logs") over their lifetime to identify risk situations under Art. 79, support post-market monitoring, and enable deployer monitoring under Art. 26(5). Inference inputs, outputs, model version, and decision context for high-risk systems belong in the audit stream — not in a separate "ML telemetry" silo that nobody owns. See [ai.md](ai.md).

---

## Audit Event Schema

| Field | Description |
|-------|-------------|
| `event_id` | Unique identifier (UUID) |
| `timestamp` | UTC timestamp (millisecond precision) |
| `actor` | User or service account identity |
| `action` | Operation performed (SELECT, GRANT, DELETE, etc.) |
| `resource` | Fully qualified resource path (catalog.schema.table) |
| `result` | Success/failure |
| `source_ip` | Origin IP address |
| `session_id` | Session or request correlation ID |
| `justification` | Business reason (required for break-glass access) |
| `data_volume` | Rows/bytes accessed (for data access events) |
| `model_id` | For AI inference events: registry id + version |
| `purpose` | Declared purpose of processing (links to contract — see [data_contracts.md](data_contracts.md)) |

---

## Retention

| Log class | Floor | Driver |
| --- | --- | --- |
| Personal-data access and change audit | 7 years (or per local retention law) | GDPR Art. 30 evidence + sectoral law |
| High-risk AI system logs (provider) | 6 months minimum | EU AI Act Art. 19 |
| High-risk AI system logs (deployer) | 6 months minimum | EU AI Act Art. 26(6) |
| Authentication and admin actions | 7 years | Accountability + forensic scope |
| Break-glass events | 7 years | Accountability + supervisory review |

> [!IMPORTANT]
> **Audit retention is independent of data retention:** Erasure of a data subject's record under GDPR Art. 17 does **not** erase the audit log entries about who accessed that record. Audit logs are the controller's accountability evidence under Art. 30 / Art. 5(2) and are kept under their own schedule. The audit log entries themselves may contain personal data (actor identity, source IP) — minimise to what is needed for the accountability purpose and document the lawful basis (typically Art. 6(1)(c) legal obligation or 6(1)(f) legitimate interest).
>
> [!CAUTION]
> **EU AI Act Arts. 19 and 26(6) — 6-month log floor:** Providers retain high-risk-AI logs for at least 6 months; deployers do the same independently. This is a *floor*, not a target. Setting Databricks system-table retention to 90 days because "that's the default" violates Art. 19 for any high-risk AI workload. Pin retention in catalog properties and verify in CI.

---

## Data Lineage

Lineage tracks how data flows from source to consumption:

- Capture at pipeline execution time, not retroactively. Unity Catalog system tables are the source of truth; supplement with framework-level lineage (dbt, lakehouse-engine) for column-level granularity.
- Store column-level lineage where feasible — which source columns feed which target columns. Required for any column carrying personal data.
- Integrate with the catalog for visual exploration and impact analysis.
- Use for forward and reverse impact: "if this source changes, what downstream is affected?" *and* "this consumer just leaked — which sources fed it?"

> [!IMPORTANT]
> **GDPR Art. 33 breach scoping + Art. 17 erasure cascade:** Lineage is the engineering tool that answers "which downstream artefacts hold a copy of the affected data?" within the 72-hour clock. Without column-level lineage you scope by tribal knowledge, miss derived tables, and either over-report (reputation damage) or under-report (regulatory violation). Lineage is also the impact map for erasure cascades — see [data_contracts.md](data_contracts.md) for the consumer-notification path under Art. 19.

---

## Break-Glass Procedures

For emergency access outside normal permissions:

1. Requester provides justification and expected duration.
2. Two authorized approvers confirm (async approval via Slack/PagerDuty acceptable).
3. Temporary access granted with maximum 24-hour expiry.
4. All actions during break-glass are logged with enhanced detail (every statement, every row count, every export).
5. Mandatory post-incident review within 48 hours.
6. Audit committee notified automatically.

> [!WARNING]
> **GDPR Art. 5(2) Accountability + Art. 32(1)(d) (Regular testing of effectiveness):** Break-glass is the highest-risk privileged access path and the one most likely to fail an audit. The two-approver gate, enhanced logging, time-boxed expiry, and post-incident review are the demonstrable measures that make the access defensible. Quarterly, replay a sample of break-glass sessions and verify the audit trail reconstructs the full action set — that is the Art. 32(1)(d) evidence. See [access_control.md](access_control.md) for the role model and [incident_response.md](incident_response.md) for the post-incident path.

---

## Compliance Reporting

- Monthly access reports per domain steward — who accessed what, with anomalies flagged.
- Quarterly compliance dashboards (see [consumption.md](consumption.md)): policy violations, break-glass events, access anomalies, AI-log completeness.
- Annual audit package: pre-compiled evidence for external auditors (SOX, SOC 2, GDPR Art. 30 register extracts, EU AI Act technical-documentation pulls).
- Automated alerts for: failed-access bursts over threshold, off-hours bulk access to restricted data, bulk exports, AI-log gaps, retention drift.

> [!IMPORTANT]
> **The audit log is the breach-clock instrument:** Compliance reporting cadences (monthly, quarterly, annual) are accountability artefacts — they do **not** govern incident timelines. The GDPR Art. 33 72-hour clock and EU AI Act Art. 73 serious-incident clock run from awareness, regardless of the reporting calendar. Wire detection alerts directly into the incident path. See [incident_response.md](incident_response.md) for the clocks.

---

## Best Practices

- Store audit logs in a separate, dedicated schema (`audit.*`) with restricted write access — only the audit pipeline writes; Unity Catalog enforces it.
- Structured logging (JSON / Delta with typed columns) for machine parseability and downstream query.
- Near-real-time alerting for high-severity events: permission changes, bulk PII access, AI inference on previously unseen data categories.
- Test audit completeness as a CI job — periodically perform known actions and assert the expected audit records appear. This is Art. 32(1)(d) evidence.
- Integrity controls: hash chains or write-once storage (Delta with `delta.appendOnly = true`, object-lock on the underlying bucket) to detect tampering.
- Tag PII and special-category columns at the catalog so audit events automatically inherit classification — manual classification on each event drifts.

## Anti-patterns

- Audit logs stored in the same location as operational data — one compromise exposes both.
- Logging without monitoring — logs exist but nobody reviews them; the audit completeness test never runs.
- Free-text logs without structure — queryable only by humans, useless under a 72-hour clock.
- Audit retention shorter than the regulatory floor (GDPR Art. 30 evidence horizon or EU AI Act 6-month minimum).
- No break-glass procedure — access is either blocked in emergencies or permanently over-provisioned.
- AI inference treated as "model telemetry" outside the audit stream — fails EU AI Act Art. 12 by omission.
- Lineage captured only at the table level when personal data lives in specific columns — Art. 33 scoping is column-shaped.
- Erasure of audit-log entries because "the data subject was erased" — conflates Art. 17 with Art. 30 evidence retention.
