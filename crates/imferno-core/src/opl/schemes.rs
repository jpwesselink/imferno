//! The Pixel Color Schemes of SMPTE ST 2067-102, per edition: the scheme
//! name (the URI fragment; the pixel type is `<name>-ColorEncodingType`)
//! and the number of code values of its triplet type.

use crate::catalogue::st2067_102::St2067_102Edition;

pub(crate) const NS_2014: &str = "http://www.smpte-ra.org/schemas/2067-102/2014";
/// The namespace of the 2017 and the 2022 editions.
pub(crate) const NS_2017: &str = "http://www.smpte-ra.org/schemas/2067-102/2017";

/// ST 2067-102:2014 Clauses 5-8.
const V2014: &[(&str, u32)] = &[
    ("REC709-RGB-8", 256),
    ("REC709-RGB-10", 1024),
    ("REC709-Full-RGB-10", 1024),
    ("REC709-YCbCr-8", 256),
];

/// ST 2067-102:2017 Clauses 5-32 (also in 2022, same clauses).
const V2017: &[(&str, u32)] = &[
    ("REC709-RGB-8", 256),
    ("REC709-RGB-10", 1024),
    ("REC709-Full-RGB-10", 1024),
    ("REC709-YCbCr-8", 256),
    ("REC709-YCbCr-10", 1024),
    ("xvYCC-YCbCr-8", 256),
    ("xvYCC-YCbCr-10", 1024),
    ("REC2020-YCbCr-10", 1024),
    ("REC2020-YCbCr-12", 4096),
    ("REC2020-RGB-10", 1024),
    ("REC2020-RGB-12", 4096),
    ("REC2020-Full-RGB-10", 1024),
    ("REC2020-Full-RGB-12", 4096),
    ("COLOR6-RGB-10", 1024),
    ("COLOR6-Full-RGB-10", 1024),
    ("COLOR6-RGB-12", 4096),
    ("COLOR6-Full-RGB-12", 4096),
    ("COLOR6-RGB-16", 65536),
    ("COLOR6-Full-RGB-16", 65536),
    ("COLOR7-YCbCr-10", 1024),
    ("COLOR7-YCbCr-12", 4096),
    ("COLOR7-YCbCr-16", 65536),
    ("COLOR7-RGB-10", 1024),
    ("COLOR7-Full-RGB-10", 1024),
    ("COLOR7-RGB-12", 4096),
    ("COLOR7-Full-RGB-12", 4096),
    ("COLOR7-RGB-16", 65536),
    ("COLOR7-Full-RGB-16", 65536),
];

/// ST 2067-102:2022 Clauses 33-53, added to those of 2017.
const ADDED_2022: &[(&str, u32)] = &[
    ("REC709-YCbCr-12", 4096),
    ("REC709-RGB-12", 4096),
    ("REC709-Full-RGB-12", 4096),
    ("REC709-YCbCr-16", 65536),
    ("REC709-RGB-16", 65536),
    ("REC709-Full-RGB-16", 65536),
    ("COLOR8-VideoDataRange-YCbCr-10", 1024),
    ("COLOR8-VideoDataRange-YCbCr-12", 4096),
    ("COLOR8-VideoDataRange-RGB-10", 1024),
    ("COLOR8-VideoDataRange-RGB-12", 4096),
    ("REC709-VideoDataRange-YCbCr-8", 256),
    ("REC709-VideoDataRange-YCbCr-10", 1024),
    ("REC709-VideoDataRange-YCbCr-12", 4096),
    ("REC709-VideoDataRange-YCbCr-16", 65536),
    ("xvYCC-VideoDataRange-YCbCr-8", 256),
    ("xvYCC-VideoDataRange-YCbCr-10", 1024),
    ("REC2020-VideoDataRange-YCbCr-10", 1024),
    ("REC2020-VideoDataRange-YCbCr-12", 4096),
    ("COLOR7-VideoDataRange-YCbCr-10", 1024),
    ("COLOR7-VideoDataRange-YCbCr-12", 4096),
    ("COLOR7-VideoDataRange-YCbCr-16", 65536),
];

/// Deprecated by ST 2067-102:2022 (Clauses 10 and 11).
pub(crate) const DEPRECATED_2022: &[&str] = &["xvYCC-YCbCr-8", "xvYCC-YCbCr-10"];

fn find(list: &[(&str, u32)], name: &str) -> Option<u32> {
    list.iter().find(|(n, _)| *n == name).map(|(_, m)| *m)
}

/// The number of code values of scheme `name` in `edition`, if it defines it.
pub(crate) fn levels(edition: St2067_102Edition, name: &str) -> Option<u32> {
    match edition {
        St2067_102Edition::V2014 => find(V2014, name),
        St2067_102Edition::V2017 => find(V2017, name),
        St2067_102Edition::V2022 => find(V2017, name).or_else(|| find(ADDED_2022, name)),
    }
}

/// Whether scheme `name` exists in the 2022 edition only.
pub(crate) fn only_2022(name: &str) -> bool {
    find(V2017, name).is_none() && find(ADDED_2022, name).is_some()
}

/// The scheme name of a pixel type local name (`REC709-RGB-10-ColorEncodingType`).
pub(crate) fn type_scheme(local: &str) -> Option<&str> {
    local.strip_suffix("-ColorEncodingType")
}
