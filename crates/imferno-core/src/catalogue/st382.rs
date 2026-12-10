//! Editions of SMPTE ST 382 (Mapping AES3 and Broadcast Wave Audio into
//! the MXF Generic Container).
//!
//! No rule of its own yet: what ST 2067-2 §5.3 makes apply of ST 382 (clip
//! wrapping, the Wave Audio Essence Descriptor) is checked by ST 2067-2
//! rules. ST 2067-2:2013 cites the 2007 edition with its Amendments 1:2012
//! and 2:2013 (`2007-Am1-Am2`); ST 2067-2:2016 and :2020 cite the 2007
//! edition without them; ST 2067-204:2026 cites ST 382 undated, which is
//! the 2023 edition. The editions are here so the requirement list
//! ([`crate::requirements`]) knows them.

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 382 imferno knows.
    pub enum St382Edition for crate::diagnostics::rule::Spec::St382 {
        V2007 => "2007",
        /// The 2007 edition as Amendment 1:2012 and Amendment 2:2013
        /// change it.
        V2007Am1Am2 => "2007-Am1-Am2",
        V2023 => "2023",
    }
}
