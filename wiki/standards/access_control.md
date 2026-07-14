# Access Control

## Summary

Access control enforces least-privilege data access through role-based policies, ensuring users and services can only reach the data they need for their function. Every grant, revoke, and access event is logged — the audit trail is the legal evidence behind GDPR Art. 5(2) accountability and the operational signal for [incident_response.md](incident_response.md).

## Principles

- **Least privilege**: start with nothing, add intentionally. No table, schema, or catalog grants read by virtue of existing.
- **Role-based (RBAC)**: access attaches to roles, not individuals. Individuals are assigned to roles via the identity provider, not by SQL run from a notebook.
- **Inherited from catalog**: permissions are defined once in Unity Catalog and inherited by every downstream tool. BI-tool ACLs sit on top, not instead.
- **Temporary by default**: elevated access is time-bounded and auto-revokes. No standing admin.
- **Auditable**: every grant, revoke, and access event lands in the audit log per [audit.md](audit.md) — same retention as the data it gates.

> [!IMPORTANT]
> **GDPR Art. 25(2) (Data protection by default):** Only personal data necessary for each specific purpose may be processed by default. Least privilege and deny-by-default are the *technical realisation* of Art. 25(2) — not aspirational principles. A catalog where new tables are world-readable until someone notices fails this article on the day the table is created, not on the day someone reads from it.

> [!IMPORTANT]
> **GDPR Art. 32(1)(b) + Art. 32(4):** Art. 32(1)(b) requires ongoing confidentiality, integrity, availability, and resilience of processing systems. Art. 32(4) requires that any natural person acting under the controller's authority does not process personal data except on instructions. RBAC scoped to purpose-tagged roles, plus service accounts that cannot interactively browse, is how those obligations are implemented in code. Shared logins and ad-hoc `GRANT ALL` break both.

## Role Hierarchy

| Role | Scope | Typical Grants |
|------|-------|----------------|
| Data Consumer | Read gold tables in assigned domain | SELECT on `gold.<domain>.*` |
| Analyst | Read gold + silver in assigned domain | SELECT on `gold.<domain>.*`, `silver.<domain>.*` |
| Data Engineer | Read/write within assigned domain | ALL on `silver.<domain>.*`, `gold.<domain>.*`; SELECT on `bronze.*` |
| Platform Admin | Cross-domain platform management | MANAGE grants, catalog admin |
| Service Account | Pipeline execution | Scoped to specific schemas, no interactive login |
| AI Oversight Operator | Inspect + override high-risk AI system outputs | Read on model inputs/outputs, write on override tables (see [ai.md](ai.md)) |

> [!IMPORTANT]
> **EU AI Act Art. 14 (Human oversight):** Natural persons assigned to oversee a high-risk AI system must have effective access to the system's controls, inputs, and outputs — including the ability to interrupt or override. Oversight is a role, not a side-task. Provision it explicitly, scope it to the model, and audit every override action in the same register as data grants.

## Grant Patterns

```sql
-- Domain-scoped read access
GRANT USE SCHEMA ON gold.marketing TO role_marketing_consumer;
GRANT SELECT ON gold.marketing.* TO role_marketing_consumer;

-- Time-bounded elevated access (via automation)
GRANT SELECT ON silver.finance.* TO user_jane
  -- Tracked externally: expires 2024-03-15, ticket DATA-1234
```

## Service Account Policy

- One service account per pipeline/application — no shared accounts. Shared accounts destroy attributability and make Art. 33 scoping ("who accessed what") impossible.
- Service accounts cannot have interactive/UI access. A pipeline credential that can log into a notebook is a human credential in disguise.
- Credentials stored in a secrets manager (Databricks Secrets, AWS Secrets Manager, HashiCorp Vault) — never in code, notebooks, or environment files committed to git.
- Rotate credentials on a 90-day cycle minimum, automated, with break-glass for early rotation on suspected compromise.
- Scope to specific schemas; never grant `ALL PRIVILEGES` to a service account.
- Bind service accounts to a declared purpose (linked to a contract in [data_contracts.md](data_contracts.md)) — a credential reused across purposes breaks Art. 5(1)(b) purpose limitation.

> [!WARNING]
> **GDPR Art. 32(1)(d) (Regular testing and evaluation):** Art. 32(1)(d) requires regular testing of the effectiveness of technical measures. A 90-day rotation policy that runs on schedule, with automated revocation of unrotated credentials, is the operational evidence. "We rotate when we remember" is not testing.

## Access Review Process

- **Quarterly**: review all role memberships. Remove users who changed teams or left. Output is a signed record, not just a meeting.
- **On transfer**: when an employee changes team, revoke old domain access in the same change as granting new — never additive-only.
- **On departure**: immediate revocation, automated via HRIS integration. Lag between HRIS termination and access revocation is the most common insider exfiltration window.
- **Break-glass**: emergency access grants require two approvers and auto-expire in 24h. Every break-glass session triggers a mandatory post-hoc audit review and is escalated for review under [incident_response.md](incident_response.md) if it touches personal data.

> [!IMPORTANT]
> **GDPR Art. 5(2) (Accountability) + Art. 32(1)(d):** Break-glass with two approvers, 24h auto-expire, and mandatory post-hoc review is the operational realisation of demonstrable accountability. The two-approver requirement defeats unilateral access; the 24h expiry defeats forgotten standing access; the post-hoc audit produces the documentary evidence Art. 5(2) demands. A break-glass workflow without the review step is theatre.

## Audit of Grants and Revokes

- Every `GRANT`, `REVOKE`, role-membership change, break-glass session, and oversight-operator override emits an audit event with actor, target, principal, scope, timestamp, ticket, and approver(s).
- Retention of access-control audit events matches the longest retention of the data they govern — see [retention.md](retention.md) and [audit.md](audit.md).
- Anomaly detection on grant patterns (off-hours grants, bulk grants, grants to dormant accounts) feeds the on-call queue per [incident_response.md](incident_response.md).

> [!IMPORTANT]
> **GDPR Art. 30 (Records of processing) + Art. 33 (Breach notification):** Without a complete, queryable audit of grants and revokes, you cannot answer the Art. 33(3) scoping questions ("categories and approximate number of data subjects and records concerned") within the 72-hour clock. The access log is the evidence base for both Art. 30 records and Art. 33 reports. Treat it as regulatory infrastructure, not ops nice-to-have. Details in [audit.md](audit.md).

## Best Practices

- Use groups/roles as the unit of access management — never grant to individual users in production.
- Automate role assignment from HR/identity systems where possible; manual provisioning drifts.
- Deny by default: new tables inherit no access until explicitly granted via a contract or registered role.
- Separate read and write roles — analysts should never need write access to production tables.
- Monitor for anomalous access patterns: unusual query volumes, off-hours access, cross-domain queries, bulk PII scans. Surface these on the access dashboard in [consumption.md](consumption.md).
- Surface purpose tags from data contracts in the BI tool so analysts see *why* they have access, not just *that* they do.

## Anti-patterns

- Granting `SELECT *` on entire catalogs to broad groups — breaks Art. 25(2) and Art. 32(4) in one stroke.
- Service accounts with human-level privileges or interactive login.
- Access reviews that exist on paper but are never executed — Art. 5(2) accountability requires evidence, not policy documents.
- Relying solely on BI-tool permissions without enforcing at the data layer — one misconfigured share exposes everything underneath.
- Shared credentials across multiple pipelines — destroys attribution and Art. 33 scoping.
- Break-glass grants that never expire because the automation was never wired up.
- Human-oversight operators for high-risk AI systems provisioned ad-hoc instead of through a defined role with audited overrides.
