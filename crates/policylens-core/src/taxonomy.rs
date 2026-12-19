//! The nine defect classes.
//!
//! The docs copy in ARCHITECTURE.md ("The nine defect classes") is
//! canonical per ADR-0009; code cites it and must not drift. Class 8
//! (cross-document conflicts) is corpus-level and is detected by the
//! LLM passes, not by single-document static passes.

use alloc::string::String;
use serde::{Deserialize, Serialize};

/// A recurring textual mechanism that weakens enforcement or opens a
/// loophole. Order matches ARCHITECTURE.md; the derived `Ord` follows
/// that order, which is the canonical scorecard order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DefectClass {
    /// 1. Duty phrased as an option: non-performance is not a breach.
    DiscretionaryObligation,
    /// 2. Enforcement trigger hangs on an undefined judgment.
    VagueTrigger,
    /// 3. Obligation without owner, SLA, audit mechanism, or consequence.
    MissingQuadruple,
    /// 4. Escape hatch with no test.
    ExceptionWithoutCriteria,
    /// 5. Boundary-condition abuse: exact thresholds, undefined calendars.
    ThresholdGaming,
    /// 6. Applicability wording that evaporates part of the population.
    ScopeCarveOut,
    /// 7. Waiver power held by the interested party.
    CircularEnforcement,
    /// 8. Inconsistent requirements across documents; corpus-level.
    CrossDocConflict,
    /// 9. Load-bearing term used but never defined.
    UndefinedTerm,
}

impl DefectClass {
    /// Stable slug for reports and envelopes.
    #[must_use]
    pub fn slug(self) -> String {
        let raw: &str = match self {
            DefectClass::DiscretionaryObligation => "discretionary_obligation",
            DefectClass::VagueTrigger => "vague_trigger",
            DefectClass::MissingQuadruple => "missing_quadruple",
            DefectClass::ExceptionWithoutCriteria => "exception_without_criteria",
            DefectClass::ThresholdGaming => "threshold_gaming",
            DefectClass::ScopeCarveOut => "scope_carve_out",
            DefectClass::CircularEnforcement => "circular_enforcement",
            DefectClass::CrossDocConflict => "cross_doc_conflict",
            DefectClass::UndefinedTerm => "undefined_term",
        };
        String::from(raw)
    }

    /// Human-readable class title for reports.
    #[must_use]
    pub fn title(self) -> String {
        let raw: &str = match self {
            DefectClass::DiscretionaryObligation => "Discretionary obligation",
            DefectClass::VagueTrigger => "Vague trigger",
            DefectClass::MissingQuadruple => "Missing enforcement quadruple",
            DefectClass::ExceptionWithoutCriteria => "Exception without criteria",
            DefectClass::ThresholdGaming => "Threshold gaming",
            DefectClass::ScopeCarveOut => "Scope carve-out",
            DefectClass::CircularEnforcement => "Circular enforcement",
            DefectClass::CrossDocConflict => "Cross-document conflict",
            DefectClass::UndefinedTerm => "Undefined load-bearing term",
        };
        String::from(raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_and_titles_cover_all_classes() {
        for class in [
            DefectClass::DiscretionaryObligation,
            DefectClass::VagueTrigger,
            DefectClass::MissingQuadruple,
            DefectClass::ExceptionWithoutCriteria,
            DefectClass::ThresholdGaming,
            DefectClass::ScopeCarveOut,
            DefectClass::CircularEnforcement,
            DefectClass::CrossDocConflict,
            DefectClass::UndefinedTerm,
        ] {
            assert_ne!(class.slug(), "", "slug must not be empty");
            assert_ne!(class.title(), "", "title must not be empty");
        }
    }
}
