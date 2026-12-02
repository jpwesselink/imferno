//! The XML signature code must not panic on any input: the Signer and
//! Signature of a document, its verification (canonical XML, digests, RSA)
//! and the ST 430-2 certificate profile, RFC 2253 names and DER
//! certificates. The seeds are signed documents and certificates of the
//! test fixtures.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    imferno_core::fuzz_signature(data);
});
