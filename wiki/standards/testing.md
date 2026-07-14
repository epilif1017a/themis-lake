# Testing

## Summary

Data testing ensures pipeline correctness, data quality, and schema stability across all lakehouse layers. Tests run automatically and block deployment when they fail. Under GDPR Art. 32(1)(d), testing is also the regulator-facing evidence that your technical measures actually work; under EU AI Act Art. 17 it is part of the quality management system for high-risk AI.

> [!IMPORTANT]
> **GDPR Art. 32(1)(d) + Art. 5(2) (Accountability):** Regular testing, assessing, and evaluating of technical measures is an explicit security obligation, not best practice. DQ tests, contract tests, and integration tests in CI — with retained results — are the operational evidence the controller relies on to *demonstrate* compliance. If a test run produces no artefact (no log, no DQ result row, no CI record), it didn't happen for audit purposes.

## Principles

- **Test at every layer**. Each medallion layer has validation appropriate to its purpose — schema and lineage in bronze, conformance and DQ in silver, contract and metric stability in gold.
- **Shift left**. Compile-time and schema checks beat runtime DQ checks. Catching a NOT NULL violation in a contract test on PR is cheaper than quarantining a Delta batch at 03:00.
- **Automate everything**. No manual QA steps in the pipeline. Tests run in CI and as pipeline gates.
- **Fast feedback**. Unit tests in seconds, integration tests in minutes. Slow tests get sandboxed off the critical path, not skipped.
- **Tests are evidence**. Test runs are persisted with timestamp, owner, and result — accessible to audit, not garbage-collected on Jenkins rotation.

> [!IMPORTANT]
> **GDPR Art. 25 (Data protection by design and by default):** Testing belongs in the design lifecycle of every pipeline that touches personal data. A pipeline that ships without tests for the DPIA-identified risks (e.g., over-collection, retention drift, broken erasure cascade) fails Art. 25 — not because the bug exists, but because the protection wasn't designed in.

## Testing Pyramid

```
        /  Contract Tests  \        ← Fewest, most expensive
       /  Integration Tests  \
      /     Data Quality      \
     /      Unit Tests         \    ← Most, cheapest
    /___________________________\
```

## Test Types

### Unit Tests

- Test transformation logic in isolation (SQL functions, Python transforms).
- Use small, hardcoded input DataFrames; assert expected output.
- Run locally and in CI on every commit.
- Target: 100% coverage of business logic functions, including known-incident regressions.

### Data Quality Tests

- Run after each pipeline execution against output tables.
- Assert row counts, null rates, uniqueness, referential integrity, value ranges.
- Use frameworks: dbt tests, Great Expectations, or Databricks DLT expectations.
- Failing tests quarantine bad data and page the owner per [incident_response.md](incident_response.md).

| Check Type | Example |
|-----------|---------|
| Not null | `customer_id IS NOT NULL` |
| Unique | `order_id` is unique per table |
| Referential integrity | All `customer_id` in facts exist in dimensions |
| Accepted values | `status IN ('active', 'inactive', 'churned')` |
| Recency | `MAX(updated_at) > NOW() - INTERVAL 2 HOURS` |
| Volume | Row count within 20% of previous run |
| Distribution | No single value exceeds 80% of column |
| Accuracy probe | Sampled comparison against authoritative source where one exists |

> [!IMPORTANT]
> **GDPR Art. 5(1)(d) (Accuracy):** Personal data must be accurate and, where necessary, kept up to date. Accuracy is a testable property — referential integrity, freshness, value-range and accuracy-probe checks on personal-data columns are the operational realisation of this principle. A silver/gold contract carrying personal data without accuracy DQ is non-compliant by omission.

### Integration Tests

- Test end-to-end pipeline behavior with realistic (but synthetic) data.
- Verify that bronze-to-silver-to-gold flow produces expected output.
- Run on merge to main and pre-deployment.
- Use isolated test schemas/catalogs — never test against production data.
- Exercise erasure and rectification paths end-to-end (see [data_contracts.md](data_contracts.md)) — a broken Art. 17 cascade only shows up when you actually run a deletion through staging.

### Contract Tests

- Validate that output schemas match documented contracts (column names, types, nullability) per [data_contracts.md](data_contracts.md).
- Block pipeline deployment if schema changes would break downstream consumers or violate the declared `purpose` / `pii_columns` / `retention`.
- Maintain schema contracts as version-controlled YAML or JSON.

## Test Environments

| Environment | Purpose | Data |
|-------------|---------|------|
| Local | Unit tests, fast iteration | Mocked/synthetic |
| CI | All tests on PR | Synthetic fixtures |
| Staging | Integration tests pre-deploy | Synthetic, or irreversibly anonymised production sample |
| Production | Data quality monitoring | Real data (read-only tests) |

> [!CAUTION]
> **GDPR Art. 4(5) + Recital 26 (Anonymisation vs pseudonymisation):** "Anonymised production sample" is a hidden hazard. Recital 26 only treats data as outside GDPR when re-identification is **irreversible** — including by combination with other available datasets. Masking emails, hashing IDs, or removing names produces *pseudonymous* data, which remains personal data and stays in scope for the full Regulation. A staging environment populated with pseudonymised production data is a production environment for GDPR purposes — same access controls, same retention, same transfer rules ([transfers.md](transfers.md)). Default to synthetic data; permit production-derived samples only after a documented re-identification risk assessment.

---

> [!IMPORTANT]
> **GDPR Art. 5(1)(c) (Data minimisation):** Non-production environments must not pull raw production PII "to make the tests realistic". Synthetic generation, differential-privacy sampling, or row-and-column-level minimisation are the lawful options. "Dev needs real data to debug" is not a lawful basis under Art. 6.

## Implementation Patterns

### dbt Tests Example

```yaml
models:
  - name: fct_orders
    columns:
      - name: order_id
        tests:
          - not_null
          - unique
      - name: customer_id
        tests:
          - not_null
          - relationships:
              to: ref('dim_customers')
              field: customer_id
      - name: order_total
        tests:
          - not_null
          - dbt_utils.accepted_range:
              min_value: 0
```

### DLT Expectations Example

```python
@dlt.expect_or_quarantine("valid_email", "email RLIKE '^[^@]+@[^@]+$'")
@dlt.expect_or_fail("not_null_id", "id IS NOT NULL")
```

## Production DQ as post-market monitoring

Production DQ is not just operational hygiene — for high-risk AI systems it is the realisation of a regulatory duty.

> [!IMPORTANT]
> **EU AI Act Art. 72 (Post-market monitoring):** Providers of high-risk AI systems must establish a post-market monitoring system proportionate to the risks, collecting and analysing performance data throughout the system's lifetime. Production DQ on input features, output distributions, fairness slices, and drift indicators is the engineering implementation. Findings feed back into [incident_response.md](incident_response.md) and trigger Art. 73 serious-incident assessment when thresholds are crossed.

## Testing high-risk AI systems

For AI systems classified high-risk under the AI Act, testing extends beyond data correctness to model behaviour under stress and across protected subpopulations.

> [!IMPORTANT]
> **EU AI Act Art. 9 (Risk management) + Art. 15 (Accuracy, robustness, cybersecurity):** Risk management is an iterative process across the full lifecycle — testing strategies must evolve with each model version, not be set once at launch. Art. 15 requires demonstrated accuracy, robustness (including against adversarial inputs and feedback loops), and cybersecurity, declared in the technical documentation. Slice-wise accuracy, robustness tests against perturbed inputs, and red-team probes belong in the same CI gate as DQ.

---

> [!TIP]
> Wire AI-specific tests into the same harness as DQ: fairness-slice accuracy, calibration, drift against a reference distribution, and refusal-rate stability for generative systems. Retain the run artefacts — they are the Art. 17 quality-management-system evidence the notified body will ask for.

## Best Practices

- Run data quality tests as pipeline steps, not separate jobs — ensures atomicity and a single quarantine path.
- Alert on test failures immediately via the [incident_response.md](incident_response.md) on-call flow; don't wait for downstream breakage.
- Track test coverage: tables and contracts without tests are tracked as risk debt with a named owner.
- Version test thresholds in code. Volume bounds and freshness SLAs belong in the contract YAML, not the BI tool UI (see [consumption.md](consumption.md)).
- Test schema evolution: verify that pipeline handles new columns gracefully and that contract bumps are honoured.
- Persist test results: timestamp, version, owner, outcome. This is the Art. 32(1)(d) and Art. 17 AI-Act QMS evidence.

## Anti-patterns

- Testing only in production — users find your bugs before your alerts do.
- Tests that pass on empty tables — zero rows satisfies most constraints. Add a non-zero-row precondition.
- Happy-path-only suites — every past SEV-1 should leave a regression test behind.
- Manual data validation before every release.
- Tests tightly coupled to specific data values — break on normal data changes.
- Loading pseudonymised production into staging and calling it "anonymised" — see Art. 4(5) callout above.
- Treating AI model tests as a separate workflow from data tests — same CI gate, same artefacts, same audit trail.
