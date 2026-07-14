# Data Contracts

## Summary

A data contract is the negotiated, versioned interface between a data producer and its consumers — schema, semantics, freshness, ownership, and the allowed change protocol. Contracts move from implicit ("the table is what it is") to explicit, making schema drift, breaking changes, and stewardship visible at code-review time. Internally, contracts govern producer → consumer relationships across teams. Externally, the same artefact backs Data Processing Agreements under GDPR Art. 28 when a processor is involved.

## Principles

- **The schema is the API**. Tables and topics are interfaces. They change with the discipline of a public API — semantic versioning, deprecation windows, consumer notification.
- **Producer is accountable, consumer is informed**. The producer owns the contract. Consumers subscribe and are notified of changes. Silent breakage is a process failure, not a consumer mistake.
- **Contracts are tested**. Contract tests run in CI on every change to the producer; deployment is blocked on contract violation.
- **One contract per logical interface**. A table can have multiple consumers but one contract. Branching contracts per consumer is duplication and breaks single source of truth.

> [!IMPORTANT]
> **GDPR Art. 28 (Processor):** When a producer or consumer of a data contract is a separate legal entity processing personal data on your behalf (or vice versa), Art. 28 requires a Data Processing Agreement specifying: subject-matter and duration, nature and purpose, type of data and categories of subjects, controller obligations and rights. The technical contract (schema, retention, deletion semantics) is the operational backbone of the legal DPA — keep them aligned. A DPA that says "data deleted on request" while the underlying contract has no deletion mechanism is unenforceable.

> [!WARNING]
> **GDPR Art. 5(2) Accountability + Art. 24:** The controller must be able to *demonstrate* compliance. Data contracts version-controlled in git, with named owners and tested in CI, are the operational evidence of "appropriate technical and organisational measures". Verbal agreements between teams are not evidence.

---

## Contract content

| Field | Required | Notes |
| --- | --- | --- |
| `name` | yes | Fully-qualified resource: `catalog.schema.table` or topic name |
| `version` | yes | Semantic version `MAJOR.MINOR.PATCH` |
| `owner` | yes | Producing team and named DRI |
| `consumers` | yes | Registered downstream consumers (team + system) |
| `purpose` | yes | What this data is for. Limits lawful repurposing. |
| `schema` | yes | Column names, types, nullability, descriptions |
| `keys` | yes | Primary key, foreign keys, surrogate keys |
| `grain` | yes | One row = one what? |
| `slas` | yes | Freshness, completeness, availability |
| `dq_expectations` | yes | The checks that run on every write (see [testing.md](testing.md)) |
| `pii_columns` | conditional | Columns containing personal data, with classification (see [pii_handling.md](pii_handling.md)) |
| `lawful_basis` | conditional | GDPR Art. 6 (and Art. 9 if applicable) basis for processing personal data |
| `retention` | yes | Per [retention.md](retention.md) |
| `transfer_mechanism` | conditional | If cross-border, per [transfers.md](transfers.md) |
| `change_policy` | yes | Notice period, deprecation policy, breaking-change escalation |
| `lineage_upstream` | yes | Source tables/streams this contract is derived from |

---

## Versioning

Semantic versioning applied to data:

| Change | Bump | Producer obligation |
| --- | --- | --- |
| Patch (clarification, fixed typo, metadata) | `x.y.Z` | None |
| Additive (new nullable column, new optional field) | `x.Y.0` | Notify consumers |
| Breaking (rename, drop, type narrowing, semantic change, NOT NULL added) | `X.0.0` | Deprecation window + dual-write + consumer migration |

Breaking changes are not blocked — they are *managed*. Default deprecation window: 90 days. Critical consumers (regulatory reporting, billing) negotiate longer.

---

## Producer-side enforcement

```yaml
# contracts/gold.sales.fct_orders.yaml
name: gold.sales.fct_orders
version: 2.3.0
owner:
  team: sales-data
  dri: jane.doe@example.com
purpose: >
  Authoritative paid-order facts for finance reporting, sales analytics,
  and customer lifetime value modelling.
schema:
  - name: order_sk
    type: string
    nullable: false
    description: SHA-256 of order_id
  - name: customer_sk
    type: string
    nullable: false
    pii: pseudonymous_identifier
keys:
  primary: [order_sk]
  foreign:
    - {column: customer_sk, references: gold.customer.dim_customer.customer_sk}
grain: one paid order, one row
slas:
  freshness_minutes: 30
  completeness_pct: 99.5
  availability_pct: 99.9
dq_expectations:
  - not_null: [order_sk, customer_sk, order_date_utc]
  - unique: [order_sk]
  - accepted_range: {column: order_total_amount, min: 0}
pii_columns:
  - customer_sk        # pseudonymous; re-identification key held in silver
lawful_basis: contract  # GDPR Art. 6(1)(b)
retention:
  policy: gold_7_years
transfer_mechanism: none  # data stays in eu-west-1
change_policy:
  breaking_notice_days: 90
  deprecation_channel: "#data-contracts"
lineage_upstream:
  - silver.sales.fct_order_lines
```

- Contract YAML is the source of truth. Pipeline CI parses it and generates the schema enforcement, the DQ tests, and the catalog tags.
- Pull requests against the contract require approval from both producer DRI and registered consumer DRIs for breaking changes.

---

## Consumer registration

Consumers register against a contract version. The platform then knows who to notify and who must be deprecated through.

```yaml
# contracts/consumers/finance.month_end_close.yaml
contract: gold.sales.fct_orders
min_version: "2.0.0"
max_supported: "2.x.x"
owner:
  team: finance-systems
  dri: mike.lee@example.com
purpose: >
  Monthly revenue close — feeds GL reconciliation.
```

> [!IMPORTANT]
> **GDPR Art. 5(1)(b) (Purpose limitation):** The `purpose` declared in the contract is the lawful processing scope for personal data flowing through it. A consumer registering with a different purpose is conducting new processing and needs its own Art. 6 lawful basis. Surface the purpose mismatch at contract-registration time, not in incident post-mortems.

---

## Erasure and rectification

When a personal-data erasure (GDPR Art. 17) or rectification (Art. 16) request arrives, the contract is the impact map:

1. Find all contracts where the data subject's records are present (PII columns + classification).
2. Execute deletion/correction in the producer (silver or earlier).
3. Propagate to all registered consumers via the contract's deletion semantics (CDC, tombstone, full re-derivation).
4. Confirm consumers have applied — Art. 17(2) and Art. 19 require notifying recipients.

> [!IMPORTANT]
> **GDPR Art. 19 (Notification obligation regarding rectification, erasure or restriction):** The controller must communicate any rectification, erasure, or restriction of processing to each recipient to whom the personal data was disclosed, unless this proves impossible or involves disproportionate effort. The consumer registry on the contract makes "we don't know who got the data" indefensible.

---

## Anti-patterns

- "Just join the table" — no contract, no SLA, no notification, no recourse when it breaks.
- Per-consumer custom views growing into a forest of `vw_*_for_finance` tables — fragments truth and obscures lineage.
- Schema migrations applied with `ALTER TABLE` in a notebook, bypassing the contract YAML.
- Contracts checked into git but never CI-validated — they drift from the running pipeline and become misleading documentation.
- Treating contracts as documentation only — the engineering value is in the tests and deployment gate, not the YAML itself.
- Erasure requests handled by tribal knowledge of "which tables hold customer data" instead of contract metadata.
- Cross-team data sharing without an Art. 28 DPA when the receiving team is a separate controller/processor.
