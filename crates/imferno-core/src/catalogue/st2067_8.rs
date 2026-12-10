//! Editions of SMPTE ST 2067-8 (IMF Common Audio Labels).
//!
//! No rule of its own yet: the labels ST 2067-8 defines are checked by the
//! ST 2067-2 rules on §5.3.6.6 (Table 8), the clause that makes it apply.
//! The editions are here so the requirement list ([`crate::requirements`])
//! knows them.

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 2067-8 (IMF Common Audio Labels) imferno knows.
    pub enum St2067_8Edition for crate::diagnostics::rule::Spec::St2067_8 {
        V2013 => "2013",
    }
}
