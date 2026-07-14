# Data Classification

## Summary

Data classification assigns sensitivity levels to datasets, driving downstream decisions about access control, encryption, retention, transfer mechanisms, incident severity, and DPIA scope. Classification is not metadata garnish — it is the routing key for every other compliance control in the lakehouse.

## Principles

- **Classify at ingestion**. Every dataset receives a classification when first onboarded. No unclassified data in production — pipelines refuse to land bronze writes without a classification tag.
- **Inherit highest**. A derived table combining sources of different levels inherits the maximum. Inheritance is computed from lineage, not declared by hand.
- **Tag in catalog, enforce in policy**. Classification is stored as Unity Catalog tags and read by access policies, encryption settings, masking views, and retention jobs. Documentation alone is not enforcement.
- **Review on change, not just on calendar**. Annual review is a floor. Schema changes, new joins, new consumers, and new processing purposes each re-trigger review through the [data_contracts.md](data_contracts.md) flow.

> [!IMPORTANT]
> **GDPR Art. 25 (Data protection by design and by default):** Classifying at ingestion — refusing unclassified data into bronze — is the engineering implementation of Art. 25. Defaults must be the most protective option: an unclassified or ambiguous dataset is treated as Restricted until reclassified, never as Internal. Classification gates wired into the ingestion pipeline are auditable evidence of "appropriate technical and organisational measures".

> [!IMPORTANT]
> **GDPR Art. 5(2) (Accountability):** The "inherit highest" rule, computed automatically from lineage rather than declared by hand, is how a controller demonstrates that derived datasets retain the protection of their most sensitive input. Manual inheritance drifts; lineage-driven inheritance is provable.

## Classification Levels

| Level | Label | Description | Examples |
|-------|-------|-------------|----------|
| 1 | Public | No restriction on access or sharing | Marketing content, public pricing |
| 2 | Internal | Available to all authenticated employees | Aggregated metrics, internal wiki |
| 3 | Confidential | Restricted to specific teams with business need | Revenue data, customer segments, contracts |
| 4 | Restricted | Highly sensitive, strict access controls | PII, special-category data, financial records, health data, credentials |

> [!WARNING]
> **GDPR Art. 9 (Special categories of personal data):** Data revealing racial or ethnic origin, political opinions, religious or philosophical beliefs, trade-union membership; genetic data; biometric data processed for the purpose of uniquely identifying a natural person; data concerning health; data concerning a natural person's sex life or sexual orientation — all are prohibited from processing unless one of the Art. 9(2) conditions applies (explicit consent, employment/social security law, vital interests, public-interest research, etc.). These categories MUST be tagged `sensitivity_level = restricted` AND carry an additional `special_category` tag identifying the Art. 9(1) sub-category and the Art. 9(2) justification. "Restricted" alone is not enough — the Art. 9(2) basis is the gate that lets the data exist in the first place.

> [!WARNING]
> **GDPR Art. 10 (Personal data relating to criminal convictions and offences):** Criminal-convictions data may only be processed under the control of official authority or when specifically authorised by EU or Member State law providing appropriate safeguards. If a dataset contains conviction or offence data (background checks, fraud blacklists, sanctions hits), tag it `restricted` + `criminal_data = true` and reject ingestion unless the controlling authority and legal basis are recorded in the [data_contracts.md](data_contracts.md) `lawful_basis` field.

> [!IMPORTANT]
> **GDPR Art. 6 (Lawful basis):** Every dataset above Public requires a recorded Art. 6 lawful basis at the contract layer, not just at the form-collection layer. The classification tag drives the *protection*; the lawful basis drives the *permission to process*. Both are required, and they are independent fields.

## What Classification Drives

| Concern | Public | Internal | Confidential | Restricted |
|---------|--------|----------|--------------|------------|
| Access model | Open | Auth required | Team-scoped RBAC | Named individuals + approval |
| Encryption at rest | Platform default | Platform default | Required (AES-256) | Required + customer-managed key rotation |
| Encryption in transit | TLS | TLS | TLS 1.2+ | mTLS preferred |
| Retention | No limit | Policy-driven | Policy-driven | Minimised, deletion enforced (per [retention.md](retention.md)) |
| Audit logging | Basic | Basic | Detailed | Detailed + alerting |
| Masking in lower envs | None | None | Required | Required |
| Cross-border transfer | Allowed | Allowed | Mechanism required (see [transfers.md](transfers.md)) | Mechanism + TIA + supplementary measures |
| Incident default severity | SEV-3 | SEV-3 | SEV-2 | SEV-1 (see [incident_response.md](incident_response.md)) |

> [!CAUTION]
> **GDPR Art. 35 (Data Protection Impact Assessment):** A DPIA is required when processing is "likely to result in a high risk to the rights and freedoms of natural persons" — in particular for large-scale special-category processing, systematic monitoring, or automated decision-making with significant effects. Treat the `restricted` tier as the DPIA trigger: any new processing purpose involving Restricted data requires a DPIA filed before the pipeline is promoted to prod. The classification tag is what the platform reads to refuse the promotion until the DPIA reference is attached.

> [!TIP]
> **EU AI Act Art. 10(5) (Bias detection on special-category data):** Processing of special-category data is permitted to the extent strictly necessary to detect and correct bias in high-risk AI systems, subject to safeguards: appropriate technical and organisational measures, pseudonymisation, access logging, and deletion when bias monitoring no longer requires it. Tag these datasets `restricted` + `purpose = bias_monitoring` + `ai_act_art_10_5 = true`, route through a dedicated catalog with row-level access logging, and wire deletion to the model's retirement (see [ai.md](ai.md)).

## Tagging Requirements

- `sensitivity_level = {public, internal, confidential, restricted}` at table level.
- `domain = {finance, marketing, product, hr, engineering}` at table level.
- `contains_pii = {true, false}` at table level; column-level `pii_category` tags on the specific columns (see [pii_handling.md](pii_handling.md)).
- `special_category` and `criminal_data` flags on table level where applicable; column-level tags identifying the precise Art. 9(1) sub-category.
- `lawful_basis` (GDPR Art. 6 reference, and Art. 9(2) / Art. 10 reference where required) at table level — mirrors the [data_contracts.md](data_contracts.md) field.

Tags are written from the contract YAML, not edited in the catalog UI — UI edits drift from source of truth and break the deployment gate.

## Classification Workflow

1. Data owner submits classification proposal during onboarding, referencing the [data_contracts.md](data_contracts.md) entry.
2. Data steward reviews, confirms or upgrades the level based on content analysis (column-name patterns, sample scans, declared purpose).
3. Tags are applied in catalog via contract-driven automation. Automated PII/special-category detection runs on first ingestion and proposes upgrades.
4. Access controls, encryption settings, masking, and retention policies are enforced from the tags by Unity Catalog policies — no human applies them per-table.
5. Re-review triggered by: schema change, new consumer registration, lineage change pulling in a higher-classified source, or 12-month timer (whichever first).

## Anti-patterns

- Classifying everything as "Confidential" to avoid thinking — defeats the purpose, blocks legitimate access, and dilutes the meaning of Restricted.
- Tagging `sensitivity_level = restricted` on special-category data without identifying *which* Art. 9(1) sub-category and the Art. 9(2) basis — the protection tier is set, the legal permission isn't.
- Classification stored only in spreadsheets disconnected from the platform — policies cannot read a spreadsheet.
- Manual inheritance — derived tables carrying a lower classification than their inputs because nobody propagated it.
- One-time classification with no re-review trigger when consumers, purposes, or lineage change.
- Treating classification tags as informational while access control is configured separately — drift is then a question of when, not if.
- Restricted-tier processing promoted to prod without a DPIA reference attached to the contract.
