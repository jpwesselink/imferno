//! Editions of W3C IMSC1 (TTML Profiles for Internet Media Subtitles and
//! Captions).
//!
//! No rule of its own yet: what ST 2067-2 §5.4.2 makes apply of IMSC to the
//! timed text document of a Timed Text Track File (some prohibited
//! parameters, the parameters a document needs for frames, ticks and
//! pixels, no text under the Image Profile) is checked by ST 2067-2 rules.
//! ST 2067-2:2016 cites IMSC 1.0 (W3C Recommendation of 21 April 2016),
//! ST 2067-2:2020 IMSC 1.1 (8 November 2018); ST 2067-2:2013 cites
//! SMPTE-TT, not IMSC. IMSC 1.0.1 and 1.2 are cited by no standard imferno
//! checks. The editions are here so the requirement list
//! ([`crate::requirements`]) knows them.

crate::diagnostics::rule::editions! {
    /// Editions of W3C IMSC1 imferno knows.
    pub enum Imsc1Edition for crate::diagnostics::rule::Spec::Imsc1 {
        V1_0 => "1.0",
        V1_1 => "1.1",
    }
}
