---
name: create-table
description: Creates a new table in the lakehouse. Use when the user asks to create, define, or add a table to the catalog.
argument-hint: "[catalog.schema.table]"
---

## Role

@themis://wiki/roles/data-engineer

## Instructions

Create a new table `$ARGUMENTS` in the lakehouse following internal standards.

Before writing any SQL, execute the answer_from_wiki tool to retrieve the relevant frameworks and standards related to the creation of tables in lakehouse.

## Example

```sql
CREATE TABLE IF NOT EXISTS catalog.schema.customers (
    customer_id BIGINT NOT NULL COMMENT 'Unique customer identifier',
    first_name STRING NOT NULL COMMENT 'Customer first name',
    last_name STRING NOT NULL COMMENT 'Customer last name',
    email STRING COMMENT 'Customer email address',
    created_at TIMESTAMP DEFAULT current_timestamp() COMMENT 'Record creation timestamp',
    updated_at TIMESTAMP COMMENT 'Record last update timestamp'
)
USING DELTA
PARTITIONED BY (created_at)
COMMENT 'Main customers table'
TBLPROPERTIES (
    'delta.autoOptimize.optimizeWrite' = 'true',
    'delta.autoOptimize.autoCompact' = 'true'
);
```
