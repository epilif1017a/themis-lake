# AI / ML

## Summary

AI/ML standards define how AI and ML systems are developed, governed, and operated in the lakehouse. The EU AI Act is a risk-tiered regulation: most engineering effort lands on the *high-risk* tier (Annex III use cases) and on *general-purpose AI* (Art. 53). GDPR runs in parallel — every AI system processing personal data needs an Art. 6 lawful basis, an Art. 35 DPIA where relevant, and an Art. 22 human-intervention path for automated decisions with legal or similarly significant effects. The two regulations converge on the same operational artefacts: model registry, training-data lineage, logs, human oversight, incident reporting.

## Principles

- **Risk-proportionate governance**. Controls scale with the AI Act tier. A spam filter does not need a Fundamental Rights Impact Assessment; a credit model does.
- **Data quality is upstream of model quality**. Bias, drift, and label noise are lakehouse problems before they are model problems — governance starts in [data_contracts.md](data_contracts.md), not in MLflow.
- **Human oversight is designed in, not bolted on**. Where Art. 14 applies, the override path, the escalation queue, and the stop-the-system control are part of the system architecture from day one.
- **Transparency is a UX requirement**. AI-generated content, chatbots, and biometric categorisation are labelled at the point of interaction, not in a footer or T&Cs.
- **Minimal and purposeful data use**. Training data is not a free input — repurposing operational personal data for training without a fresh Art. 6 basis is unlawful processing.

---

## Risk Classification

The EU AI Act sorts systems into four tiers. Every AI system built or hosted in the lakehouse is classified in the model registry before any production deployment.

| Tier | Description | Examples | Obligation Level |
|------|-------------|----------|-----------------|
| **Unacceptable (Art. 5)** | Prohibited | Social scoring, real-time remote biometric ID in public spaces, untargeted facial-image scraping, emotion recognition in workplace/education, biometric categorisation inferring sensitive attributes, manipulative/exploitative techniques | Must not be built or deployed |
| **High-Risk (Art. 6 + Annex III)** | Significant impact on rights, safety, or access to essential services | Credit scoring, CV screening, performance evaluation, education access/grading, essential public/private services, law enforcement risk profiling, migration/border control, justice administration, democratic processes, safety components of regulated products, biometric ID & categorisation | Full Chapter III obligations (Arts. 9–15, 17) |
| **Limited Risk (Art. 50)** | Transparency obligations | Chatbots, emotion recognition, biometric categorisation, deepfakes, AI-generated text on matters of public interest | Inform the natural person |
| **Minimal Risk** | No specific regulatory obligation | Spam filters, internal recommendation engines, analytics models with no individual decisioning | Best-effort documentation |

> [!IMPORTANT]
> **EU AI Act Art. 6 + Annex III:** Classification is not editorial — Annex III lists the exact high-risk use cases (biometrics, critical infrastructure, education, employment, essential services *including credit scoring and life/health insurance pricing*, law enforcement, migration, justice, democratic processes). If your use case fits an Annex III heading, the system is high-risk regardless of internal labelling. Document the classification decision and the Annex III reference in the model registry entry — "we decided it wasn't high-risk" without that reference is not a defence.

<!-- -->

> [!CAUTION]
> **EU AI Act Art. 5 — Prohibited practices:** The following are banned outright, no business-justification override: (a) subliminal/manipulative techniques that materially distort behaviour and cause harm; (b) exploitation of vulnerabilities of a person or group due to age, disability, or social/economic situation; (c) social scoring by public authorities leading to detrimental treatment outside the original context or disproportionate to the conduct; (d) predictive policing based solely on profiling; (e) untargeted scraping of facial images from internet/CCTV to build facial-recognition databases; (f) emotion recognition in the workplace and education (narrow medical/safety exceptions); (g) biometric categorisation inferring race, political opinions, trade-union membership, religion, sex life, sexual orientation; (h) real-time remote biometric identification in publicly accessible spaces for law enforcement (narrow exceptions). Block these at design review, not at deployment.

---

## High-Risk AI Obligations

High-risk systems require all of the following before production. Each row maps to a specific AI Act article — keep the article reference in the model registry.

| Obligation | Requirement | AI Act Reference | Where Enforced |
|------------|-------------|------------------|----------------|
| Risk management system | Iterative process across the lifecycle: identify, estimate, evaluate, mitigate, test | Art. 9 | Lifecycle docs in registry |
| Data and data governance | Training/validation/test sets relevant, sufficiently representative, free of errors, complete for intended purpose; bias examination | Art. 10 | Unity Catalog + [data_contracts.md](data_contracts.md) + DQ tests |
| Technical documentation | Drawn up before placing on market, kept up to date | Art. 11 + Annex IV | Model registry + repo |
| Record-keeping (logs) | Automatic recording of events over the system's lifetime | Art. 12 + Art. 19 | [audit.md](audit.md) |
| Transparency to deployers | Instructions for use covering intended purpose, accuracy, limitations, oversight measures, expected lifetime | Art. 13 | Instructions-for-use doc |
| Human oversight | Designed in: ability to monitor, interpret outputs, intervene, override, stop | Art. 14 | System design |
| Accuracy, robustness, cybersecurity | Declared metrics, tested for adversarial/out-of-distribution behaviour | Art. 15 | CI/CD gate |
| Quality Management System | Provider-side QMS covering design, dev, QA, change management, incident handling | Art. 17 | Org-level QMS |
| Post-market monitoring | Plan for proportionate, ongoing monitoring after market placement | Art. 72 | Monitoring runbook |
| Serious incident reporting | Report within statutory clocks | Art. 73 | [incident_response.md](incident_response.md) |

> [!IMPORTANT]
> **EU AI Act Arts. 9–15 + 17 — High-risk obligations are evidenced, not asserted.** Each obligation produces an artefact: Art. 9 → risk register entry, Art. 10 → data governance documentation, Art. 11 → Annex IV technical file, Art. 12 → log retention configuration, Art. 13 → instructions-for-use document, Art. 14 → human-oversight design doc, Art. 15 → accuracy/robustness/security test results, Art. 17 → QMS procedure references. The model registry is the index; the artefacts are the evidence. Notified bodies and market-surveillance authorities can request the technical file (Annex IV) — "we have governance" is not a substitute for the file itself.

---

## Training Data Standards

Training data is governed exactly like production analytical data, with additional obligations under Art. 10.

- **Lineage**. All training datasets tracked in Unity Catalog with full column lineage to source systems.
- **Quality gates**. Training datasets pass completeness/consistency/freshness checks before use (see [data_contracts.md](data_contracts.md)).
- **Representativeness and bias examination**. Document representational gaps, temporal biases, label-noise estimates, and protected-group coverage in the model card.
- **PII controls**. Training data complies with [pii_handling.md](pii_handling.md). Direct identifiers pseudonymised or removed before training unless a documented Art. 6 (and Art. 9 where applicable) basis justifies otherwise.
- **Lawful basis pinned per dataset**. Confirm and record the GDPR Art. 6 basis for using personal data in training. Re-using operational personal data for ML training is *new processing* with a *new purpose* under Art. 5(1)(b) — it needs its own lawful basis, not the original one.
- **Version pinning**. Pin to a Delta snapshot so retraining is reproducible. A model card pointing to "the customer table as of training" is unfalsifiable.

> [!IMPORTANT]
> **EU AI Act Art. 10 + GDPR Art. 6/Art. 9:** Art. 10 requires training, validation, and test sets to be "relevant, sufficiently representative, and to the best extent possible, free of errors and complete in view of the intended purpose". Where personal data is involved, Art. 6 (general lawful basis) and Art. 9 (special-category prohibition) apply on top. Art. 10(5) gives a narrow allowance: providers *may* process special-category data **strictly necessary** for ensuring bias detection and correction, subject to safeguards (technical limitations on re-use, pseudonymisation, access controls, deletion when no longer needed). This is not a general training-data licence for sensitive attributes — scope it tightly and document the necessity test.

---

## Model Lifecycle

| Stage | Standard |
|-------|----------|
| **Development** | MLflow experiment tracking; record hyperparameters, metrics, training data snapshot, environment hash |
| **Validation** | Held-out test set + fairness slices + adversarial/OOD tests; peer review for high-risk systems |
| **Registration** | MLflow Model Registry + model card + Annex IV technical file + risk tier + lawful basis |
| **Deployment** | High-risk systems require governance sign-off; dev → staging → prod promotion; instructions-for-use shipped with the artefact |
| **Monitoring** | Data drift, prediction drift, performance degradation, fairness metric drift; alert on threshold breach; feed [incident_response.md](incident_response.md) on serious-incident criteria |
| **Retirement** | Documented retirement reason; artefacts + documentation archived per [retention.md](retention.md). High-risk artefacts retained at least 10 years post-market-placement per Art. 18 |

---

## Model Card and Technical Documentation

The model card is the **deployer-facing** summary; the **Annex IV technical file** is the regulator-facing artefact. They share content but serve different audiences.

Model card content (required for high-risk, recommended for all):

1. **Purpose and intended deployers**. What problem, who uses it, what it must not be used for.
2. **Risk tier and Annex III reference** (if high-risk).
3. **Training data**. Sources, snapshot date, size, known limitations, representational gaps.
4. **Performance metrics**. Accuracy, precision/recall, calibration, fairness across protected slices, OOD behaviour.
5. **Known limitations and failure modes**. Confidence thresholds, refusal behaviour, prompt-injection resistance for LLM-backed systems.
6. **Human oversight design**. Who reviews what, override mechanism, escalation queue, stop control.
7. **Explainability approach**. Feature importance, SHAP, counterfactuals — whatever the deployer can act on.
8. **Owner**. Accountable team and named DRI.

> [!IMPORTANT]
> **EU AI Act Art. 11 + Annex IV:** Providers of high-risk AI systems draw up technical documentation **before** placing the system on the market and **keep it up to date**. Annex IV specifies the minimum content: general description, detailed description of elements and development process (including methodologies, training/validation/test data choices, oversight measures, pre-determined changes), monitoring/functioning/control specifications, risk management system per Art. 9, lifecycle changes log, performance metrics and limitations, EU declaration of conformity, and the post-market monitoring plan. Model card + git history is not Annex IV — the technical file is a distinct, versioned, regulator-ready document.

---

## Logging and Traceability

High-risk AI systems automatically log events that materially affect the system's risk profile: inputs, outputs, decisions, model version, deployer ID, timestamp, geographic context where relevant.

- Logs are tamper-evident (append-only, hash-chained, or equivalent — see [audit.md](audit.md)).
- Personal data in logs follows [pii_handling.md](pii_handling.md) — pseudonymise direct identifiers in log payloads.
- Retention bound by both AI Act minima and GDPR storage limitation. The AI Act floor is the floor; GDPR Art. 5(1)(e) caps the ceiling once the AI Act minimum has been served.

> [!IMPORTANT]
> **EU AI Act Art. 12 + Art. 19 — Automatic logging:** Art. 12 requires high-risk systems to automatically record events ("logs") over their lifetime. Art. 19 requires the **provider** to keep these logs for **at least 6 months** (longer if mandated by sectoral law or by the deployer relationship). Deployers (Art. 26) must keep logs they generate under their control. Logs must support post-market monitoring (Art. 72) and serious-incident investigation (Art. 73). A system that overwrites logs after 30 days fails Art. 19.

---

## Human Oversight

Art. 14 obliges providers to design high-risk systems so that human oversight is **effective during use** — not merely possible in theory. That means: the overseer can understand the output, interpret it correctly, decide whether to act on it, and override or halt the system.

- The overseer is named, trained, and has the authority to override.
- The system surfaces confidence, provenance, and the relevant input features at decision time, not in a separate report.
- "Automation bias" mitigations: confirmations, friction on low-confidence outputs, mandatory review on protected-group outliers.
- A documented appeal path for the affected person, with realistic latency.

> [!WARNING]
> **EU AI Act Art. 14 + GDPR Art. 22 (Automated individual decision-making):** Art. 14 requires effective human oversight in the system design. GDPR Art. 22 gives the data subject the right *not to be subject* to a decision based **solely** on automated processing producing legal or similarly significant effects, with the rights to obtain human intervention, express their view, and contest the decision. A rubber-stamp human who clicks "approve" on 10,000 decisions a day is not Art. 22 human intervention and not Art. 14 effective oversight — both regulators have rejected this pattern. Design for genuine intervention: caseload limits, mandatory review windows, audit trails showing the human reviewed the actual inputs.

---

## Transparency Obligations (Limited-Risk Systems)

> [!IMPORTANT]
> **EU AI Act Art. 50 — Transparency to natural persons:** (1) Systems interacting with natural persons must inform them they are interacting with an AI, unless this is obvious from context. (2) Providers of generative AI systems must mark outputs as artificially generated or manipulated in a machine-readable format. (3) Deployers of emotion recognition or biometric categorisation systems must inform exposed persons. (4) Deployers of deepfakes must disclose the artificial origin; for AI-generated text published on matters of public interest, disclosure is required unless human-edited and editorially controlled. Co-locate the disclosure with the content — a footer note or a buried T&C clause does not satisfy Art. 50. See also [consumption.md](consumption.md) for dashboard/report surfaces.

Operationally:

- Chatbots and conversational agents identify as AI at the start of each interaction and on request.
- AI-generated content (text, images, synthetic data) is labelled as machine-generated at the point of display.
- Emotion recognition / biometric categorisation systems notify individuals before processing.

---

## General-Purpose AI (GPAI)

> [!IMPORTANT]
> **EU AI Act Art. 53 — GPAI provider obligations:** Providers of general-purpose AI models must: (a) draw up and keep up to date the model's technical documentation (training/testing process, evaluation results); (b) provide information and documentation to downstream providers integrating the model — what they need to understand capabilities and limitations and to comply with their own AI Act obligations; (c) put in place a policy to respect EU copyright law (including reservations of rights under Art. 4(3) of Directive 2019/790); (d) publish a sufficiently detailed summary of the content used for training. Open-source GPAI models released under a free and open-source licence are exempt from (a) and (b), but not from (c) and (d).

<!-- -->

> [!CAUTION]
> **EU AI Act Art. 55 — GPAI with systemic risk:** GPAI models with systemic risk (compute-threshold-triggered or designated by the AI Office) carry additional duties: state-of-the-art model evaluations including adversarial testing, assess and mitigate systemic risks, track and report serious incidents, ensure adequate cybersecurity. If you procure a frontier model from a provider, contractually flow down both Art. 53 documentation and Art. 55 evaluation evidence — without it, your high-risk system inherits an undocumented dependency.

Internal use of GPAI / foundation models:

- Model card references the upstream provider's technical documentation (Art. 53) and the systemic-risk evaluation (Art. 55) where applicable.
- If the GPAI is integrated into a high-risk system, the high-risk obligations (Arts. 9–15) apply to the *integrated system* — the GPAI provider's documentation supports your obligations but does not discharge them.
- Cross-border calls to GPAI APIs follow [transfers.md](transfers.md) — region of inference, sub-processor chain, retention of prompts and completions.

---

## DPIA and Fundamental Rights Impact Assessment

> [!IMPORTANT]
> **GDPR Art. 35 (DPIA) + EU AI Act Art. 27 (FRIA):** Art. 35 requires a Data Protection Impact Assessment where processing is likely to result in high risk to rights and freedoms — high-risk AI systems processing personal data almost always meet that threshold. Art. 27 separately requires a **Fundamental Rights Impact Assessment** from deployers of high-risk AI systems that are bodies governed by public law, private entities providing public services, and from deployers in two specific Annex III areas: credit scoring (point 5(b)) and life/health insurance risk assessment and pricing (point 5(c)). FRIA covers intended use, period and frequency, categories of affected persons, specific risks of harm, human-oversight measures, and remediation plan. DPIA and FRIA overlap but are not interchangeable — produce both where both apply, and cross-reference them in the model registry.

---

## Serious Incidents

> [!CAUTION]
> **EU AI Act Art. 73 — Serious incident reporting:** Providers of high-risk AI systems report serious incidents to the market surveillance authority of the Member State where the incident occurred. Default deadline: **15 days** from awareness of a causal link (or reasonable likelihood) between the system and the harm. Death of a person: **10 days**. Widespread infringement, or serious and irreversible disruption of critical infrastructure: **no later than 2 days** from awareness. The clock runs from awareness, not from full diagnosis. Operationalise this through [incident_response.md](incident_response.md), which runs the AI Act Art. 73 clock alongside the GDPR Art. 33 72-hour clock — a wrongful-denial incident is often both.

---

## Governance and Oversight

- **AI Risk Register**. Every production AI system: risk tier, Annex III reference if applicable, owner, lawful basis, DPIA/FRIA links, last review date.
- **Annual review**. High-risk systems reviewed annually for accuracy, fairness, drift, and regulatory fit. Output of the review feeds the Annex IV update.
- **Post-market monitoring plan**. Per Art. 72, proportionate to the system and its risk; covers performance, drift, fairness, and the channel for affected persons to report issues.
- **Human appeal path**. Documented and accessible for any high-risk decision; latency declared and monitored.
- **GPAI inventory**. Foundation models in internal use catalogued with provider docs, Art. 53 references, transfer mechanism per [transfers.md](transfers.md).

---

## Anti-patterns

- Risk tier "Minimal" assigned by self-classification without checking Annex III — credit, HR screening, and essential-services models default to high-risk regardless of internal optimism.
- Production PII used as raw training data without pseudonymisation or a refreshed Art. 6 basis.
- Training datasets unpinned — retraining produces different results silently and the model card lies.
- Monitoring treated as optional post-deployment — Art. 72 makes it a provider obligation.
- "Human in the loop" that is actually one reviewer rubber-stamping thousands of decisions — fails both Art. 14 and GDPR Art. 22.
- Statistical fairness checks confused with substantive bias examination across protected groups.
- Model card present, Annex IV technical file absent — auditor cannot reconstruct the system.
- Logs retained 30 days — below the Art. 19 six-month floor.
- GPAI integrated into a high-risk pipeline with no record of Art. 53 docs from the provider.
- Serious AI incident triaged by security alone with no AI risk owner — different clock, different content (see [incident_response.md](incident_response.md)).
- DPIA produced, FRIA skipped, on a public-service or credit-scoring deployer use case.
