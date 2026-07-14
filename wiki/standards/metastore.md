# Unity Catalog

## Summary

Unity Catalog provides a unified governance layer for all data and AI assets in Databricks, implementing a three-level namespace (catalog.schema.object) with centralised access control, lineage, and discovery. It is also the operational backbone for evidencing GDPR Art. 30 records of processing and EU AI Act Art. 10–12 data-governance and technical-documentation duties — tags, lineage, masks, and row filters are the artefacts auditors actually inspect.

## Namespace Hierarchy

```
Metastore
└── Catalog (environment or domain boundary)
    └── Schema (logical grouping)
        └── Objects (tables, views, volumes, functions, models)
```

## Catalog Strategy

| Catalog | Purpose | Example |
|---------|---------|---------|
| `raw` | Bronze layer ingestion | `raw.salesforce.accounts` |
| `curated` | Silver layer (cleansed, conformed) | `curated.marketing.dim_campaigns` |
| `analytics` | Gold layer (business-ready) | `analytics.finance.fct_revenue` |
| `sandbox` | Development/exploration | `sandbox.<user>.experiments` |

## Key Features

### Access Control

- Grant permissions at catalog, schema, or object level.
- Supports `SELECT`, `MODIFY`, `CREATE`, `USAGE`, and `ALL PRIVILEGES`.
- Permissions are inherited: granting `USAGE` on a catalog grants navigation to schemas within it.
- Use `DENY` sparingly — prefer not granting rather than explicit deny.

### Data Lineage

- Automatically captured for all Unity Catalog objects.
- Column-level lineage available for Spark SQL and DataFrame operations.
- Visible in Catalog Explorer UI and queryable via APIs.
- Retained for 1 year by default — extend via system tables export if your breach-scoping or AI Act audit window exceeds it.

> [!IMPORTANT]
> **GDPR Art. 33 (Breach scoping) + EU AI Act Art. 10(2)–(3) (Data governance) and Art. 12 (Record-keeping):** Column-level lineage is how you answer "which downstream tables, dashboards, and models received the breached column" within the 72-hour clock. For high-risk AI systems, the same lineage graph evidences the training, validation, and testing datasets' provenance under Art. 10 and feeds the automatically generated logs required under Art. 12. If lineage gaps exist (Python UDFs, non-SQL paths, external writers), close them before they become the line in a breach notification that you can't fill in. See [incident_response.md](incident_response.md).

### Tags and Classification

- Apply key-value tags to catalogs, schemas, tables, and columns.
- Use for data classification: `sensitivity_level`, `contains_pii`, `domain`, `lawful_basis`, `retention_policy`.
- Tags drive policy automation (masking, access, retention) and are queryable via `system.information_schema`.
- Searchable via Catalog Explorer and REST API.

> [!IMPORTANT]
> **GDPR Art. 30 (Records of processing activities):** Unity Catalog tags + lineage + the consumer registry from [data_contracts.md](data_contracts.md) constitute the operational Art. 30 register — categories of data, categories of subjects, recipients, retention, and (via [transfers.md](transfers.md) tags) third-country transfers. Treat the tag schema as a compliance artefact: required tags (`contains_pii`, `lawful_basis`, `retention_policy`, `jurisdiction`) are enforced at table creation, not aspirational. A column tagged `contains_pii=true` with no `lawful_basis` should fail CI.

### Column Masking and Row Filters

- Apply masking functions to columns (e.g., hash email for non-privileged users).
- Row-level filters restrict which rows a user/group can see.
- Applied declaratively in the catalog — transparent to BI tools and queries, including [consumption.md](consumption.md) self-service paths.

> [!IMPORTANT]
> **GDPR Art. 25 (Data protection by design and by default):** Catalog-declared column masks and row filters are the textbook by-default pattern — the restrictive view is what the user gets unless they hold an explicit privilege, not the other way round. Anchor masking and RLS in Unity Catalog rather than in BI-tool permissions: a misconfigured Power BI dataset or Tableau extract cannot leak what the catalog never returns. Pair with purpose tags so [consumption.md](consumption.md) self-service queries inherit Art. 5(1)(b) purpose limitation automatically.

## Best Practices

- One metastore per cloud region — never span regions.
- Use catalogs as environment boundaries (dev, staging, prod) or domain boundaries — not both.
- Grant `USAGE` at catalog level, `SELECT` at schema level — avoid per-table grants.
- Enable Change Data Feed on silver/gold tables for downstream CDC and erasure propagation.
- Tag all tables at creation time — enforce via pipeline templates and CI, not goodwill.
- Use external locations for data storage to separate compute from storage lifecycle.

> [!CAUTION]
> **GDPR Chapter V + Art. 44 (Region pinning):** "One metastore per region" is not just an operational preference — a metastore that spans regions creates implicit cross-border transfers every time a query plans across catalogs. Region-pin the metastore, encode region in catalog naming (`eu_prod_*`, `us_prod_*`), and enforce compute-region binding via cluster policy. See [transfers.md](transfers.md) for the Chapter V mechanism that must back any deliberate cross-region read.

## Anti-patterns

- Single catalog for all environments (makes permission isolation impossible).
- Object-level grants for every table (unmanageable at scale).
- Skipping schema design — dumping all tables into `default` schema.
- Not setting up external locations (limits data portability and disaster recovery).
- Lineage gaps from non-SQL operations (Python UDFs without proper registration) — these become unfillable cells in a 72-hour breach notification.
- Masking enforced in the BI tool instead of the catalog — one misconfigured share exposes everything underneath.
- Untagged tables in production — Art. 30 evidence by tribal knowledge is no evidence.
