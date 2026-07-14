# SQL Style Guide

## Summary

Consistent SQL style improves readability, reduces review friction, and makes automated linting possible across the data team. The conventions here also feed tooling — column-name prefixes are how PII scanners, lineage extractors, and contract validators find what they need without reading every query.

## Principles

- **Readability over brevity**. Optimize for the reader, not the writer.
- **Consistency over preference**. Follow the guide even if you prefer a different style — linter wins arguments.
- **One statement, one purpose**. Each CTE or subquery does one logical thing; if you can't name it in a noun phrase, split it.

## Formatting Rules

### Keywords and Casing

- SQL keywords: `UPPERCASE` (SELECT, FROM, WHERE, JOIN, etc.)
- Table/column names: `snake_case`, lowercase.
- Aliases: short but meaningful, lowercase.

### Indentation and Layout

- 2 spaces for indentation (no tabs).
- Leading commas in SELECT lists (makes diffs cleaner).
- Each column on its own line in SELECT.
- JOIN, WHERE, GROUP BY, ORDER BY on new lines at the same indent as SELECT/FROM.

### Example

```sql
WITH daily_orders AS (
  SELECT
    order_date
    , customer_id
    , COUNT(*) AS order_count
    , SUM(order_total) AS revenue
  FROM gold.sales.fct_orders
  WHERE order_date >= '2024-01-01'
    AND status != 'cancelled'
  GROUP BY
    order_date
    , customer_id
)

SELECT
  do.order_date
  , do.customer_id
  , c.customer_name
  , do.order_count
  , do.revenue
FROM daily_orders AS do
INNER JOIN gold.sales.dim_customers AS c
  ON do.customer_id = c.customer_id
WHERE do.order_count > 1
ORDER BY do.revenue DESC
```

## CTEs

- Prefer CTEs over subqueries for readability.
- Name CTEs descriptively: what the data represents, not what the query does.
- One CTE per logical step (filter, transform, join, aggregate).
- Final CTE or SELECT should be simple — complex logic belongs in preceding CTEs.

## Joins

- Always use explicit JOIN syntax (never comma joins).
- Specify join type explicitly: `INNER JOIN`, `LEFT JOIN` (not just `JOIN`).
- Put join condition on a new indented line with `ON`.
- Order: start from the primary/fact table, join dimensions.

## Naming Conventions

| Element | Convention | Example |
|---------|-----------|---------|
| CTEs | Descriptive noun phrase | `active_subscriptions` |
| Aliases | 2-3 letter abbreviation | `fct_orders AS fo` |
| Boolean columns | `is_` or `has_` prefix | `is_active`, `has_subscription` |
| Date columns | `_date` or `_at` suffix | `created_at`, `order_date` |
| Count columns | `_count` suffix | `order_count` |
| Amount columns | `_amount` or unit suffix | `revenue_usd` |
| PII columns | `pii_` prefix or `_email`/`_phone`/`_ssn` suffix | `pii_full_name`, `customer_email` |

> [!NOTE]
> **GDPR Art. 30 (Records of processing):** The PII naming convention is not cosmetic — it is the regex the catalog scanner matches to auto-tag columns and populate the Art. 30 register and the [data_contracts.md](data_contracts.md) `pii_columns` field. Columns holding personal data that don't match the convention are invisible to that scanner. See [pii_handling.md](pii_handling.md) for the classification taxonomy.

## Best Practices

- Qualify all column references with table alias in multi-table queries.
- Use `!=` over `<>` for consistency.
- Use `COALESCE` over `IFNULL`/`NVL` for portability.
- Avoid `SELECT *` in production code — enumerate columns explicitly. `SELECT *` also silently widens PII exposure when an upstream table adds a sensitive column.
- Use `IS NOT DISTINCT FROM` for null-safe comparisons where needed.
- Comment only non-obvious business logic (why, not what).

## Anti-patterns

- Implicit joins (comma-separated FROM with WHERE conditions).
- Deeply nested subqueries (more than 2 levels).
- `SELECT *` in production pipelines.
- Mixing aggregation levels in a single query without clear documentation.
- Undocumented magic numbers in WHERE clauses.
- PII columns named generically (`field1`, `data`, `value`) — defeats automated classification and Art. 30 record-keeping.
