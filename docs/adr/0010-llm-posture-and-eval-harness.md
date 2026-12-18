# ADR-0010: LLM provider posture and evaluation harness

**Date**: 2026-12-18
**Status**: proposed
**Deciders**: wyatt (operator), policylens design session

## Context

LLM passes (exception classification, loophole hypotheses,
contradiction detection, redline suggestions) need a provider and an
evaluation story. llm-kit is the estate's single LLM seam
(OpenAI-compatible transport over fetch-kit, `FakeTransport` for
offline tests); it currently exposes one provider dialect, and its
streaming adapter lands with the January MVP (ADR-0038 upstream). No
LLM key file exists yet in `~/.config/opencode/keys/`.

## Decision

- All model calls go through `llm-kit`; policylens holds no provider
  SDKs. Provider credentials come from a 0600 key file under
  `~/.config/opencode/keys/`, read at spawn, never stored in repo or
  state.
- LLM passes emit structured output validated against finding and
  classification schemas; failures re-prompt once, then degrade to
  deterministic-pass findings only.
- Every LLM finding passes the ADR-0003 exact-quote gate before
  ranking.
- Evaluation: a labeled golden set of 10 to 30 public policies with
  hand-marked defects; policies later amended or litigated serve as
  ground-truth anchors. Precision outranks recall in the report, so
  the harness reports precision@topN per defect class, not just F1.
- Offline determinism: all tests run against `FakeTransport`; no test
  touches a live provider.

## Alternatives Considered

### Direct provider SDK in policylens
- **Pros**: immediate access to the newest models and structured-output
  features.
- **Cons**: forks the estate seam; usage and budget ledging bypass
  model-router; key handling duplicates estate pattern.
- **Why not**: estate-first contract; provider needs go upstream as
  llm-kit contributions.

### Multi-provider from day one
- **Pros**: model diversity for evaluation.
- **Cons**: llm-kit ships one dialect today; multi-provider is an
  upstream capability, not a policylens decision.
- **Why not**: single seam, single dialect, revisit upstream.

## Consequences

### Positive
- Provider, budgets, and key handling inherit estate ownership.
- The golden set doubles as the fixture corpus for deterministic-pass
  tests.

### Negative
- Provider capabilities bounded by llm-kit's normalized shape.

### Risks
- llm-kit 0.1.0-dev churn: policylens pins the crate version and tracks
  the January MVP milestone rather than main.
