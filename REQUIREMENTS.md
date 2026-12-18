# Requirements — policylens

Numbered, testable requirements. Every requirement maps to at least one named
test/script check; every security-relevant check cites at least one
requirement. Doc comments on the implementing item carry `REQ-NNN` tags.

## Template (toolchain) requirements

| ID | Requirement | Priority |
|----|-------------|----------|
| REQ-T-001 | `make ci` runs the same scripts CI runs; no CI-only steps | MUST |
| REQ-T-002 | Fresh clone → green `make ci` inside the devcontainer with zero manual steps | MUST |
| REQ-T-003 | Both devcontainer flavors (image, nix) build and reach green CI | MUST |
| REQ-T-004 | Monorepo layout demonstrates one internal dependency between packages | MUST |

## Security

| ID | Requirement | Priority |
|----|-------------|----------|
| REQ-T-100 | No secrets in the scaffold; `.env.example` pattern only | MUST |
| REQ-T-101 | CI workflows run with least-privilege `permissions:` blocks | MUST |

## Domain requirements (policylens)

| ID | Requirement | Priority |
|----|-------------|----------|
| REQ-D-001 | `PolicyDoc` parses and round-trips through JSON deterministically (`BTreeMap` ordering); the untrusted-parse boundary never panics (fuzz target `parse_policydoc`) | MUST |
| REQ-D-002 | Every finding carries a verbatim quote and a section anchor; the grounding gate rejects quotes that do not resolve exactly (modulo whitespace), never auto-corrects, never fuzzy-matches | MUST |
| REQ-D-003 | Static passes (modality, vague terms, thresholds, exceptions, quadruple, scope, undefined terms) are deterministic, and every static finding passes the grounding gate by construction | MUST |
| REQ-D-004 | Defect classes are the nine in ARCHITECTURE.md (canonical copy); class 8 is corpus-level and never emitted by single-document passes | MUST |

## Traceability Matrix

| Requirement | Check (script, test) | Property class |
|-------------|----------------------|----------------|
| REQ-T-001 | `make ci` == `.github/workflows/ci.yml` step list | structural |
| REQ-T-002 | devcontainer postCreate + `make ci` in CI devcontainer job | integration |
| REQ-T-004 | `policylens-ingest` and `policylens-report` depend on `policylens-core` (workspace internal dep) | structural |
| REQ-D-001 | `tests/roundtrip.rs`; fuzz target `fuzz_targets/parse_policydoc.rs` | property |
| REQ-D-002 | `tests/quote_gate.rs`, including the whitespace-invariance proptest | property |
| REQ-D-003 | `tests/passes.rs`; `passes::tests` grounding invariant | structural |
| REQ-D-004 | `tests/passes.rs::fixture_exercises_expected_classes` | structural |
