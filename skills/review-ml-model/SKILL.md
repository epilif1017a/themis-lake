---
name: review-ml-model
description: Reviews an ML model registered in MLflow against internal standards. Use when the user asks to review, audit, or validate a registered model and its artefacts.
argument-hint: "[model name]"
---

## Role

@themis://wiki/roles/ai-engineer

## Instructions

Review the MLflow registered model `$ARGUMENTS` against internal AI standards.

Before writing your review, execute the answer_from_wiki tool to retrieve the relevant AI standards and guidelines.

Audit each of the following artefacts and flag any gaps or non-compliance:

### Model Registry
- Is the model registered in Unity Catalog Model Registry with the correct environment (dev / staging / prod)?
- Does it have a model card covering purpose, risk tier, known limitations, and owner?
- Is the risk tier (EU AI Act) recorded?

### MLflow Experiments
- Are all training runs logged with parameters, metrics, and the training data snapshot?
- Is the best run clearly linked to the registered model version?
- Are evaluation metrics (accuracy, precision/recall, fairness) recorded on a held-out test set?

### Features and Training Data
- Are input features defined in the Feature Store to ensure training/serving consistency?
- Is the training dataset version-pinned (Delta time travel snapshot)?
- Is full column lineage tracked in Unity Catalog from source tables to the training dataset?
- Does the training data comply with PII handling standards (pseudonymised or justified)?

### Code and Reproducibility
- Is training code versioned in source control and linked from the MLflow run?
- Can the model be retrained from scratch using the pinned dataset and logged parameters?

### Serving and Monitoring
- Is the model deployed via a Mosaic AI Model Serving endpoint (real-time or batch)?
- Are data drift and prediction drift monitors configured with alerting thresholds?
- Is there a human escalation path for high-stakes automated decisions?

### Governance
- Is an incident reporting process in place?
- Is the model listed in the AI Risk Register?
