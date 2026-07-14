# Themis Lake Standards — Index

## How to use this index

- Read this file first.
- For a topic-driven question, jump to **Topics** and follow the file at the listed `Path:`.
- For a regulation-driven question ("where do we handle GDPR Art. 17?", "which file owns EU AI Act Art. 12?"), use the **Regulation map** at the bottom — it routes article numbers to the file(s) that cover them.
- Prefer summaries before reading full content. Avoid reading more than necessary.

---

## Topics

### Data Modeling

Path: standards/data_modeling.md

Keywords: medallion architecture, bronze silver gold, surrogate keys, SCD Type 2, grain, naming conventions, schema design

Use when: question involves table design, schema patterns, or data modelling

---

### Pipelines

Path: standards/pipelines.md

Keywords: ingestion, transformation, orchestration, ELT, data flow, reliability, observability, idempotency, schema drift, Lakehouse Engine, ACON, configuration-driven Spark, data loader, dq_specs, reconciliator, sensors, GAB, transformers, terminators, input_specs, output_specs, transform_specs

Use when: question involves pipeline orchestration, data movement, transformation patterns, or any ETL/ELT/Spark implementation task. The **Lakehouse Engine** section at the bottom of this file is the internal pipeline framework — check it before writing any pipeline code.

---

### SQL Style

Path: standards/sql_style.md

Keywords: SQL, formatting, linting, naming, readability, code review

Use when: question involves SQL formatting, naming conventions, or style consistency

---

### Testing

Path: standards/testing.md

Keywords: data quality, schema validation, pipeline tests, assertions, deployment gates, contract tests, post-market monitoring

Use when: question involves data testing strategies, quality checks, or test automation

---

### Delta Lake (Tables)

Path: standards/tables.md

Keywords: Delta Lake, ACID, time travel, schema enforcement, VACUUM, OPTIMIZE, liquid clustering, CDF, schema evolution

Use when: question involves Delta table configuration, performance, or storage features

---

### Data Contracts

Path: standards/data_contracts.md

Keywords: data contract, schema as API, producer/consumer, versioning, deprecation, DPA, Art. 28 processor

Use when: question involves cross-team data interfaces, schema-as-API, breaking-change protocol, or processor/sub-processor data agreements

---

### Access Control

Path: standards/access_control.md

Keywords: RBAC, least privilege, permissions, roles, service accounts, break-glass, deny by default

Use when: question involves data access permissions, role-based policies, or authorisation

---

### Audit

Path: standards/audit.md

Keywords: audit trail, lineage, tamper-evident, accountability, records of processing

Use when: question involves audit logging, compliance evidence, or access tracking

---

### Data Classification

Path: standards/classification.md

Keywords: sensitivity levels, public/internal/confidential/restricted, special category, encryption, DPIA trigger

Use when: question involves labelling data sensitivity or classification-driven policies

---

### PII Handling

Path: standards/pii_handling.md

Keywords: PII, personal data, pseudonymisation, anonymisation, masking, right to erasure, special category, GDPR

Use when: question involves personal data protection, privacy regulations, or data masking

---

### Retention

Path: standards/retention.md

Keywords: retention policies, storage limitation, lifecycle, deletion, archival, erasure SLA

Use when: question involves data retention periods, archival, or deletion requirements

---

### Cross-border Transfers

Path: standards/transfers.md

Keywords: Chapter V, region pinning, SCC, adequacy decision, transfer impact assessment, sub-processor, LLM API, embeddings

Use when: question involves cross-region data flows, choice of cloud region, sending personal data to external AI services, or any transfer outside the EU/EEA

---

### Incident Response

Path: standards/incident_response.md

Keywords: breach notification, 72-hour clock, serious incident, SEV-1, post-mortem, DPIA escalation

Use when: question involves a suspected breach, AI serious incident, data-quality incident with downstream impact, or response playbook

---

### Compute

Path: standards/compute.md

Keywords: clusters, jobs, sizing, cost optimisation, compute policies, region pinning, serverless

Use when: question involves cluster configuration, job sizing, or compute governance

---

### Unity Catalog (Metastore)

Path: standards/metastore.md

Keywords: Unity Catalog, three-level namespace, catalog, schema, lineage, discovery, column masks, row filters

Use when: question involves Unity Catalog setup, namespace structure, or centralised governance

---

### Consumption (Metrics, Dashboards, Reporting, Self-service)

Path: standards/consumption.md

Keywords: KPIs, semantic layer, dashboard design, scheduled reports, self-service BI, Genie, automated decisions, AI-generated content disclosure

Use when: question involves metric definitions, dashboard standards, scheduled reporting, or self-service analytics

---

### AI / ML

Path: standards/ai.md

Keywords: EU AI Act, risk classification, high-risk AI, model registry, model card, training data, MLflow, GPAI, transparency, human oversight

Use when: question involves AI/ML model development, deployment, compliance with AI regulations, or responsible AI practices

---

## Regulation map

Use this when a question references a specific regulation article and you need to find the file(s) that govern its engineering implementation.

### GDPR — General Data Protection Regulation (Regulation (EU) 2016/679)

| Article | Subject | Files |
| --- | --- | --- |
| Art. 4(1) | Definition of personal data | [pii_handling.md](pii_handling.md), [classification.md](classification.md) |
| Art. 4(5) + Recital 26 | Pseudonymisation vs anonymisation | [pii_handling.md](pii_handling.md), [testing.md](testing.md) |
| Art. 5(1)(a) | Lawfulness, fairness, transparency | [pii_handling.md](pii_handling.md), [data_contracts.md](data_contracts.md) |
| Art. 5(1)(b) | Purpose limitation | [pii_handling.md](pii_handling.md), [consumption.md](consumption.md), [data_contracts.md](data_contracts.md) |
| Art. 5(1)(c) | Data minimisation | [pii_handling.md](pii_handling.md), [classification.md](classification.md), [consumption.md](consumption.md), [testing.md](testing.md) |
| Art. 5(1)(d) | Accuracy | [tables.md](tables.md), [testing.md](testing.md), [consumption.md](consumption.md), [pipelines.md](pipelines.md) |
| Art. 5(1)(e) | Storage limitation | [retention.md](retention.md) |
| Art. 5(1)(f) | Integrity and confidentiality | [access_control.md](access_control.md), [audit.md](audit.md) |
| Art. 5(2) | Accountability | [audit.md](audit.md), [data_contracts.md](data_contracts.md), [pipelines.md](pipelines.md) |
| Art. 6 | Lawful basis | [pii_handling.md](pii_handling.md), [data_contracts.md](data_contracts.md) |
| Art. 9 | Special categories | [classification.md](classification.md), [pii_handling.md](pii_handling.md), [ai.md](ai.md) |
| Art. 10 | Criminal convictions data | [classification.md](classification.md) |
| Art. 12(3) | One-month timing for subject requests | [retention.md](retention.md), [pii_handling.md](pii_handling.md), [incident_response.md](incident_response.md) |
| Art. 13 / Art. 14 | Information to data subject (incl. transfers) | [transfers.md](transfers.md), [consumption.md](consumption.md) |
| Art. 17 | Right to erasure | [retention.md](retention.md), [pii_handling.md](pii_handling.md), [tables.md](tables.md), [data_contracts.md](data_contracts.md) |
| Art. 19 | Notification on rectification, erasure, restriction | [data_contracts.md](data_contracts.md), [pii_handling.md](pii_handling.md), [tables.md](tables.md) |
| Art. 22 | Automated individual decision-making | [ai.md](ai.md), [consumption.md](consumption.md) |
| Art. 25(1) | Data protection by design | [pii_handling.md](pii_handling.md), [pipelines.md](pipelines.md), [metastore.md](metastore.md) |
| Art. 25(2) | Data protection by default | [access_control.md](access_control.md), [pii_handling.md](pii_handling.md), [tables.md](tables.md), [retention.md](retention.md) |
| Art. 28 | Processor obligations / DPA | [data_contracts.md](data_contracts.md), [transfers.md](transfers.md) |
| Art. 30 | Records of processing activities | [audit.md](audit.md), [metastore.md](metastore.md), [pii_handling.md](pii_handling.md), [data_contracts.md](data_contracts.md), [retention.md](retention.md) |
| Art. 32(1)(a) | Pseudonymisation + encryption | [pii_handling.md](pii_handling.md), [compute.md](compute.md), [tables.md](tables.md) |
| Art. 32(1)(b) | Confidentiality, integrity, availability, resilience | [access_control.md](access_control.md), [pipelines.md](pipelines.md), [compute.md](compute.md) |
| Art. 32(1)(c) | Timely restoration | [pipelines.md](pipelines.md) |
| Art. 32(1)(d) | Regular testing of measures | [testing.md](testing.md), [audit.md](audit.md), [access_control.md](access_control.md) |
| Art. 33 | Breach notification to supervisory authority (72h) | [incident_response.md](incident_response.md), [audit.md](audit.md) |
| Art. 34 | Communication of breach to data subject | [incident_response.md](incident_response.md) |
| Art. 35 | Data Protection Impact Assessment | [ai.md](ai.md), [classification.md](classification.md), [incident_response.md](incident_response.md) |
| Art. 44–50 | Cross-border transfers (Chapter V) | [transfers.md](transfers.md) |

### EU AI Act — Regulation (EU) 2024/1689

| Article | Subject | Files |
| --- | --- | --- |
| Art. 2 | Scope (incl. extraterritorial) | [transfers.md](transfers.md), [ai.md](ai.md) |
| Art. 5 | Prohibited AI practices | [ai.md](ai.md) |
| Art. 6 + Annex III | High-risk AI classification | [ai.md](ai.md) |
| Art. 9 | Risk management system | [ai.md](ai.md), [testing.md](testing.md) |
| Art. 10 | Data and data governance | [ai.md](ai.md), [pipelines.md](pipelines.md), [metastore.md](metastore.md) |
| Art. 10(5) | Special category use for bias detection | [pii_handling.md](pii_handling.md), [classification.md](classification.md), [ai.md](ai.md) |
| Art. 11 + Annex IV | Technical documentation | [ai.md](ai.md) |
| Art. 12 | Automatic recording of events (logs) | [ai.md](ai.md), [audit.md](audit.md) |
| Art. 13 | Transparency to deployers | [ai.md](ai.md) |
| Art. 14 | Human oversight | [ai.md](ai.md), [access_control.md](access_control.md) |
| Art. 15 | Accuracy, robustness, cybersecurity | [ai.md](ai.md), [testing.md](testing.md) |
| Art. 17 | Quality Management System | [ai.md](ai.md) |
| Art. 18 | Documentation retention (10 years) | [retention.md](retention.md), [ai.md](ai.md) |
| Art. 19 | Logs retention (6 months floor) | [audit.md](audit.md), [retention.md](retention.md), [ai.md](ai.md) |
| Art. 26 | Deployer obligations | [ai.md](ai.md) |
| Art. 27 | Fundamental Rights Impact Assessment | [ai.md](ai.md) |
| Art. 50 | Transparency obligations to natural persons | [ai.md](ai.md), [consumption.md](consumption.md) |
| Art. 53 | GPAI provider obligations | [ai.md](ai.md) |
| Art. 55 | GPAI with systemic risk | [ai.md](ai.md) |
| Art. 72 | Post-market monitoring | [ai.md](ai.md), [testing.md](testing.md) |
| Art. 73 | Serious incident reporting | [incident_response.md](incident_response.md), [ai.md](ai.md) |

---

## Retrieval strategy

- Start with summaries (max 2-3 files).
- If the question cites a regulation article, hit the **Regulation map** first.
- Only read full content if summaries are insufficient or the user requested deep explanation.
- Only read raw sources if the user asked for evidence or exact wording.
