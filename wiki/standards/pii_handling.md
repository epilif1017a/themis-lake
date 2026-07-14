# PII Handling

## Summary

PII handling defines how personal data is ingested, stored, protected, and exposed across the lakehouse. Under GDPR, personal data is any information relating to an identified or identifiable natural person (Art. 4(1)) — including indirect identifiers, online identifiers, and pseudonymous keys. The engineering job is to make minimisation, protection, and erasure enforceable in code, not in policy documents — and to bind every grant to a recorded purpose so that purpose limitation (Art. 5(1)(b)) has a hook in the platform rather than only in policy.

## Principles

- **Minimise collection**. Only ingest PII that serves a documented business purpose. Fields with no declared purpose do not enter bronze.
- **Protect early**. PII is pseudonymised or masked at silver. Bronze retains raw PII under restricted access and short retention only.
- **Separate storage**. Direct identifiers live in dedicated tables/columns that can be deleted, rotated, or revoked independently of analytical data.
- **Bind grants to a recorded purpose**. Every PII grant is tied to a documented processing purpose in the catalog. This is an access-governance mechanism that *supports* Art. 5(1)(b) purpose limitation (which prohibits further processing incompatible with the original collection purpose); it does not, by itself, satisfy it — compatibility of new purposes is a separate assessment.

> [!CAUTION]
> **GDPR Recital 26 + Art. 4(5) — Pseudonymisation is NOT anonymisation:** Pseudonymised data is *still personal data* and remains in scope of GDPR. Anonymisation must be *irreversible* — no party (including the controller) can re-identify by reasonable means. If you hold the mapping key, the surrogate, the salt, or a quasi-identifier set that supports linkage, the data is pseudonymous, not anonymous. Misclassifying pseudonymous data as anonymous is the most common compliance failure in lakehouse design.

> [!IMPORTANT]
> **GDPR Art. 25(1) — Data protection by design:** Pseudonymisation, minimisation, and access scoping are implemented as platform defaults in the bronze→silver→gold pipeline, not bolted on per use case. Art. 32(1)(a) names pseudonymisation and encryption as appropriate technical measures — they need to be testable artefacts in CI, not aspirations.

## PII Categories

| Category | Examples | Handling |
|----------|----------|----------|
| Direct identifiers | Name, email, phone, SSN, passport | Pseudonymise or remove in silver |
| Indirect identifiers | IP address, device ID, precise location | Hash or generalise in silver |
| Special-category (Art. 9) | Non-exhaustive examples: racial or ethnic origin, political opinions, religious or philosophical beliefs, trade-union membership, genetic data, biometric data (when processed for unique identification), health, sex life, sexual orientation | Explicit Art. 9(2) condition required; restricted access; encrypted at rest; minimum retention |
| Criminal-conviction data (Art. 10) | Offences, suspected offences, sentences | Processed only under official authority or specific legal basis; strictest access |
| Financial | Credit card, bank account, salary | Tokenise; restrict and isolate per the column's classification (industry-specific frameworks such as PCI-DSS are out of scope of this document) |

> [!IMPORTANT]
> **GDPR Art. 4(1), Art. 9, Art. 10 — Classification drives controls:** "Personal data" is broader than name and email — it includes IP addresses, device IDs, cookie identifiers, and pseudonymous keys. Special-category data (Art. 9) requires an Art. 9(2) condition *in addition to* an Art. 6 lawful basis; processing without one is unlawful regardless of access control. Criminal-conviction data (Art. 10) needs official authority or specific Union/Member-State law. Tag the category in Unity Catalog at ingestion — downstream masking, retention, and DPIA triggers depend on it.

## Protection Techniques

| Technique | Description | Use When |
|-----------|-------------|----------|
| Pseudonymisation | Replace with consistent surrogate key (reversible via separately-held key) | Need to re-identify for a defined purpose (still personal data) |
| Anonymisation | Irreversibly remove re-identification potential (techniques include k-anonymity and its extensions l-diversity/t-closeness, and differential privacy — note that k-anonymity alone is widely shown to be vulnerable to linkage attacks and is generally not sufficient to claim anonymisation under EDPB Opinion 05/2014; only differential privacy provides a formal guarantee) | Out-of-scope of GDPR only if genuinely irreversible by reasonable means per Recital 26 |
| Tokenisation | Replace with random token; vault stores mapping | Payment data, PCI scope reduction |
| Masking | Partially obscure (`j***@email.com`) | Display, logs, support tooling |
| Generalisation | Reduce precision (exact age → age band; lat/lon → region) | Analytics that tolerate lower resolution |
| Encryption | Column-level encryption with restricted key access | Special-category data, restricted columns |

## Layer-by-Layer Approach

| Layer | PII State | Access |
|-------|-----------|--------|
| Bronze | Raw (as-ingested) | Platform admins + owning pipeline service principal only |
| Silver | Pseudonymised / hashed; re-identification key in separate vault | Data engineers in owning domain |
| Gold | Aggregated, generalised, or removed | Internal or Confidential per [data_contracts.md](data_contracts.md) |

> [!IMPORTANT]
> **GDPR Art. 25(2) + Art. 32 — Default minimisation and access scoping:** By default, the maximum number of natural persons should not have access to personal data without intervention. Enforce this in Unity Catalog: bronze PII grants are time-bound, attached to a documented lawful basis (Art. 6, and Art. 9(2) for special category), audited per [audit.md](audit.md), and tied to a retention floor — not a perpetual `SELECT` to a group.

> [!WARNING]
> **GDPR Art. 35 — DPIA trigger:** Large-scale processing of special-category data, systematic monitoring, or combining datasets in ways that produce new insights about individuals requires a Data Protection Impact Assessment *before* processing starts. Adding an Art. 9 column to silver without a DPIA-on-file is a procedural failure with regulatory weight.

## Implementation Guidelines

- Tag all PII columns in Unity Catalog with `contains_pii = true`, `pii_category` (direct/indirect/special/criminal/financial), and `lawful_basis` (Art. 6 sub-paragraph; Art. 9(2) condition if applicable).
- Apply column-level masking via Unity Catalog column masks or dynamic views — never duplicate tables for "masked vs unmasked" variants.
- Maintain a PII registry (see below): every PII field, location, purpose, lawful basis, retention, and downstream consumers.
- Implement deletion pipelines for right-to-erasure requests with cascade through silver, gold, and registered consumers.
- Log every access to PII-tagged columns with subject, purpose, query, and timestamp per [audit.md](audit.md).
- Pseudonymisation keys live in a separate vault with separate access control — Art. 4(5) GDPR requires the additional information that could re-identify a subject to be "kept separately and... subject to technical and organisational measures" to ensure non-attribution.

## PII Registry

The registry is the operational backbone of erasure, breach scoping, and records of processing.

| Field | Notes |
| --- | --- |
| `column_fqn` | `catalog.schema.table.column` |
| `pii_category` | direct / indirect / special / criminal / financial |
| `lawful_basis` | GDPR Art. 6(1)(a)–(f); plus Art. 9(2) condition where applicable |
| `purpose` | Specific, explicit, legitimate (Art. 5(1)(b)) |
| `retention` | Per [retention.md](retention.md) |
| `downstream_consumers` | Registered contract consumers (per [data_contracts.md](data_contracts.md)) |
| `subject_lookup_key` | How to find a subject's records here for erasure/access |
| `protection` | Pseudonymisation / masking / tokenisation / encryption method |

> [!IMPORTANT]
> **GDPR Art. 30 — Records of processing:** The PII registry, together with the contract registry and sub-processor inventory (per [transfers.md](transfers.md)), constitutes the controller's Art. 30 record. It must enumerate processing purposes, categories of data and subjects, recipients, transfers, retention, and security measures. Supervisory authorities can request it at any time. A registry maintained by hand in a spreadsheet diverges from reality within a quarter — generate it from catalog tags and contract YAML.

## Deletion / Right to Erasure

1. Receive erasure request (subject access request, DPO ticket, customer-portal trigger).
2. Look up all tables containing the subject's data via PII registry and subject-lookup keys.
3. Execute deletion in bronze (or mark for cryptographic expiry if append-only / immutable storage).
4. Propagate through silver and gold via tombstone, CDC, or targeted `DELETE` / `MERGE` — Delta supports point deletes; do not rely on full re-derivation alone.
5. Notify registered downstream consumers via the contract registry.
6. Confirm completion and log compliance event for the supervisory-authority record.

> [!CAUTION]
> **GDPR Art. 17 + Art. 12(3) — Erasure SLA:** Respond to a data-subject request "without undue delay and in any event within **one month** of receipt". Extendable by **two further months** where requests are complex or numerous, but you must inform the subject of the extension and reasons **within the first month**. The "30 days" rule of thumb is wrong if treated as a hard ceiling — one month is the legal clock, and silence past 30 days while you "scope" the work is itself a violation.

> [!CAUTION]
> **GDPR Art. 19 — Cascade notification:** The controller must communicate every erasure (and rectification, and restriction) to *each recipient* to whom the personal data was disclosed, unless impossible or disproportionate. The consumer registry in [data_contracts.md](data_contracts.md) is what makes "we don't know who got the data" indefensible. Erasure that stops at gold without notifying registered consumers is incomplete.

> [!NOTE]
> **Breach scoping depends on this:** Without an accurate PII registry and lineage, the GDPR Art. 33 72-hour breach clock (see [incident_response.md](incident_response.md)) becomes archaeology. Invest here so that scope questions are queries, not investigations.

## Bias Detection and Special-Category Data

Fairness testing on AI/ML systems often needs access to special-category data (ethnicity, gender, disability) to measure disparate impact — exactly the data Art. 9 normally prohibits processing.

> [!IMPORTANT]
> **EU AI Act Art. 10(5) — Bias-detection exception:** Providers of high-risk AI systems may process special-category data *to the extent strictly necessary* for bias detection and correction, provided appropriate safeguards apply: pseudonymisation where the purpose can be achieved that way, technical limitations on re-use, strict access controls, no transmission to third parties, deletion once bias monitoring is complete, and documentation in the technical file. This operates as a narrow derogation from the Art. 9(1) GDPR prohibition (anchored, per AI Act Recital 70, in the substantial-public-interest basis at Art. 9(2)(g)) — not a licence to retain Art. 9 data in gold for general analytics.

Engineering implications:

- Special-category attributes used for fairness testing live in a separate, access-controlled silver table, not in the model's training feature set unless strictly required.
- Access is logged and time-bound to the fairness assessment window.
- The technical file (per EU AI Act Art. 11) records the Art. 10(5) basis, safeguards, and retention.

## Cross-references

- Cross-border transfer of PII (including embeddings and pseudonymous keys) — [transfers.md](transfers.md).
- Contract metadata for `pii_columns`, `lawful_basis`, and consumer registration — [data_contracts.md](data_contracts.md).
- Breach detection, 72-hour clock, and Art. 34 communication — [incident_response.md](incident_response.md).
- PII surfaced (or hidden) in dashboards, reports, and self-service — [consumption.md](consumption.md).

## Anti-patterns

- Pseudonymous data treated as anonymous because "the names are gone" — Recital 26 says otherwise.
- PII in table names, column names, or partition keys — makes deletion an `ALTER TABLE` exercise instead of a `DELETE`.
- Access control as the *only* control — one misconfigured grant exposes raw PII. Pair with masking and encryption.
- No PII registry, or one maintained by hand — erasure becomes archaeology and Art. 30 records cannot be produced.
- Bronze PII grants with no documented Art. 6 basis and no retention floor — Art. 25(2) violation by default.
- Special-category data co-located with general analytics features "because we might need it for fairness" — Art. 10(5) requires strict necessity and separation.
- Erasure pipeline that stops at gold and never notifies registered consumers — Art. 19 violation.
- Embeddings and hashes treated as non-personal data when they remain linkable to a subject.
