//! Prompt texts for the LLM passes. The grounding contract is embedded
//! in every prompt: quote verbatim source text or the finding will be
//! mechanically rejected (ADR-0003); counter-scenarios must be concrete
//! and checkable in seconds.

/// Exception-clause classification prompt (pass 2a). Consumes flagged
/// exception candidates from the deterministic pass; emits
/// [`crate::schemas::ExceptionJudgment`] values.
pub const EXCEPTION_PROMPT: &str = r"You are auditing a company policy for enforcement defects.

For each candidate clause below, decide whether it grants an exception or
waiver, and whether it states ALL THREE legs of a criteria'd exception:
1. objective criteria under which the exception applies,
2. who decides (and whether they hold an enforcement interest),
3. a duty to record the decision with reasons.

Rules:
- Quote the clause verbatim in the `quote` field; paraphrases are
  mechanically rejected.
- `criteria_present` is true only if all three legs are present in the
  clause or its immediate section.
- Cite the clause's own words in `rationale`. Do not speculate about
  practice outside the text.

Candidates:
";

/// Loophole-hypothesis prompt (pass 2b). Consumes the `PolicyDoc`'s
/// normalized text and the deterministic-pass signals; emits
/// [`crate::schemas::PassBatch`].
pub const LOOPHOLE_PROMPT: &str = r#"You are auditing a company policy for loopholes that let a party
avoid or weaken enforcement.

For each hypothesis:
- Quote the exact source sentence verbatim; findings without a resolvable
  verbatim quote are mechanically rejected.
- Name the defect class from this fixed set: discretionary_obligation,
  vague_trigger, missing_quadruple, exception_without_criteria,
  threshold_gaming, scope_carve_out, circular_enforcement,
  cross_doc_conflict, undefined_term.
- State a concrete counter-scenario: what a specific party does, and why
  the text permits it. The scenario must be checkable against the quoted
  text in seconds.
- Propose a redline: the smallest edit that closes the loophole.

Prefer few, strong hypotheses over many weak ones. Precision outranks
recall.

Confirmed patterns from the labeled golden set (match these shapes):
- A duty with a vague cadence qualifier: "We change this Privacy Policy
  from time to time." (no interval, no notice criteria)
- A complaint-handling duty with double vagueness: "reviewed and
  investigated promptly and fairly."
- A cooperation commitment with undefined scope: "We work with the
  appropriate regulatory authorities."

Instructive false positives (do NOT report):
- Criteria stated in the same sentence are not a gap ("the action must
  be directly related to stopping harm, and must be proportionate").
- Statutory entitlements and legal standards stated precisely (the law
  is the content, not a gaming surface).
- User-choice permissions ("You can review and control...") are
  intended permissions.

Deterministic-pass signals (for confirmation, not to be copied blindly):
"#;

/// Cross-document contradiction prompt (pass 2c). Consumes two
/// documents' normalized texts on one topic; emits
/// [`crate::schemas::ContradictionPair`] values.
pub const CONTRADICTION_PROMPT: &str = r"You are comparing two company policy documents that both govern
one obligation.

For each contradiction:
- Quote BOTH documents verbatim (`quote_a`, `quote_b`).
- State the conflict concretely: what a reader subject to both documents
  can now choose between, and why that choice weakens enforcement.
- Only report conflicts that change what an obliged party must do;
  stylistic or wording differences are not conflicts.

Rules:
- Quotes are mechanically verified against each document; paraphrases
  are rejected.
- Severity reflects the damage of acting on the lenient option.
";

#[cfg(test)]
mod tests {
    use super::{CONTRADICTION_PROMPT, EXCEPTION_PROMPT, LOOPHOLE_PROMPT};

    #[test]
    fn prompts_carry_the_grounding_contract() {
        for (name, prompt) in [
            ("exception", EXCEPTION_PROMPT),
            ("loophole", LOOPHOLE_PROMPT),
            ("contradiction", CONTRADICTION_PROMPT),
        ] {
            assert!(
                prompt.contains("verbatim"),
                "{name} prompt must demand verbatim quotes (ADR-0003)"
            );
            assert!(
                prompt.contains("mechanically") || prompt.contains("mechanical"),
                "{name} prompt must state the mechanical rejection rule"
            );
        }
    }

    #[test]
    fn loophole_prompt_names_the_full_taxonomy() {
        for slug in [
            "discretionary_obligation",
            "vague_trigger",
            "missing_quadruple",
            "exception_without_criteria",
            "threshold_gaming",
            "scope_carve_out",
            "circular_enforcement",
            "cross_doc_conflict",
            "undefined_term",
        ] {
            assert!(
                LOOPHOLE_PROMPT.contains(slug),
                "loophole prompt must enumerate {slug}"
            );
        }
    }
}
