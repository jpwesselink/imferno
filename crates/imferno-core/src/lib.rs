//! imferno-core — SMPTE ST 2067 IMF parser and validator.

pub mod assetmap;
pub mod catalogue;
pub mod cpl;
pub mod diagnostics;
pub(crate) mod dsig;
pub mod js_keys;
#[doc(hidden)]
pub use dsig::fuzz as fuzz_signature;
pub mod mxf;
pub mod opl;
pub mod package;
pub mod requirements;
pub mod scm;
pub mod storage;
pub mod validation;

pub mod xsd;

#[cfg(test)]
pub(crate) mod test_timing;

// Re-export the most-used diagnostic types at crate root so that
// `crate::Severity`, `crate::ValidationReport`, etc. resolve correctly
// (required by diagnostics/rules.rs which uses `use crate::{Severity, ValidationReport}`).
pub use diagnostics::{
    Category, CriticalError, Edition, Location, ParseResult, Rule, RuleId, Severity, Spec,
    Strength, ValidationIssue, ValidationProfile, ValidationReport,
};

#[cfg(test)]
mod test_timing_tests {
    use crate::test_timing::assert_linear;

    /// The check itself catches quadratic work.
    #[test]
    #[should_panic(expected = "expected about 10× for linear work")]
    fn quadratic_work_fails() {
        assert_linear(
            "quadratic",
            1_000,
            |n| n,
            |&n| {
                let mut x = 0u64;
                for i in 0..n {
                    for j in 0..n {
                        x = std::hint::black_box(x.wrapping_add((i ^ j) as u64));
                    }
                }
                x
            },
        );
    }
}
