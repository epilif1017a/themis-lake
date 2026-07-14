# Tables

## Summary

Delta Lake is the storage layer for the lakehouse, providing ACID transactions, time travel, schema enforcement, and performance optimizations on top of cloud object storage. The same features that make Delta operationally robust — time travel, deleted-file retention, transaction log history — also determine whether a `DELETE` is a logical mark or a physical erasure. Treat retention knobs as compliance configuration, not just performance tuning.

> [!IMPORTANT]
> **Precedence over `databricks-core`.** For table naming, DDL shape, and Delta properties, this file plus [sql_style.md](sql_style.md) is the source of truth — use the [`create-table`](../../skills/create-table/) skill to scaffold new tables. The `databricks-core` ai-dev-kit skill is fine for **CLI execution** (creating/altering the table on a cluster) but not for choosing names, columns, or properties.

## Core Features

| Feature | Description | Use Case |
|---------|-------------|----------|
| ACID Transactions | Serializable isolation for reads/writes | Concurrent pipelines, MERGE operations |
| Time Travel | Query previous versions of a table | Debugging, audit, rollback |
| Schema Enforcement | Reject writes that don't match schema | Prevent data corruption |
| Schema Evolution | Allow additive schema changes | New columns from upstream |
| Change Data Feed (CDF) | Track row-level changes between versions | Incremental downstream processing |
| Liquid Clustering | Automatic data layout optimization | Replace ZORDER for new tables |

## Table Optimization

### OPTIMIZE

Compacts small files into larger ones for better read performance.

```sql
OPTIMIZE gold.sales.fct_orders;
```

- Run after batch writes that create many small files.
- Schedule daily for high-write tables.
- Target file size: 1 GB (default, tunable).

### ZORDER (Legacy)

Co-locates related data for faster query filtering.

```sql
OPTIMIZE gold.sales.fct_orders ZORDER BY (order_date, customer_id);
```

- Choose ZORDER columns based on common filter predicates.
- Max 4 columns (diminishing returns beyond that).
- Being replaced by liquid clustering for new tables.

### Liquid Clustering (Recommended)

```sql
CREATE TABLE gold.sales.fct_orders
CLUSTER BY (order_date, customer_id);

-- Or alter existing:
ALTER TABLE gold.sales.fct_orders CLUSTER BY (order_date, region);
```

- Incrementally optimizes on each write — no separate OPTIMIZE needed.
- Adapts to changing query patterns (can change clustering columns).
- Preferred over ZORDER for all new tables.

### VACUUM

Removes old files no longer referenced by the transaction log. Until VACUUM runs, a `DELETE` only removes the row from the current snapshot — the underlying Parquet files remain readable via time travel.

```sql
VACUUM gold.sales.fct_orders RETAIN 168 HOURS;
```

- Default retention: 7 days (168 hours). Align with time travel needs.
- Never set below 7 days in production (breaks concurrent readers).
- Schedule weekly after OPTIMIZE.

> [!CAUTION]
> **GDPR Art. 17 (Right to erasure) + Art. 12(3) (One-month response):** A Delta `DELETE` is not erasure until VACUUM physically removes the tombstoned files. With `delta.deletedFileRetentionDuration` at the default 7 days, an erasure request received on day 1 cannot complete until VACUUM runs *after* day 7 — and Art. 12(3) gives you one month total from receipt to provide information about action taken. For tables containing personal data, cap `deletedFileRetentionDuration` and the time-travel window so VACUUM cadence reliably fits inside the one-month SLA. The 7-day floor is correct for safety; the ceiling is the erasure SLA, not "however long is convenient". See [retention.md](retention.md) for the cross-table policy and [incident_response.md](incident_response.md) for the breach-clock interaction.

Storage-layer encryption is the other half of this control. Under **GDPR Art. 32(1)(a)**, encryption-at-rest with managed keys must apply not only to the live table but to backups and vendor snapshots — a "deleted" file recoverable from an unencrypted snapshot is not erased. Confirm backup retention aligns with the table-level retention contract.

## Schema Evolution

| Change Type | Handling | Risk |
|-------------|----------|------|
| New column (nullable) | Auto-merge with `mergeSchema` option | Low |
| New column (non-null) | Requires default value | Medium |
| Type widening (int → long) | Allowed with `typeWidening` | Low |
| Type narrowing (long → int) | Blocked — requires rewrite | High |
| Column rename | Supported via column mapping | Medium |
| Column drop | Supported via column mapping | High (verify no consumers) |

```sql
-- Enable schema evolution on write
SET spark.databricks.delta.schema.autoMerge.enabled = true;

-- Enable column mapping for renames/drops
ALTER TABLE my_table SET TBLPROPERTIES ('delta.columnMapping.mode' = 'name');
```

> [!IMPORTANT]
> **GDPR Art. 5(1)(d) (Accuracy):** Schema enforcement is the technical control behind the accuracy principle. A pipeline that silently truncates, coerces, or drops columns on write produces inaccurate personal data. Reject non-conforming writes at the table boundary — never use `overwriteSchema` as a routine option on tables holding personal data. Type narrowing and column drops are breaking changes against the [data_contracts.md](data_contracts.md) contract and require the deprecation flow, not an `ALTER TABLE`.

## Change Data Feed (CDF)

Enable to track inserts, updates, and deletes:

```sql
ALTER TABLE silver.marketing.contacts SET TBLPROPERTIES ('delta.enableChangeDataFeed' = 'true');

-- Read changes since version
SELECT * FROM table_changes('silver.marketing.contacts', 5);

-- Read changes by timestamp
SELECT * FROM table_changes('silver.marketing.contacts', '2024-01-01');
```

Use for:
- Incremental silver-to-gold processing.
- Event-driven downstream pipelines.
- Audit trails of data changes.

> [!IMPORTANT]
> **GDPR Art. 17(1) (Completeness of erasure) + Art. 5(1)(d) (Accuracy):** Erasure must be effective across every copy and derivative of the data, and rectifications must propagate so downstream tables stay accurate. CDF is the mechanism that makes both operable at scale: when an erasure or rectification is applied to a producer table, the change feed propagates the deletion/correction to every registered consumer in [data_contracts.md](data_contracts.md). Without CDF, downstream gold tables need full re-derivation to honour an erasure — slow, error-prone, and easy to miss. Enable CDF on every silver table that feeds personal-data gold pipelines, and treat consumer registration as the impact map for erasure and rectification cascades. **Art. 19 (Notification obligation)** is a separate concern that engages only where personal data has been disclosed to external recipients (e.g., reverse-ETL to a CRM, data shares to another organisation); track those disclosures explicitly so Art. 19 communications can be issued alongside internal CDF cascades.

## Table Properties Reference

```sql
ALTER TABLE my_table SET TBLPROPERTIES (
  'delta.enableChangeDataFeed' = 'true',
  'delta.logRetentionDuration' = 'interval 30 days',
  'delta.deletedFileRetentionDuration' = 'interval 7 days',
  'delta.columnMapping.mode' = 'name',
  'delta.enableTypeWidening' = 'true'
);
```

## Partitioning and Clustering

> [!WARNING]
> **GDPR Art. 25(2) (Data protection by default) + Art. 5(1)(c) (Data minimisation):** Partitioning or clustering by direct identifiers (`user_id`, `email`, `customer_id`) is a privacy anti-pattern as well as a performance anti-pattern. The physical layout becomes the access pattern: a layout keyed on the subject means routine queries pull subject-scoped data by default, even when only aggregate or predicate-scoped data is needed for the purpose. That violates minimisation-by-default — only personal data necessary for each specific processing purpose should be processed by default. Cluster on the query predicate (`order_date`, `region`), not on the subject. If subject-level lookup is required, build a secondary index in a separate, access-controlled table (an access-control and threat-model concern, governed separately) — see [pii_handling.md](pii_handling.md).

## Best Practices

- Use Delta format by default.
- Add descriptive `COMMENT` on both table and columns — the column comment is the operational home for PII classification tags consumed by [data_contracts.md](data_contracts.md).
- Include `created_at` and `updated_at` audit timestamp columns.
- Apply `NOT NULL` constraints where data integrity is required.
- Use `IF NOT EXISTS` to prevent errors on re-runs.
- Choose partition columns wisely (prefer date/time columns used in filters, avoid over-partitioning).
- Enable auto-optimize table properties.
- Use liquid clustering for all new tables; migrate ZORDER tables when rewriting.
- Enable CDF on silver tables that feed incremental gold pipelines or hold personal data.
- Set log retention based on time travel needs *and* erasure SLA — for PII tables, cap the time-travel window so it does not exceed your Art. 17 response budget.
- Partition only for very large tables (>1 TB) with clear partition pruning benefits (e.g., date).
- Avoid over-partitioning (no partitions smaller than 1 GB).
- Use `DESCRIBE HISTORY` to monitor write patterns and identify optimization opportunities.
- Gold tables that surface to BI must align with the freshness and ownership rules in [consumption.md](consumption.md).

## Anti-patterns

- Never running OPTIMIZE — leads to small file problem and degraded read performance.
- VACUUM with retention < 7 days — breaks concurrent readers and time travel.
- VACUUM cadence longer than the Art. 12(3) one-month erasure SLA on tables holding personal data.
- Partitioning or clustering by `user_id` or other direct identifiers — Art. 25(2) anti-pattern, see above.
- Ignoring schema enforcement (`overwriteSchema` on every write) — silently drops columns and breaks Art. 5(1)(d) accuracy.
- Not enabling CDF on personal-data silver tables — forces full-table scans for incremental processing and breaks the Art. 17(1) erasure / Art. 5(1)(d) rectification cascade to downstream gold tables.
- Treating time travel as unlimited audit history on PII tables — every retained version is still personal data subject to the same retention rules.
