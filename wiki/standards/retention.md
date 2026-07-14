# Retention

## Summary

Retention defines how long each dataset lives, when it transitions to colder storage, and when it must be deleted. Under GDPR, retention is not a cost-control knob — it is a lawful-processing requirement tied to the *purpose* of each dataset. Under the EU AI Act, retention is a regulatory minimum: provider automatic logs run on a six-month floor, technical documentation on a ten-year floor. This standard ties both ends together: enforced minima, enforced maxima, automated execution.

## Principles

- **Policy-driven, not accidental**. Every table has an explicit retention policy declared in catalog metadata. "Keep forever" is a written decision with a justification, not a default.
- **Purpose-scoped**. Retention is set per processing purpose, not per table. A dataset feeding two purposes inherits the strictest applicable period — purposes do not negotiate.
- **Automated enforcement**. Lifecycle transitions and deletions are executed by scheduled jobs that produce audit evidence. Manual cleanup does not count.
- **Documented exceptions**. Legal hold, ongoing investigation, or regulatory minimum overrides the standard period — each with a written basis, named owner, and review date.
- **Strictest applicable period wins across regions**. Personal-data tables are tagged with their lawful basis and jurisdictional region; cross-border replication inherits the strictest applicable retention. See [transfers.md](transfers.md) for the Chapter V mechanism that must accompany any cross-region copy.

> [!IMPORTANT]
> **GDPR Art. 5(1)(e) (Storage limitation) + Art. 25(2) (Data protection by default):** Personal data must be kept "no longer than is necessary for the purposes for which the personal data are processed". Art. 25(2) extends this to the storage period itself — the default configuration of a system must limit retention to what the purpose requires. A table with no policy is a storage-limitation breach by omission. Wire the catalog so that "no `retention_policy` tag" blocks the table from being marked production-ready.

---

## Standard retention periods

Generic accountability framing — industry-specific minima (financial, health, sector regulators) are layered on top by the data owner and recorded against the affected dataset, not baked into platform defaults.

| Data Type | Retention | Rationale |
|-----------|-----------|-----------|
| Raw event data (bronze) | 90 days | Reprocessing window |
| Cleansed operational data (silver) | 2 years | Trend analysis, debugging |
| Business aggregates (gold) | Per purpose, default 3 years | Operational reporting; extend only on documented legal/business basis |
| PII data | Minimum necessary for purpose, max 2 years | GDPR Art. 5(1)(c) data minimisation + Art. 5(1)(e) |
| Audit logs (platform access, lineage) | 2 years | Accountability evidence — see [audit.md](audit.md) |
| AI automatic logs (high-risk systems) | Minimum 6 months | EU AI Act Art. 19 / Art. 26(6) |
| AI technical documentation | 10 years after placement on market | EU AI Act Art. 18 |
| Temporary/staging tables | 7 days | Pipeline intermediates |
| ML training snapshots | Tied to model lifecycle per [ai.md](ai.md); personal-data snapshots inherit Art. 5(1)(e) limit of the source purpose | Art. 11 / model-card reproducibility, bounded by storage limitation |

> [!CAUTION]
> **EU AI Act Art. 19 (Provider logs) + Art. 26(6) (Deployer logs):** Providers of high-risk AI systems must retain the automatically generated logs "for a period appropriate to the intended purpose of the high-risk AI system, of at least six months". Deployers carry the same six-month floor under Art. 26(6). This is a **minimum** — your retention policy on prediction logs, prompt/completion stores, and decision-trace tables cannot fall below it. Configure the deletion job to refuse to drop AI-log partitions younger than six months.

> [!IMPORTANT]
> **EU AI Act Art. 18 (Technical documentation):** Providers must keep the Art. 11 technical documentation, the quality management system documentation, conformity assessments, and EU declarations of conformity for **10 years after the AI system has been placed on the market or put into service**. Model cards, dataset documentation, evaluation reports, and post-market monitoring records ride this clock — see [ai.md](ai.md). Pipe these artefacts to immutable storage; do not let them sit in a developer's home directory.

---

## Lifecycle stages

```
Active → Warm → Cold → Archive → Delete
```

| Stage | Storage | Access | Cost |
|-------|---------|--------|------|
| Active | Hot (SSD/Delta) | Immediate query | $$$ |
| Warm | Standard (S3/ADLS) | Query with seconds latency | $$ |
| Cold | Infrequent access tier | Minutes to access | $ |
| Archive | Glacier/Archive tier | Hours to restore | Cents |
| Delete | Removed permanently — vacuum past time-travel window | N/A | Free |

> [!WARNING]
> **GDPR Art. 17 — Delete means delete:** Delta time travel, table history, and storage-tier soft-deletes preserve the data after a logical `DELETE`. An erasure request is only satisfied once the data is gone from all retained versions. Run `VACUUM` with a retention shorter than the next time-travel restore window for tables under erasure, and confirm that backup and archive tiers have purged on the same SLA. A "deleted but recoverable from snapshot" record is not deleted.

---

## Automation requirements

- Retention policy declared as Unity Catalog table properties (`retention_days`, `retention_purpose`, `legal_basis`).
- Scheduled job scans all tables daily, applies lifecycle transitions, emits per-action audit events to the log specified in [audit.md](audit.md).
- Deletion jobs are idempotent and produce signed audit evidence (table, partition, row count, timestamp, executor identity).
- Alert and block promotion to production for any table lacking a `retention_days` tag.
- Legal hold flag suspends deletion at the partition level with a documented holder and expected release date.

> [!IMPORTANT]
> **GDPR Art. 30(1)(f) (Records of processing):** The "envisaged time limits for erasure of the different categories of data" is a mandatory Art. 30 field. The retention metadata declared on the table is the operational source for this register — export it into the controller's Art. 30 record automatically. A retention spreadsheet maintained by hand alongside a separate enforcement job drifts within a quarter and turns Art. 30 into fiction. Cross-reference the contract field in [data_contracts.md](data_contracts.md).

---

## Erasure (right-to-be-forgotten)

> [!CAUTION]
> **GDPR Art. 17 (Right to erasure) + Art. 12(3) (Timing):** A valid erasure request must be acted on "without undue delay". Art. 12(3) sets a hard ceiling: respond within **one month** of receipt, extensible by a further **two months** for complex or high-volume requests — and the data subject must be informed of the extension and its reasons within the original one month. Engineer the deletion pipeline to complete inside one month by default; the two-month extension is a documented exception, not the planned path.

Erasure pipeline:

1. Identify all tables containing the subject's records via the PII inventory and the contract `pii_columns` field (see [pii_handling.md](pii_handling.md), [data_contracts.md](data_contracts.md)).
2. Delete, or irreversibly anonymise at the producer (silver or earlier) — anonymisation here means k-anonymity, generalisation, or suppression such that re-identification with reasonable means is not possible. Pseudonymisation alone does **not** satisfy Art. 17: under Art. 4(5) and Recital 26, pseudonymised data remains personal data because it can be re-identified using the separately held key/additional information.
3. Cascade to all downstream consumers — gold aggregates, semantic-layer caches, BI extracts — on the same SLA. See [consumption.md](consumption.md) for the downstream invalidation contract.
4. Vacuum time-travel history past the request timestamp.
5. Record the action, scope, and outcome in the erasure register; this is Art. 30 / Art. 5(2) evidence.

> [!TIP]
> Test the erasure pipeline against a synthetic subject quarterly. The first time you run it end-to-end should not be against a real Art. 17 request with a one-month clock.

---

## Operational defaults

- Default retention for new tables: 2 years, declared explicitly — not "2 years because nobody set it".
- Prefer table-level retention over per-column policies — per-column retention is achievable but expensive; if you need it, document why the table cannot be split.
- Document the legal basis and purpose for every retention period in the contract. "Because we always have" is not a basis.

## Anti-patterns

- No retention tag — storage grows unbounded and every erasure request becomes an archaeology project.
- "Keep everything forever" set as a platform default — direct breach of Art. 5(1)(e) and Art. 25(2).
- Manual deletion via ad-hoc SQL — inconsistent, unauditable, and unreviewable.
- Retention recorded in a spreadsheet disconnected from the enforcement job — the two will diverge and the spreadsheet will be the one shown to auditors.
- Logical `DELETE` without `VACUUM` past the time-travel window — Art. 17 not satisfied.
- AI prediction logs purged at 90 days because "they're noisy" — Art. 19 minimum is six months.
- Treating Art. 30(1)(f) as documentation work rather than a metadata export from the catalog.
