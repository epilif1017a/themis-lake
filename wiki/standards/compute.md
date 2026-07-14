# Compute

## Summary

Compute configuration defines how clusters and jobs are sized, governed, and optimized for cost and performance across interactive, pipeline, and serving workloads.

## Compute Types

| Type | Use Case | Lifecycle | Cost Profile |
|------|----------|-----------|--------------|
| All-Purpose (Interactive) | Development, exploration, ad-hoc queries | Long-running, auto-terminates | Higher (always on) |
| Job Compute | Scheduled pipelines, production workloads | Ephemeral, created per run | Lower (right-sized) |
| SQL Warehouse | BI queries, dashboards, SQL analytics | Serverless or provisioned | Per-query |
| Serverless | Event-driven, variable workload | Fully managed | Pay-per-use |

## Cluster Configuration Standards

### Interactive Clusters

- Auto-terminate after 30 minutes of inactivity.
- Single-user access mode for development (Unity Catalog compatible).
- Max 4 workers for exploration; request larger via approval.
- Pin DBR version to latest LTS (e.g., `15.4 LTS`).

### Job Clusters

- Use smallest viable instance type — right-size based on metrics.
- Enable autoscaling: min 1, max based on workload profiling.
- Spot instances for fault-tolerant workloads (max 3 retries on spot eviction).
- Terminate immediately on completion (no idle time).

### SQL Warehouses

- Use serverless SQL warehouses where available (faster startup, auto-scaled).
- Set auto-stop to 10 minutes for cost control.
- Size by measured concurrency: start at 2X-Small for ≤10 concurrent queries, step up one t-shirt size per ~10 additional concurrent queries, and add clusters (not size) once p95 queue time exceeds 5s. Re-baseline monthly from `system.compute.warehouse_events`.
- Use warehouse for all BI tool connections (never connect BI to interactive clusters).

## Compute Policies

Policies enforce guardrails on cluster creation:

```json
{
  "spark_version": { "type": "regex", "pattern": "^(15\\.4|16\\.4)\\.x-scala2\\.1[23]$" },
  "autotermination_minutes": { "type": "range", "maxValue": 60 },
  "num_workers": { "type": "range", "maxValue": 10 },
  "node_type_id": { "type": "allowlist", "values": ["m5.xlarge", "m5.2xlarge"] },
  "custom_tags.team": { "type": "fixed", "value": "${user.team}" },
  "aws_attributes.zone_id": { "type": "allowlist", "values": ["eu-west-1a", "eu-west-1b", "eu-west-1c"] }
}
```

> [!NOTE]
> The `spark_version` allowlist pins the **region's two current LTS DBR lines** (Scala 2.12 is being phased out on DBR ≥17; refresh this regex within 30 days of each new LTS GA — see the platform team's runtime tracker). The `zone_id` allowlist enumerates **AZs within the GDPR-permitted region** — pinning a single AZ would block multi-AZ resilience without adding any transfer-law protection (zones in the same region are equivalent for Chapter V). Region containment is enforced by the AZ allowlist + matching `instance_pool_id` policy, not by hardcoding one AZ.

> [!CAUTION]
> **GDPR Chapter V (Arts. 44–46) — Region pinning is the technical control for transfer law:** Spinning a Spark cluster outside the data's jurisdictional region constitutes processing in a third country, regardless of where the storage lives. Pin the **region** (via `zone_id` allowlist across that region's AZs, plus region-scoped instance pools) in the cluster policy so cross-region compute is rejected at submit time, not caught in a quarterly audit. Do **not** pin to a single AZ — that breaks resilience without strengthening the Chapter V control. See [transfers.md](transfers.md) for the mechanism (adequacy / SCCs / TIA) that must back any exception.

> [!IMPORTANT]
> **GDPR Art. 32(1)(a) — Encryption "as appropriate to the risk":** Art. 32 names encryption as an example of an appropriate measure rather than mandating it absolutely, but for the personal-data workloads in scope here (Art. 9 special categories, financial records, large-volume identifiers) the risk assessment lands on "required." Enable customer-managed keys for the workspace storage, enforce TLS for all cluster-to-storage and cluster-to-metastore traffic, and turn on worker-to-worker shuffle encryption (`spark.network.crypto.enabled=true`, `spark.io.encryption.enabled=true`). Document the risk-based justification in the workspace's Art. 32 record so the control is defensible, not folkloric. "Encrypted by default in the cloud provider" is the floor — verify it in the policy, don't assume it.

## Cost Optimization

- **Right-sizing**: Review cluster utilization monthly. Downsize underutilized clusters.
- **Spot instances**: Use for fault-tolerant, restartable workloads. Headline discounts (commonly cited 60–90% vs. on-demand, per AWS spot pricing pages) vary materially by region, instance family, and time-of-day; eviction rates above ~10% can erase the saving once you account for retry compute. Measure effective savings per workload monthly before committing to spot at scale.
- **Auto-termination**: Enforce via policies — no perpetually running clusters.
- **Photon**: Enable for SQL and DataFrame workloads dominated by Photon-eligible operators (scans, joins, aggregations on Delta). Benchmark per pipeline — gains are workload-dependent and Photon adds DBU cost, so verify net cost-per-query is lower before rolling out broadly; UDF-heavy or streaming workloads often see little or no benefit.
- **Instance pools**: Pre-warm instances for frequently launched job clusters.
- **Serverless**: Prefer for variable workloads — eliminates idle cost.

## Tagging and Chargeback

- Tag all clusters with: `team`, `project`, `environment`, `cost_center`.
- Use cluster policies to enforce required tags.
- Generate monthly cost reports via [consumption.md](consumption.md) grouped by tags.
- Alert teams when spend exceeds budget threshold (80%, 100%).

## Best Practices

- Route production workloads to job compute under a restrictive policy (no interactive ACLs, no user-attached libraries, mandatory tags); keep interactive clusters off the production catalog's write grants so a notebook can't be repurposed as a pipeline.
- Version-pin Databricks Runtime for production jobs (avoid surprise behavior changes).
- Use init scripts sparingly — prefer workspace libraries or cluster libraries.
- Monitor cluster events for: frequent autoscale thrashing, OOM errors, spot evictions — feed signals into the on-call queue per [incident_response.md](incident_response.md).
- Prefer single-node clusters for lightweight tasks (orchestration, small file processing).

## Anti-patterns

- Using interactive clusters for production pipelines (expensive, unreliable).
- Over-provisioning "just in case" without utilization data.
- No compute policies — any user can spin up expensive clusters in any region.
- Connecting BI tools directly to interactive clusters (contention, cost, security).
- Running multiple jobs on the same long-running cluster (noisy neighbor, failure blast radius).
- Region pinning enforced by convention rather than policy — one misconfigured cluster is a Chapter V transfer.
