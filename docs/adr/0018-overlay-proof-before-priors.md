# ADR-0018: Overlay proof before priors; flywheel memory

**Date**: 2026-12-19
**Status**: accepted
**Deciders**: wyatt (operator), policylens roadmap session

## Context

Measured binding-instrument precision is 6/47 = 0.13, with the per-class
prior data recorded (vague_trigger 4/14 strongest; missing_quadruple
1/17 genre-broken on CoCs; discretionary_obligation 1/11). Three build
options competed: implement severity-modifier priors now, wire the LLM
passes via git dep, or prove the corporate overlay workflow end to end.
The prior-design guardrail (ADR-0011) requires genre-spread labels
(about 200) before priors land, and ADR-0015 defers the LLM seam to a
January trigger.

## Decision

The next build block is the **corporate overlay proof**: one real
corporate policy capture end to end (chromium capture → import →
analyze → suggest → confirm → eval), plus **flywheel memory** — eval
results appended to a `policylens.eval-history` envelope so precision
and confirmed-yield trend over corpus and label growth. Priors
implementation waits for overlay labels to reach the genre-spread
threshold; the eval gains **layer attribution** (deterministic vs LLM
precision reported separately) when Phase 1 wires.

## Alternatives Considered

### Priors now
- **Pros**: the measured 1/17 missing_quadruple is strong evidence.
- **Cons**: 118 labels from two thin genres; tuning now overfits and
  the guardrail (ADR-0011) says wait.
- **Why not**: overlay labels are the prerequisite the guardrail set.

### LLM wiring via git dep
- **Pros**: early measurement of the designed precision layer.
- **Cons**: ADR-0015 chose wait-with-trigger; the churn risk stands.
- **Why not**: the trigger date is the recorded decision; the eval
  harness gains layer attribution meanwhile.

## Consequences

### Positive
- The overlay workflow is proven on a real capture before it becomes
  the label-growth engine.
- Precision and confirmed-yield become tracked trends, not one-off
  numbers.
- The layer-attribution design is settled before llm-kit wiring.

### Negative
- Calibration waits on capture labor for the overlay.

### Risks
- The overlay proof picks a capture that misrepresents the workflow
  (too easy or too hard); mitigated by choosing a mid-difficulty
  corporate policy page (JS-rendered, PDF-adjacent) as the proof.
