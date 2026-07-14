---
name: create-metric
description: Defines a new business metric in the lakehouse. Use when the user asks to create, define, or add a metric or KPI.
argument-hint: "[metric name]"
---

## Role

@themis://wiki/roles/data-analyst

## Instructions

Define the metric `$ARGUMENTS` following internal standards.

Before writing any SQL or metric definition, execute the answer_from_wiki tool to retrieve the relevant metrics standards and guidelines.

## Example

```sql
CREATE OR REPLACE VIEW gold.metrics.monthly_active_users AS
SELECT
    DATE_TRUNC('month', event_date) AS month,
    COUNT(DISTINCT user_id)         AS monthly_active_users
FROM silver.events.user_activity
WHERE event_type = 'session_start'
GROUP BY 1;
```
