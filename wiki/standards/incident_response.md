# Incident Response

## Summary

Incident response defines how data and AI-system incidents are detected, classified, contained, reported, and reviewed. Two clocks dominate this standard: **GDPR's 72-hour breach notification** and the **EU AI Act's 15-day serious-incident report**. Both run from the moment of *awareness*, not the moment of full diagnosis — every other process here exists to make those clocks meetable.

## Principles

- **Detection over diagnosis**. The clocks start when you become *aware* of a likely incident, not when root cause is established. Optimise for early signal capture.
- **One register, one severity scale**. All data + AI incidents in the same register with the same severity scale — split registers cause miscategorisation and missed clocks.
- **Containment before forensics**. Stop the bleeding (revoke, isolate, throttle) before investigating. The audit log preserves the forensic evidence regardless.
- **No silent closure**. Every incident closes with a documented decision: not-reportable (with rationale), reported, or escalated. "Probably fine" is not a valid closure.

> [!CAUTION]
> **GDPR Art. 33(1) — 72-hour breach notification:** Personal-data breaches must be notified to the competent supervisory authority "without undue delay and, where feasible, not later than 72 hours after having become aware of it." The clock starts at *awareness of likely breach*, not full confirmation. Late notification requires a justification of the delay. Build detection that pages on hour 0, not hour 70.

> [!CAUTION]
> **EU AI Act Art. 73 — Serious incident reporting:** Providers of high-risk AI systems report serious incidents to the market surveillance authority of the Member State where the incident occurred. Default deadline: 15 days after awareness. For incidents involving death, the deadline is **10 days**. For widespread infringement or critical-infrastructure disruption, **immediate** and within 2 days. The clock runs from establishment of a causal link (or its reasonable likelihood) between the AI system and the harm.

---

## Incident classification

| Class | Definition | Examples |
| --- | --- | --- |
| **Personal data breach** | Accidental or unlawful destruction, loss, alteration, unauthorised disclosure of, or access to, personal data (GDPR Art. 4(12)) | Misdirected report, leaked credentials, ransomware, public S3 bucket, vendor compromise |
| **AI serious incident** | Malfunction or use of a high-risk AI system that leads to, or could lead to, death, serious harm to health, serious infringement of fundamental rights, serious disruption of critical infrastructure, or serious damage to property/environment (EU AI Act Art. 3(49)) | Wrongful credit denial at scale, biased screening output, model drift causing safety harm |
| **Data quality incident** | DQ failure that produces incorrect output to a consumer or automated decision | Pipeline produced inflated revenue, wrong customer segmentation |
| **Access / audit anomaly** | Suspicious access pattern, possible insider exfiltration, off-hours bulk export | Analyst downloads full PII table, service account hitting unfamiliar tables |
| **Availability** | Pipeline or serving outage breaching SLA | Hourly pipeline down 4h, model endpoint 5xx storm |

A single event can map to more than one class — apply each clock independently. A bias-driven wrongful-denial incident is both a GDPR Art. 22 issue and an EU AI Act Art. 73 issue.

---

## Severity scale

| Severity | Trigger | Response |
| --- | --- | --- |
| SEV-1 | Personal data breach with likely high risk to rights/freedoms; AI serious incident; broad data corruption affecting decisions | Immediate page; war room; SEV-1 review within 5 business days |
| SEV-2 | Personal data breach unlikely to result in high risk; localised DQ failure with downstream impact | Page on-call within 1h; post-mortem within 10 business days |
| SEV-3 | Contained, low-impact (e.g., misrouted internal report); access anomaly with no confirmed exfiltration | Ticket; lightweight write-up within 15 business days |

---

## Response timeline

```
T+0          Detection signal (alert, report, SIEM, user complaint)
T+0..15min   On-call confirms or dismisses; opens incident ticket
T+15min..1h  Containment actions (revoke, rotate, isolate)
T+1h..24h    Scope: who, what, how many records, which jurisdictions
T+24h..72h   GDPR Art. 33 notification decision + filing (if applicable)
T+24h..72h   Notify controller if you are processor (GDPR Art. 33(2))
T+24h..N     GDPR Art. 34 communication to data subjects in parallel —
             "without undue delay" when likely high risk; do NOT defer
             to a 30-day SLA. Run alongside Art. 33, not after it.
T+0..2d      EU AI Act Art. 73 short-clock filing for widespread
             infringement or critical-infrastructure disruption
T+0..10d     EU AI Act Art. 73 for incidents involving death
T+0..15d     EU AI Act Art. 73 general serious-incident default
T+5..15d     Post-mortem and remediation plan
```

---

## Scoping checklist (within 24h of detection)

A breach report needs the answer to all of these. Capture them in the incident ticket as you find them.

1. **Categories of personal data** affected (regular vs special-category under GDPR Art. 9 — different reporting weight).
2. **Approximate number of data subjects** and **records** concerned.
3. **Categories of data subjects** (customers, employees, minors, vulnerable groups).
4. **Likely consequences** for the data subjects (identity theft, fraud, discrimination, reputational harm).
5. **Measures taken or proposed** to address the breach, including measures to mitigate adverse effects.
6. **Geographic scope** — which jurisdictions are involved (drives which supervisory authority, and whether one-stop-shop applies under GDPR Art. 56).
7. **Contact point** — DPO or other named contact for the supervisory authority.

For AI serious incidents, additionally:

8. **Causal link or reasonable likelihood** between the AI system and the harm.
9. **System identifier**: model registry entry, version, risk tier.
10. **Use context**: deployer, geography, affected population.

> [!IMPORTANT]
> **GDPR Art. 34 (Communication to the data subject):** When a breach is *likely to result in a high risk* to rights and freedoms, the controller must communicate the breach to the affected individuals without undue delay. Exemptions exist (e.g., the data was encrypted with a key the attacker didn't obtain) but rely on documented evidence, not optimism. Treat communication as the default and an exemption as something you justify in writing.

> [!IMPORTANT]
> **GDPR Art. 33(5) — Documentation:** All personal-data breaches must be documented internally — including the facts, effects, and remedial action — **even if they are not reported externally**. The supervisory authority can request this register at any time. A "we decided not to report" decision without a documented file fails Art. 33(5).

---

## Roles and responsibilities

| Role | Responsibility |
| --- | --- |
| Detector (anyone) | Open an incident ticket the moment something looks wrong. Cost of a false positive: minutes. Cost of waiting: hours of the clock. |
| Incident commander | Owns the timeline, decides on classification and severity, calls reporting decisions. |
| Data Protection Officer | Final call on Art. 33 notification, drafts Art. 34 communication, supervisory-authority interface. |
| AI risk owner | For AI incidents: drives Art. 73 decision, model-registry update, post-market monitoring loop. |
| Security/IR | Forensics, containment, evidence preservation. |
| Communications | External and customer communications drafting. |
| Engineering owner | Code/data/system remediation. |

---

## Post-incident

- **Post-mortem** for every SEV-1 and SEV-2 within stated SLA. Blameless — focus on the system, not the individual.
- **Remediation plan** tracked to closure with named owner and deadline.
- **Pattern analysis** quarterly: are the same root causes recurring? Update the relevant standard.
- **Audit log review**: confirm the audit trail captured what was needed. If not, that's a [audit.md](audit.md) gap and must be filed as its own follow-up.
- **AI model retirement decision** for AI incidents: does the model continue to serve, with what mitigations, or is it pulled?

---

## Detection inputs (what feeds the on-call queue)

- DLP / egress monitoring
- Audit log anomalies (per [audit.md](audit.md))
- DQ test failures with consumer impact (per [testing.md](testing.md))
- Model drift / fairness threshold breaches (per [ai.md](ai.md))
- External reports — customer complaints, security researcher disclosure, regulator inquiry
- Vendor / processor notifications (GDPR Art. 33(2) flow runs the other direction when you're the controller)

---

## Anti-patterns

- Discovering a breach via a tweet because internal detection didn't fire.
- "We'll wait until we're sure before we file" — Art. 33 says without undue delay from *awareness*, not certainty.
- Closing an incident without documenting the not-reportable rationale (Art. 33(5) violation).
- AI serious incidents triaged by the security team alone with no AI risk owner — different clock, different content.
- One-time emergency response with no playbook update — same incident class hits again with the same scramble.
- Treating processor-side breaches as someone else's problem — Art. 33(2) puts the obligation on the processor to notify the controller "without undue delay".
