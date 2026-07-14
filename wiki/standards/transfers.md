# Data Transfers (Cross-border)

## Summary

A "transfer" under EU law is any disclosure of personal data to a controller, processor, or other recipient in a third country (outside the EU/EEA) or to an international organisation. In a lakehouse, transfers happen at three layers that engineers underestimate: **storage region**, **compute region**, and **service-provider sub-processing** (managed services, ML APIs, observability vendors). Cross-border is not just a network egress event — it is also a function call to a US-hosted LLM API.

## Principles

- **Region-pin by default**. Storage *and* compute pinned to the data's jurisdictional region. Cross-region operations are a deliberate decision with a documented basis.
- **Transfer = function call**. Sending personal data to a model endpoint, observability vendor, or any external service is a transfer if the recipient is outside the EU/EEA — regardless of bytes-on-wire mechanics.
- **No transfer without a mechanism**. Every personal-data transfer outside the EU/EEA has one of: an adequacy decision, Standard Contractual Clauses, Binding Corporate Rules, or a documented derogation. "Cloud provider handles it" is not a mechanism.
- **Sub-processor visibility**. The set of sub-processors of every managed service touching personal data is enumerated, reviewed, and consented to.

> [!CAUTION]
> **GDPR Chapter V (Arts. 44–50):** Transfers of personal data to a third country are prohibited unless a Chapter V mechanism applies. The mechanisms (in order of preference): (1) adequacy decision under Art. 45 (currently includes the EU-US Data Privacy Framework for certified US recipients, UK, Switzerland, Japan, Korea, and others); (2) appropriate safeguards under Art. 46 — primarily the 2021 Standard Contractual Clauses or Binding Corporate Rules; (3) narrow derogations under Art. 49 (consent, contract necessity, important reasons of public interest) — these are exceptional, not operational. Schrems II (CJEU C-311/18) added the requirement to perform a **Transfer Impact Assessment** even when relying on SCCs.

> [!WARNING]
> **GDPR Arts. 13(1)(f) and 14(1)(f) — Information obligations:** Where personal data is transferred to a third country or international organisation, the controller must inform data subjects of: the fact of transfer, the Chapter V mechanism used, and how to obtain a copy of the safeguards. Privacy notices that omit this fail Art. 13/14.

---

## What counts as a transfer

| Action | Transfer? | Mechanism needed? |
| --- | --- | --- |
| Writing to S3 bucket in `us-east-1` | Yes | Yes |
| Spinning a Spark cluster in a US region against EU-resident data | Yes (compute is processing in the third country) | Yes |
| Calling a US-hosted LLM API with EU customer support transcripts | Yes | Yes |
| Sending logs containing IP addresses to a US-based observability vendor | Yes | Yes |
| Routing through a US CDN edge that terminates TLS | Yes (if the edge processes personal data) | Yes |
| Cross-region replication for disaster recovery within EU/EEA | No (intra-EEA) | No |
| Anonymised aggregate metrics export | No (no personal data, if anonymisation is genuine per Recital 26) | No |

---

## Mechanisms

| Mechanism | When it applies | Engineering implication |
| --- | --- | --- |
| **Art. 45 — Adequacy decision** | Recipient country has an adequacy finding | No SCCs required, but track adequacy status (it can be withdrawn) |
| **Art. 46 — SCCs (2021 set)** | Most US/global SaaS providers — Modules 1–4 depending on controller/processor roles | DPA must reference the correct Module; supplementary measures may be needed per Schrems II |
| **Art. 47 — Binding Corporate Rules** | Intra-group transfers within a multinational | Pre-approved by lead supervisory authority |
| **Art. 49 — Derogations** | One-off, narrow cases (explicit consent for that specific transfer, contract necessity) | Not for repetitive operational use |

> [!IMPORTANT]
> **Schrems II — Transfer Impact Assessment:** When relying on SCCs (Art. 46), assess whether the recipient country's laws (especially government access laws) undermine the protection of the data. If yes, apply **supplementary measures**: end-to-end encryption with keys held in the EU, pseudonymisation before transfer, contractual + organisational measures. The assessment is documented and revisited when circumstances change. "SCCs in the DPA" alone is not sufficient.

---

## Engineering pattern: region pinning

```python
# Spark + Delta — pin storage account region in catalog metadata
spark.sql("""
    ALTER CATALOG eu_prod
    SET TBLPROPERTIES ('region' = 'eu-west-1', 'jurisdiction' = 'EU')
""")

# Cluster compute region pinned via policy (compute.md)
# Cross-region job submission denied at policy layer, not just configured
```

- One catalog per jurisdiction. Catalog name encodes region (`eu_prod_*`, `us_prod_*`).
- Compute policies (see [compute.md](compute.md)) restrict cluster region to the catalog's region.
- Cross-region replication for DR allowed only within the same jurisdiction tier (EU→EU, US→US).
- Service-account tokens are region-scoped — a `eu_prod` token cannot start a `us` cluster.

---

## ML and AI transfers (the new risk surface)

LLM and ML APIs are the easiest place to leak data across borders silently. A single `requests.post` in a notebook can constitute a transfer.

> [!CAUTION]
> **EU AI Act Art. 2 — Extraterritorial scope + GDPR Chapter V:** The AI Act applies to (a) providers placing AI systems on the EU market regardless of where the provider is established (Art. 2(1)(a)); (b) deployers established in the EU (Art. 2(1)(b)); and (c) providers and deployers in third countries where the AI system's output is used in the EU (Art. 2(1)(c)). Combined with GDPR Chapter V, an EU deployer calling a US-hosted foundation model with personal data must (1) have a Chapter V mechanism for the personal-data transfer and (2) ensure the provider's AI Act obligations (transparency, technical documentation, GPAI provider duties under Art. 53) are contractually flowed down.

Patterns:

- **EU-resident model endpoints** for personal-data prompts where available.
- **Pseudonymise before send**: replace direct identifiers with surrogate keys at the application boundary; never send raw PII to a model API.
- **Prompt + completion retention**: vendor must contractually support deletion of prompts and completions to satisfy GDPR Art. 17 erasure obligations on demand, with a maximum retention window aligned to the controller's stated purpose. "Vendor uses prompts for training" needs Art. 6 lawful basis review — most operational use cases cannot rely on legitimate interest here.
- **Vector indexes**: an embedding of personal data is still personal data (it is a hash that often supports re-identification). Apply transfer rules to the index, not just the source.

---

## Sub-processor inventory

For every managed service touching personal data, maintain:

| Field | Notes |
| --- | --- |
| Provider | Vendor name and entity |
| Service | Specific product / endpoint |
| Sub-processors | The vendor's downstream processors (often non-EU) |
| Data categories | What personal data flows |
| Region | Where processing occurs |
| Mechanism | Adequacy / SCCs (Module) / BCR / derogation |
| TIA | Link to Transfer Impact Assessment, last reviewed |
| DPA | Link to Data Processing Agreement (GDPR Art. 28) |

This inventory is part of the Art. 30 records of processing (see [audit.md](audit.md) and [data_contracts.md](data_contracts.md)).

---

## Anti-patterns

- Choosing cloud region by latency alone without checking the data's jurisdiction.
- Letting interactive clusters launch in any region — region pinning belongs in compute policy, not in tribal knowledge.
- LLM API calls with raw PII because "it's just one prompt".
- SCC checkbox in the DPA without a Transfer Impact Assessment.
- Treating embeddings, hashes, and tokens as non-personal data when they remain re-identifiable.
- Assuming intra-EU subprocessor → the sub-sub-processor is also EU. Audit the chain.
- Privacy notice silent on transfers — Art. 13/14 violation by omission.
