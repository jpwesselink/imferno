//! Encrypted Track Files (ST 429-6:2006), checked without the key:
//!
//! - the essence container labels, the Cryptographic Framework label and
//!   the Cryptographic Context in the header metadata (§4 to §6);
//! - the items of the first encrypted triplets of the essence (§7, §8.1);
//! - for an Image Track File that uses ST 429-6 for frame integrity
//!   (ST 2067-2:2016 and 2020 §5.2.4), whose Cipher Key is fixed, the MIC
//!   of those triplets, recomputed with that key.
//!
//! Native-only, like the other `mxf::*` modules.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use sha1::{Digest, Sha1};

use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::catalogue::st2067_2::{self, St2067_2Edition};
use crate::catalogue::st429_6::{self, St429_6Edition};
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::audio_mca::{extract_all_fields, extract_field, parse_ul_bytes};
use crate::mxf::partitions::EncryptedTriplet;

/// ST 2067-2 §5.2.4: the Cipher Key of frame integrity Track Files.
pub const FRAME_INTEGRITY_CIPHER_KEY: [u8; 16] = [
    0xcd, 0xea, 0x9b, 0x5a, 0x9b, 0xf0, 0x0a, 0x0d, 0x56, 0x4d, 0xd5, 0xff, 0x0c, 0x19, 0x75, 0x7d,
];

/// Most bytes one MIC is computed over: a frame far beyond any real one
/// is not read.
const MAX_MIC_BYTES: u64 = 1 << 30;

/// The SHA-1 initial hash value (FIPS 180), the `t` of FIPS 186-2
/// Appendix 3.3.
const SHA1_IV: [u32; 5] = [
    0x6745_2301,
    0xefcd_ab89,
    0x98ba_dcfe,
    0x1032_5476,
    0xc3d2_e1f0,
];

/// G(t, c) of FIPS 186-2 Appendix 3.3: the SHA-1 compression function on
/// `c` padded with zeros to one 512-bit block, from the initial value t.
fn g(c: &[u8]) -> [u8; 20] {
    let mut block = [0u8; 64];
    let n = c.len().min(64);
    block[..n].copy_from_slice(&c[..n]);
    let mut state = SHA1_IV;
    sha1::block_api::compress(&mut state, &[block]);
    let mut out = [0u8; 20];
    for (o, w) in out.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        o.copy_from_slice(&w.to_be_bytes());
    }
    out
}

/// x1 of FIPS 186-2 Appendix 3.1 with the b-bit seed-key `xkey` (b =
/// 8 × its length, big-endian), XSEED 0 and no "mod q": x0 = G(t, XKEY),
/// XKEY = (1 + XKEY + x0) mod 2^b, x1 = G(t, XKEY).
fn fips186_x1(xkey: &[u8]) -> [u8; 20] {
    let x0 = g(xkey);
    let mut k = xkey.to_vec();
    let mut carry = 1u16;
    for i in 0..k.len() {
        let at = k.len() - 1 - i;
        let add = if i < x0.len() {
            x0[x0.len() - 1 - i]
        } else {
            0
        };
        let sum = u16::from(k[at]) + u16::from(add) + carry;
        k[at] = (sum & 0xff) as u8;
        carry = sum >> 8;
    }
    g(&k)
}

/// The MIC keys ST 429-6 §7.10 can be read to derive from `cipher_key`:
/// x1 of FIPS 186-2 Appendix 3.1 with the key as XKEY. The text leaves
/// open how a 128-bit key makes the b-bit XKEY (FIPS 186-2 requires
/// b ≥ 160) and whether HMAC-SHA1 "with 128-bit key" takes x1 or its
/// first 128 bits, so every reading is returned: b = 160 with the key in
/// the high bits, b = 128, b = 160 with the key in the low bits; each with
/// x1 cut to 16 bytes or whole.
///
/// The first is the common reading, that of the widely used reference
/// implementation (asdcplib): b = 160, the key in the high bits of XKEY
/// (followed by four zero bytes), the first 16 bytes of x1.
pub fn mic_keys(cipher_key: &[u8; 16]) -> Vec<Vec<u8>> {
    let mut high = cipher_key.to_vec();
    high.extend_from_slice(&[0; 4]);
    let mut low = vec![0u8; 4];
    low.extend_from_slice(cipher_key);
    let mut out: Vec<Vec<u8>> = Vec::new();
    for xkey in [high, cipher_key.to_vec(), low] {
        let x1 = fips186_x1(&xkey);
        for key in [x1[..16].to_vec(), x1.to_vec()] {
            if !out.contains(&key) {
                out.push(key);
            }
        }
    }
    out
}

/// HMAC-SHA1 (RFC 2104) with a key of at most 64 bytes.
struct HmacSha1 {
    inner: Sha1,
    outer_key: [u8; 64],
}

impl HmacSha1 {
    fn new(key: &[u8]) -> Self {
        let mut k = [0u8; 64];
        let n = key.len().min(64);
        k[..n].copy_from_slice(&key[..n]);
        let mut inner = Sha1::new();
        inner.update(k.map(|b| b ^ 0x36));
        HmacSha1 {
            inner,
            outer_key: k.map(|b| b ^ 0x5c),
        }
    }

    fn update(&mut self, data: &[u8]) {
        self.inner.update(data);
    }

    fn finalize(self) -> [u8; 20] {
        let mut outer = Sha1::new();
        outer.update(self.outer_key);
        outer.update(self.inner.finalize());
        let mut out = [0u8; 20];
        out.copy_from_slice(&outer.finalize());
        out
    }
}

/// The index of the first of `keys` the 20-byte MIC of triplet `t`
/// verifies with (ST 429-6 §7.10: HMAC-SHA1 over every byte from the start
/// of the Encrypted Source Value to the MIC item, its length field
/// included), `Some(None)` when it verifies with none. `None` when the
/// triplet has no 20-byte MIC or cannot be read.
pub fn mic_verifies<R: Read + Seek>(
    r: &mut R,
    t: &EncryptedTriplet,
    keys: &[Vec<u8>],
) -> Option<Option<usize>> {
    let mic = t.mic?;
    let end = t.mic_at?;
    let len = end.checked_sub(t.source_value_at)?;
    if len > MAX_MIC_BYTES {
        return None;
    }
    let mut macs: Vec<HmacSha1> = keys.iter().map(|k| HmacSha1::new(k)).collect();
    r.seek(SeekFrom::Start(t.source_value_at)).ok()?;
    let mut left = len;
    let mut buf = vec![0u8; 64 * 1024];
    while left > 0 {
        let n = usize::try_from(left.min(buf.len() as u64)).ok()?;
        r.read_exact(&mut buf[..n]).ok()?;
        for m in &mut macs {
            m.update(&buf[..n]);
        }
        left -= n as u64;
    }
    Some(macs.into_iter().position(|m| m.finalize() == mic))
}

/// ST 2067-2 §5.2.4 (2016, 2020): the MICs of the triplets of a frame
/// integrity Image Track File verify with the fixed Cipher Key. One
/// finding naming the first triplet whose MIC does not. And ST 429-6
/// §7.10: a Warning naming the first triplet whose MIC verifies only with
/// a key derived another way than the common reading (see [`mic_keys`]).
pub fn check_frame_integrity_key<R: Read + Seek>(
    r: &mut R,
    triplets: &[EncryptedTriplet],
    path: &Path,
    spec_ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    if !st2067_2::FrameIntegrityCipherKey.in_edition(spec_ed) {
        return Vec::new();
    }
    let keys = mic_keys(&FRAME_INTEGRITY_CIPHER_KEY);
    let mut checked = 0usize;
    let mut failed: Vec<u64> = Vec::new();
    let mut other_reading: Vec<u64> = Vec::new();
    for t in triplets {
        match mic_verifies(r, t, &keys) {
            Some(Some(0)) => checked += 1,
            Some(Some(_)) => {
                checked += 1;
                other_reading.push(t.at);
            }
            Some(None) => {
                checked += 1;
                failed.push(t.at);
            }
            None => {}
        }
    }
    let mut issues = Vec::new();
    if let (Some(first), Some(ed)) = (other_reading.first(), st429_6_edition(spec_ed)) {
        issues.push(
            ValidationIssue::from_rule(
                &st429_6::MicKeyDerivation,
                ed,
                "The frames of this image track file verify only with a MIC key derived in a less common way, which other players may not check.",
            )
            .with_detail(format!(
                "MXF {}: the MIC of {} of the {checked} encrypted triplets checked verifies only \
                 with a key derived from Cipher Key cdea9b5a9bf00a0d564dd5ff0c19757d in another \
                 way than FIPS 186-2 with the key in the high bits of a 160-bit seed key and the \
                 first 128 bits of x1 (ST 429-6 §7.10 can be read either way); the first is at \
                 byte {first}",
                path.display(),
                other_reading.len()
            ))
            .with_location(Location::at_offset(path, *first)),
        );
    }
    let Some(first) = failed.first() else {
        return issues;
    };
    issues.push(
        ValidationIssue::from_rule(
            &st2067_2::FrameIntegrityCipherKey,
            spec_ed,
            "The frames of this image track file do not verify with the fixed frame integrity key.",
        )
        .with_detail(format!(
            "MXF {}: the MIC of {} of the {checked} encrypted triplets checked does not verify \
         with the key derived from Cipher Key cdea9b5a9bf00a0d564dd5ff0c19757d (another key \
         was used, or the frames are damaged); the first is at byte {first}",
            path.display(),
            failed.len()
        ))
        .with_location(Location::at_offset(path, *first)),
    );
    issues
}

/// The ST 429-6 edition ST 2067-2 `ed` references, if any: 2006 for 2016
/// and 2020; 2013 references none.
pub fn st429_6_edition(ed: St2067_2Edition) -> Option<St429_6Edition> {
    match ed {
        St2067_2Edition::V2013 => None,
        St2067_2Edition::V2016 | St2067_2Edition::V2020 => Some(St429_6Edition::V2006),
    }
}

/// Table 1: the Encrypted Essence Container label (byte 8 not compared).
pub(crate) const ENCRYPTED_CONTAINER: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x07, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x0b, 0x01, 0x00,
];
/// Table 2: the Cryptographic Framework label (byte 8 not compared).
const FRAMEWORK_LABEL: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x07, 0x0d, 0x01, 0x04, 0x01, 0x02, 0x01, 0x01, 0x00,
];
/// Table 7: AES-CBC with a 128-bit key (byte 8 not compared).
const AES_CBC: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x07, 0x02, 0x09, 0x02, 0x01, 0x01, 0x00, 0x00, 0x00,
];
/// Table 8: HMAC-SHA1 with a 128-bit key (byte 8 not compared).
const HMAC_SHA1: [u8; 16] = [
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x07, 0x02, 0x09, 0x02, 0x02, 0x01, 0x00, 0x00, 0x00,
];

/// Whether `label` is the Encrypted Essence Container label (Table 1),
/// byte 8 aside.
pub(crate) fn is_encrypted_container(label: &[u8; 16]) -> bool {
    same_label(label, &ENCRYPTED_CONTAINER)
}

/// Whether the file says its essence is encrypted (ST 429-6 §4): the
/// Encrypted Essence Container label is in the Preface EssenceContainers
/// of `regxml`, in a File Descriptor's ContainerFormat, or in a partition
/// pack batch of `partition_containers`.
pub fn labels_encrypted_essence(
    regxml: &str,
    partition_containers: &[(u64, Vec<[u8; 16]>)],
) -> bool {
    batch(regxml, "EssenceContainers")
        .iter()
        .any(is_encrypted_container)
        || extract_all_fields(regxml, "ContainerFormat")
            .iter()
            .filter_map(|v| parse_ul_bytes(v))
            .any(|l| is_encrypted_container(&l))
        || partition_containers
            .iter()
            .any(|(_, b)| b.iter().any(is_encrypted_container))
}

/// Whether the encrypted triplets of a Track File carry their plaintext
/// readable without a key: its Cryptographic Context names no cipher (an
/// all-zero CipherAlgorithm), or each of the `triplets` read has a
/// Plaintext Offset equal to its Source Length, so no byte of it is
/// encrypted (ST 429-6 §7.4). Frame integrity Image Track Files are made
/// so (ST 2067-2:2016 and 2020 §5.2.4). `triplets` are the first few of
/// the file ([`crate::mxf::partitions::first_encrypted_triplets`]), so the
/// offsets are judged on a sample; the rule's description says so.
pub fn plaintext_readable(regxml: &str, triplets: &[EncryptedTriplet]) -> bool {
    let ciphers: Vec<[u8; 16]> = extract_all_fields(regxml, "CipherAlgorithm")
        .iter()
        .filter_map(|v| parse_ul_bytes(v))
        .collect();
    let no_cipher = !ciphers.is_empty() && ciphers.iter().all(|c| *c == [0u8; 16]);
    no_cipher
        || (!triplets.is_empty()
            && triplets
                .iter()
                .all(|t| t.plaintext_offset == t.source_length))
}

/// Whether two labels are equal, byte 8 (registry version) aside.
fn same_label(a: &[u8; 16], b: &[u8; 16]) -> bool {
    a.iter()
        .zip(b)
        .enumerate()
        .all(|(i, (x, y))| i == 7 || x == y)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The RegXML elements of the DM chain that carries a Cryptographic
/// Context (ST 429-6 §5, §8.2): the DM Segment and the framework.
const DM_ELEMENTS: [&str; 3] = ["DescriptiveMarker", "DMSegment", "CryptographicFramework"];

/// Whether `xml` holds an element with local name `name` (any prefix,
/// self-closing or not). Only the prefix before a match is walked back
/// over, so a value that repeats `name` many times is still read in
/// linear time.
fn has_element(xml: &str, name: &str) -> bool {
    let bytes = xml.as_bytes();
    let name_char =
        |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.') || b >= 0x80;
    xml.match_indices(name).any(|(at, _)| {
        let after = xml[at + name.len()..].chars().next();
        if !matches!(after, Some('>' | '/' | ' ' | '\t' | '\n' | '\r')) {
            return false;
        }
        let mut i = at;
        if i > 0 && bytes[i - 1] == b':' {
            i -= 1;
            while i > 0 && name_char(bytes[i - 1]) {
                i -= 1;
            }
        }
        i > 0 && bytes[i - 1] == b'<'
    })
}

/// The ULs of the `AUID` items of the first `name` batch in `regxml`.
fn batch(regxml: &str, name: &str) -> Vec<[u8; 16]> {
    extract_field(regxml, name)
        .map(|b| {
            extract_all_fields(&b, "AUID")
                .iter()
                .filter_map(|v| parse_ul_bytes(v))
                .collect()
        })
        .unwrap_or_default()
}

/// A UUID written as RegXML writes it (`urn:uuid:…`), as 16 bytes.
fn uuid_bytes(v: &str) -> Option<[u8; 16]> {
    let v = v.trim();
    let v = v.strip_prefix("urn:uuid:").unwrap_or(v);
    let hex: String = v.chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 {
        return None;
    }
    let mut out = [0u8; 16];
    for (byte, pair) in out.iter_mut().zip(hex.as_bytes().as_chunks::<2>().0) {
        *byte = crate::assetmap::hex_byte(pair)?;
    }
    Some(out)
}

/// The ST 429-6 rules on the header metadata of a Track File whose
/// essence holds encrypted triplets: `regxml` is its header metadata,
/// `partition_containers` the offset and Essence Containers batch of each
/// partition pack.
pub fn check_encrypted_header(
    regxml: &str,
    partition_containers: &[(u64, Vec<[u8; 16]>)],
    path: &Path,
    ed: St429_6Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    // The header metadata set the finding is about.
    let on_file =
        |set: &str, issue: ValidationIssue| issue.with_location(Location::mxf_set(path, set));
    let file = path.display();
    let encrypted = |l: &[u8; 16]| same_label(l, &ENCRYPTED_CONTAINER);

    // §4: the Encrypted Essence Container label in the Preface and the
    // partition packs; the plaintext label in the File Descriptor.
    let mut missing: Vec<String> = Vec::new();
    let preface = !batch(regxml, "EssenceContainers").iter().any(encrypted);
    if preface {
        missing.push("the Preface EssenceContainers".to_string());
    }
    let packs: Vec<u64> = partition_containers
        .iter()
        .filter(|(_, b)| !b.is_empty() && !b.iter().any(encrypted))
        .map(|(at, _)| *at)
        .collect();
    if !packs.is_empty() {
        missing.push(format!("{} partition pack(s)", packs.len()));
    }
    if !missing.is_empty() {
        // The first partition pack without it, else the Preface.
        let location = match packs.first() {
            Some(at) => Location::at_offset(path, *at),
            None => Location::mxf_set(path, "Preface"),
        };
        issues.push(
            ValidationIssue::from_rule(
                &st429_6::EncryptedContainerLabelMissing,
                ed,
                "This track file holds encrypted essence but does not say so in its essence container labels.",
            )
            .with_detail(format!(
                "MXF {file}: the Encrypted Essence Container label 060e2b34.04010107.0d010301.020b0100 \
                 is missing from {}",
                missing.join(" and ")
            ))
            .with_location(location),
        );
    }
    let descriptor_encrypted = extract_all_fields(regxml, "ContainerFormat")
        .iter()
        .filter_map(|v| parse_ul_bytes(v))
        .any(|l| encrypted(&l));
    if descriptor_encrypted {
        issues.push(on_file(
            &crate::mxf::places::file_descriptor(regxml),
            ValidationIssue::from_rule(
                &st429_6::FileDescriptorContainerEncrypted,
                ed,
                "The essence descriptor of this encrypted track file names the encrypted container instead of the plaintext essence.",
            )
            .with_detail(format!(
                "MXF {file}: a File Descriptor's ContainerFormat is the Encrypted Essence Container label"
            )),
        ));
    }

    // §4: the plaintext label is replaced, so no longer listed, in the
    // Preface and the partition packs; the File Descriptor keeps it, and it
    // is the Source Essence Container Label of the context (§6.4).
    let contexts = extract_all_fields(regxml, "CryptographicContext");
    let sources: Vec<[u8; 16]> = contexts
        .iter()
        .filter_map(|c| extract_field(c, "SourceContainerFormat"))
        .filter_map(|v| parse_ul_bytes(&v))
        .collect();
    let descriptors: Vec<[u8; 16]> = extract_all_fields(regxml, "ContainerFormat")
        .iter()
        .filter_map(|v| parse_ul_bytes(v))
        .filter(|l| !encrypted(l))
        .collect();
    // The Generic Container multiple-wrappings label names no container of
    // its own.
    let multiple = |l: &[u8; 16]| l[8..14] == [0x0d, 0x01, 0x03, 0x01, 0x02, 0x7f];
    let plaintext = |l: &[u8; 16]| {
        !encrypted(l)
            && !multiple(l)
            && sources.iter().chain(&descriptors).any(|p| same_label(l, p))
    };
    // Only a batch that lists the encrypted label too: a batch with the
    // plaintext label in its place is EncryptedContainerLabelMissing alone.
    let still = |b: &[[u8; 16]]| {
        b.iter()
            .any(encrypted)
            .then(|| b.iter().find(|l| plaintext(l)).copied())
            .flatten()
    };
    let mut listed: Vec<(Option<u64>, [u8; 16])> = Vec::new();
    if let Some(l) = still(&batch(regxml, "EssenceContainers")) {
        listed.push((None, l));
    }
    for (at, b) in partition_containers {
        if let Some(l) = still(b) {
            listed.push((Some(*at), l));
        }
    }
    if let Some((first, label)) = listed.first() {
        let mut places: Vec<String> = listed
            .iter()
            .take(5)
            .map(|(at, _)| match at {
                None => "the Preface EssenceContainers".to_string(),
                Some(at) => format!("the partition pack at byte {at}"),
            })
            .collect();
        if listed.len() > 5 {
            places.push(format!("and {} more", listed.len() - 5));
        }
        let location = match first {
            Some(at) => Location::at_offset(path, *at),
            None => Location::mxf_set(path, "Preface"),
        };
        issues.push(
            ValidationIssue::from_rule(
                &st429_6::PlaintextContainerLabelListed,
                ed,
                "This encrypted track file still lists the essence container label of its plaintext essence.",
            )
            .with_detail(format!(
                "MXF {file}: the plaintext label {} is still listed in {}; the Encrypted Essence \
                 Container label takes its place there",
                hex(label),
                places.join(", ")
            ))
            .with_location(location),
        );
    }
    if !sources.is_empty() {
        let not_source: Vec<&[u8; 16]> = descriptors
            .iter()
            .filter(|d| !multiple(d) && !sources.iter().any(|s| same_label(d, s)))
            .collect();
        if let Some(d) = not_source.first() {
            // At the context whose label the descriptor does not match.
            issues.push(on_file(
                "CryptographicContext[1]",
                ValidationIssue::from_rule(
                    &st429_6::FileDescriptorContainerNotSource,
                    ed,
                    "The File Descriptor and the Cryptographic Context name different plaintext containers.",
                )
                .with_detail(format!(
                    "MXF {file}: a File Descriptor's ContainerFormat is {}, while the Source \
                     Essence Container Label of the Cryptographic Context is {}. §4 keeps the \
                     plaintext essence's label in the File Descriptor, and §6.4 has the context \
                     carry the original label of that container; one of the two is wrong",
                    hex(*d),
                    sources.iter().take(5).map(|s| hex(s)).collect::<Vec<_>>().join(", ")
                )),
            ));
        }
    }
    // §6.7: the Cryptographic Key ID is a UUID; RegXML writes a value of
    // fewer than 16 bytes as hex, not as urn:uuid.
    for (k, ctx) in contexts.iter().enumerate() {
        let Some(v) = extract_field(ctx, "CryptographicKeyID") else {
            continue;
        };
        if uuid_bytes(&v).is_none() || !v.trim().starts_with("urn:uuid:") {
            issues.push(on_file(
                &format!("CryptographicContext[{}]", k + 1),
                ValidationIssue::from_rule(
                    &st429_6::CryptographicKeyIdNotUuid,
                    ed,
                    "The cryptographic key ID of this encrypted track file is not a UUID.",
                )
                .with_detail(format!(
                    "MXF {file}: CryptographicKeyID is {} ({} bytes), not the 16 bytes of a UUID",
                    v.trim(),
                    v.trim().len() / 2
                )),
            ));
        }
    }

    // §5: the Cryptographic Framework label and a Cryptographic Context.
    if !batch(regxml, "DescriptiveSchemes")
        .iter()
        .any(|l| same_label(l, &FRAMEWORK_LABEL))
    {
        issues.push(on_file(
            "Preface",
            ValidationIssue::from_rule(
                &st429_6::CryptographicFrameworkLabelMissing,
                ed,
                "This encrypted track file does not list the cryptographic framework among its metadata schemes.",
            )
            .with_detail(format!(
                "MXF {file}: Preface DescriptiveSchemes lacks 060e2b34.04010107.0d010401.02010100"
            )),
        ));
    }
    if contexts.is_empty() && !DM_ELEMENTS.iter().any(|e| has_element(regxml, e)) {
        // No DM Segment or framework at all: the chain DM Segment →
        // Cryptographic Framework → Cryptographic Context may not have
        // been converted, so its absence is not known to be in the file.
        issues.push(on_file(
            "Preface",
            ValidationIssue::from_rule(
                &imferno::EncryptionNotFullyValidated,
                ImfernoEdition::Current,
                "Skipped checking the cryptographic context of this encrypted track file: its header metadata shows no descriptive metadata segment.",
            )
            .with_detail(format!(
                "MXF {file}: no CryptographicContext, DMSegment (DescriptiveMarker) or \
                 CryptographicFramework in the header metadata as converted; ST 429-6 §5, \
                 §6.5, §6.6, §7.3 and §8.1 not checked"
            )),
        ));
    } else if contexts.is_empty() {
        issues.push(on_file(
            "Preface",
            ValidationIssue::from_rule(
                &st429_6::CryptographicContextMissing,
                ed,
                "This track file holds encrypted essence but carries no cryptographic context.",
            )
            .with_detail(format!(
                "MXF {file}: no CryptographicContext set in the header metadata"
            )),
        ));
    }

    // §6.5, §6.6: the algorithms of Tables 7 and 8.
    for (k, ctx) in contexts.iter().enumerate() {
        let set = format!("CryptographicContext[{}]", k + 1);
        for (item, listed, rule) in [
            (
                "CipherAlgorithm",
                &AES_CBC,
                &st429_6::CipherAlgorithmNotListed,
            ),
            ("MICAlgorithm", &HMAC_SHA1, &st429_6::MicAlgorithmNotListed),
        ] {
            let value = extract_field(ctx, item);
            let ok = value
                .as_deref()
                .and_then(parse_ul_bytes)
                .is_some_and(|l| l == [0u8; 16] || same_label(&l, listed));
            if !ok {
                let what = if item == "CipherAlgorithm" {
                    "cipher"
                } else {
                    "integrity check (MIC)"
                };
                issues.push(on_file(
                    &set,
                    ValidationIssue::from_rule(
                        rule,
                        ed,
                        format!("The cryptographic context of this track file names an {what} algorithm ST 429-6 does not list."),
                    )
                    .with_detail(format!(
                        "MXF {file}: {item} {}",
                        value.as_deref().unwrap_or("absent")
                    )),
                ));
            }
        }
    }
    issues
}

/// The length of the Encrypted Source Value of a triplet (ST 429-6 §7.7):
/// IV and Check Value, the source value and 1 to 16 bytes of padding
/// after its encrypted part. `None` when the offset exceeds the length.
pub fn esv_len(source_length: u64, plaintext_offset: u64) -> Option<u64> {
    let encrypted = source_length.checked_sub(plaintext_offset)?;
    32u64
        .checked_add(plaintext_offset)?
        .checked_add((encrypted / 16 + 1).checked_mul(16)?)
}

/// The ST 429-6 rules on the encrypted triplets read from a Track File
/// (see [`crate::mxf::partitions::first_encrypted_triplets`]), with its
/// header metadata `regxml`.
pub fn check_encrypted_triplets(
    regxml: &str,
    triplets: &[EncryptedTriplet],
    path: &Path,
    ed: St429_6Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let Some(first) = triplets.first() else {
        return issues;
    };
    // `at`: the triplet the finding is about.
    let on_file =
        |at: u64, issue: ValidationIssue| issue.with_location(Location::at_offset(path, at));
    let file = path.display();
    let n = triplets.len();

    // §7.3: the link names a context of the file, by its Context ID or
    // its InstanceID (the text says both).
    let contexts = extract_all_fields(regxml, "CryptographicContext");
    if !contexts.is_empty() {
        let ids: Vec<[u8; 16]> = contexts
            .iter()
            .flat_map(|c| {
                [
                    extract_field(c, "CryptographicContextID"),
                    extract_field(c, "InstanceID"),
                ]
            })
            .flatten()
            .filter_map(|v| uuid_bytes(&v))
            .collect();
        if let Some(t) = triplets.iter().find(|t| !ids.contains(&t.context_link)) {
            issues.push(on_file(
                t.at,
                ValidationIssue::from_rule(
                    &st429_6::ContextLinkUnknown,
                    ed,
                    "An encrypted frame of this track file refers to a cryptographic context the file does not carry.",
                )
                .with_detail(format!(
                    "MXF {file}: the triplet at byte {} links to {}, which is neither the Context ID \
                     nor the InstanceID of a CryptographicContext",
                    t.at,
                    hex(&t.context_link)
                )),
            ));
        }
    }
    // §8.1: one context per track.
    if let Some(t) = triplets
        .iter()
        .find(|t| t.context_link != first.context_link)
    {
        issues.push(on_file(
            t.at,
            ValidationIssue::from_rule(
                &st429_6::TripletContextsDiffer,
                ed,
                "The encrypted frames of this track file refer to different cryptographic contexts, where one key is allowed per track.",
            )
            .with_detail(format!(
                "MXF {file}: the triplet at byte {} links to {}, the first at byte {} to {}",
                t.at,
                hex(&t.context_link),
                first.at,
                hex(&first.context_link)
            )),
        ));
    }
    // §7.4.
    if let Some(t) = triplets
        .iter()
        .find(|t| t.plaintext_offset > t.source_length)
    {
        issues.push(on_file(
            t.at,
            ValidationIssue::from_rule(
                &st429_6::PlaintextOffsetBeyondSourceLength,
                ed,
                "An encrypted frame of this track file says its encryption starts beyond its end.",
            )
            .with_detail(format!(
                "MXF {file}: the triplet at byte {} has Plaintext Offset {} and Source Length {}",
                t.at, t.plaintext_offset, t.source_length
            )),
        ));
    }
    // §7.7: IV, Check Value, the source value and 1 to 16 bytes of
    // padding that make its encrypted part a multiple of 16 bytes.
    if let Some((t, want)) = triplets.iter().find_map(|t| {
        let want = esv_len(t.source_length, t.plaintext_offset)?;
        (t.source_value_len != want).then_some((t, want))
    }) {
        issues.push(on_file(
            t.at,
            ValidationIssue::from_rule(
                &st429_6::EncryptedSourceValueLength,
                ed,
                "An encrypted frame of this track file does not have the length its source length and padding give it.",
            )
            .with_detail(format!(
                "MXF {file}: the triplet at byte {} has an Encrypted Source Value of {} bytes; \
                 with Plaintext Offset {} and Source Length {} it is {want} bytes \
                 (IV, Check Value, the value and 1 to 16 bytes of padding)",
                t.at, t.source_value_len, t.plaintext_offset, t.source_length
            )),
        ));
    }
    // §7.5: with a Generic Container as plaintext container, the Source
    // Key is the key of one of its essence elements.
    let generic_container = extract_all_fields(regxml, "ContainerFormat")
        .iter()
        .filter_map(|v| parse_ul_bytes(v))
        .any(|l| l[..4] == [0x06, 0x0e, 0x2b, 0x34] && l[8..12] == [0x0d, 0x01, 0x03, 0x01]);
    let gc_element = |k: &[u8; 16]| {
        k[..5] == [0x06, 0x0e, 0x2b, 0x34, 0x01] && k[8..12] == [0x0d, 0x01, 0x03, 0x01]
    };
    if generic_container {
        if let Some(t) = triplets.iter().find(|t| !gc_element(&t.source_key)) {
            issues.push(on_file(
                t.at,
                ValidationIssue::from_rule(
                    &st429_6::SourceKeyNotEssenceElement,
                    ed,
                    "An encrypted frame of this track file does not name an essence element as its plaintext.",
                )
                .with_detail(format!(
                    "MXF {file}: the triplet at byte {} has Source Key {}, not a Generic Container \
                     essence element key",
                    t.at,
                    hex(&t.source_key)
                )),
            ));
        }
    }
    // §7, §7.8 to §7.10: the last three items.
    let items_problem = |t: &EncryptedTriplet| -> Option<String> {
        let (Some(id), Some(seq), Some(mic)) =
            (t.track_file_id_len, t.sequence_number_len, t.mic_len)
        else {
            return Some("ends before its Track File ID, Sequence Number or MIC item".into());
        };
        if (mic > 0) != (id > 0) || (mic > 0) != (seq > 0) {
            return Some(format!(
                "has a {mic}-byte MIC, a {id}-byte Track File ID and a {seq}-byte Sequence Number; \
                 the three are present together or not at all"
            ));
        }
        if mic > 0 && (mic != 20 || id != 16 || seq != 8) {
            return Some(format!(
                "has a {mic}-byte MIC, a {id}-byte Track File ID and a {seq}-byte Sequence Number \
                 instead of 20, 16 and 8 bytes"
            ));
        }
        None
    };
    if let Some((t, why)) = triplets
        .iter()
        .find_map(|t| items_problem(t).map(|w| (t, w)))
    {
        issues.push(on_file(
            t.at,
            ValidationIssue::from_rule(
                &st429_6::TripletOptionalItems,
                ed,
                "An encrypted frame of this track file does not carry its integrity items as ST 429-6 lays them out.",
            )
            .with_detail(format!("MXF {file}: the triplet at byte {} {why}", t.at)),
        ));
    }
    // §7.8: one Track File ID.
    let ids: Vec<(&EncryptedTriplet, [u8; 16])> = triplets
        .iter()
        .filter_map(|t| t.track_file_id.map(|id| (t, id)))
        .collect();
    if let Some((t, id)) = ids.iter().find(|(_, id)| *id != ids[0].1) {
        issues.push(on_file(
            t.at,
            ValidationIssue::from_rule(
                &st429_6::TrackFileIdNotConstant,
                ed,
                "The encrypted frames of this track file name different track files.",
            )
            .with_detail(format!(
                "MXF {file}: the triplet at byte {} has Track File ID {}, the one at byte {} {}",
                t.at,
                hex(id),
                ids[0].0.at,
                hex(&ids[0].1)
            )),
        ));
    }
    // §7.9: Sequence Numbers count up by one, from 1.
    let gap = triplets.windows(2).find(|w| {
        matches!((w[0].sequence_number, w[1].sequence_number),
            (Some(a), Some(b)) if a.checked_add(1) != Some(b))
    });
    if let Some(w) = gap {
        issues.push(on_file(
            w[1].at,
            ValidationIssue::from_rule(
                &st429_6::SequenceNumberNotIncrementing,
                ed,
                "The sequence numbers of the encrypted frames of this track file do not count up by one.",
            )
            .with_detail(format!(
                "MXF {file}: Sequence Number {} at byte {} follows {} at byte {} (of the first {n} triplets)",
                w[1].sequence_number.unwrap_or_default(),
                w[1].at,
                w[0].sequence_number.unwrap_or_default(),
                w[0].at
            )),
        ));
    }
    if let Some(s) = first.sequence_number.filter(|s| *s != 1) {
        issues.push(on_file(
            first.at,
            ValidationIssue::from_rule(
                &st429_6::SequenceNumberFirstNotOne,
                ed,
                "The first encrypted frame of this track file does not have sequence number 1.",
            )
            .with_detail(format!(
                "MXF {file}: the first triplet, at byte {}, has Sequence Number {s}",
                first.at
            )),
        ));
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triplet(at: u64) -> EncryptedTriplet {
        EncryptedTriplet {
            at,
            context_link: [1; 16],
            plaintext_offset: 0,
            source_key: [
                0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x15, 0x01,
                0x08, 0x01,
            ],
            source_length: 100,
            source_value_at: at + 100,
            source_value_len: 144,
            track_file_id_len: Some(16),
            track_file_id: Some([2; 16]),
            sequence_number_len: Some(8),
            sequence_number: Some(at / 1000 + 1),
            mic_len: Some(20),
            mic_at: Some(at + 300),
            mic: Some([0; 20]),
        }
    }

    fn good() -> Vec<EncryptedTriplet> {
        (0..4).map(|i| triplet(i * 1000)).collect()
    }

    const CONTEXT: &str = "<r1:CryptographicContext>\
        <r2:InstanceID>urn:uuid:03030303-0303-0303-0303-030303030303</r2:InstanceID>\
        <r2:CryptographicContextID>urn:uuid:01010101-0101-0101-0101-010101010101</r2:CryptographicContextID>\
        <r2:CipherAlgorithm>urn:smpte:ul:060e2b34.04010107.02090201.01000000</r2:CipherAlgorithm>\
        <r2:MICAlgorithm>urn:smpte:ul:060e2b34.04010107.02090202.01000000</r2:MICAlgorithm>\
        <r2:SourceContainerFormat>urn:smpte:ul:060e2b34.04010107.0d010301.020c0100</r2:SourceContainerFormat>\
        <r2:CryptographicKeyID>urn:uuid:02020202-0202-0202-0202-020202020202</r2:CryptographicKeyID>\
        </r1:CryptographicContext>";

    /// ST 429-6 §4: the plaintext label is gone from the Preface and the
    /// partition packs and kept in the File Descriptor, as the context's
    /// Source Essence Container Label; §6.7: the Key ID is a UUID.
    #[test]
    fn st429_6_plaintext_label_and_key_id_are_checked() {
        let run = |xml: &str, packs: &[(u64, Vec<[u8; 16]>)]| {
            codes(check_encrypted_header(
                xml,
                packs,
                Path::new("/e.mxf"),
                St429_6Edition::V2006,
            ))
        };
        let plain = parse_ul_bytes("urn:smpte:ul:060e2b34.04010107.0d010301.020c0100").unwrap();
        // Byte 8 aside: listed with another registry version.
        let plain_v13 = parse_ul_bytes("urn:smpte:ul:060e2b34.0401010d.0d010301.020c0100").unwrap();
        // The plaintext label next to the encrypted one, in the Preface and
        // in two partition packs.
        let both = header(CONTEXT).replace(
            "</r2:EssenceContainers>",
            "<r2:AUID>urn:smpte:ul:060e2b34.0401010d.0d010301.020c0100</r2:AUID></r2:EssenceContainers>",
        );
        let packs = [
            (0, vec![ENCRYPTED_CONTAINER, plain]),
            (5000, vec![ENCRYPTED_CONTAINER, plain_v13]),
        ];
        assert_eq!(
            run(&both, &packs),
            ["ST429-6:2006:4/PlaintextContainerLabelListed"]
        );
        let found =
            check_encrypted_header(&both, &packs, Path::new("/e.mxf"), St429_6Edition::V2006);
        let detail = found[0].detail.clone().unwrap_or_default();
        assert!(
            detail.contains("the Preface EssenceContainers, the partition pack at byte 0, the partition pack at byte 5000"),
            "{detail}"
        );
        // Only in a partition pack.
        assert_eq!(
            run(&header(CONTEXT), &[(0, vec![ENCRYPTED_CONTAINER, plain])]),
            ["ST429-6:2006:4/PlaintextContainerLabelListed"]
        );
        // The plaintext label in place of the encrypted one, in a partition
        // pack and in the Preface: the replacement is missing, which
        // EncryptedContainerLabelMissing alone reports.
        assert_eq!(
            run(&header(CONTEXT), &[(0, vec![plain])]),
            ["ST429-6:2006:4/EncryptedContainerLabelMissing"]
        );
        let replaced = header(CONTEXT).replace(
            "<r2:EssenceContainers><r2:AUID>urn:smpte:ul:060e2b34.04010107.0d010301.020b0100</r2:AUID>",
            "<r2:EssenceContainers><r2:AUID>urn:smpte:ul:060e2b34.04010107.0d010301.020c0100</r2:AUID>",
        );
        assert_ne!(replaced, header(CONTEXT));
        assert_eq!(
            run(&replaced, &[(0, vec![plain])]),
            ["ST429-6:2006:4/EncryptedContainerLabelMissing"]
        );
        // The multiple-wrappings label is no plaintext label.
        let multi = parse_ul_bytes("urn:smpte:ul:060e2b34.04010103.0d010301.027f0100").unwrap();
        assert!(run(&header(CONTEXT), &[(0, vec![ENCRYPTED_CONTAINER, multi])]).is_empty());
        // The File Descriptor names another container than the context.
        let other = header(CONTEXT).replacen(
            "<r2:ContainerFormat>urn:smpte:ul:060e2b34.04010107.0d010301.020c0100",
            "<r2:ContainerFormat>urn:smpte:ul:060e2b34.04010107.0d010301.020c0600",
            1,
        );
        assert_eq!(
            run(&other, &[(0, PACKS.to_vec())]),
            ["ST429-6:2006:4/FileDescriptorContainerNotSource"]
        );
        let found = check_encrypted_header(
            &other,
            &[(0, PACKS.to_vec())],
            Path::new("/e.mxf"),
            St429_6Edition::V2006,
        );
        assert_eq!(
            found[0].message,
            "The File Descriptor and the Cryptographic Context name different plaintext containers."
        );
        let detail = found[0].detail.clone().unwrap_or_default();
        assert!(detail.contains("§4") && detail.contains("§6.4"), "{detail}");
        // A Key ID of 4 bytes, which RegXML writes as hex.
        let short =
            header(CONTEXT).replace("urn:uuid:02020202-0202-0202-0202-020202020202", "01020304");
        assert_eq!(
            run(&short, &[(0, PACKS.to_vec())]),
            ["ST429-6:2006:6.7/CryptographicKeyIdNotUuid"]
        );
    }

    fn header(context: &str) -> String {
        format!(
            "<r1:Preface><r2:EssenceContainers>\
             <r2:AUID>urn:smpte:ul:060e2b34.04010107.0d010301.020b0100</r2:AUID>\
             </r2:EssenceContainers><r2:DescriptiveSchemes>\
             <r2:AUID>urn:smpte:ul:060e2b34.04010107.0d010401.02010100</r2:AUID>\
             </r2:DescriptiveSchemes>\
             <r1:RGBADescriptor><r2:ContainerFormat>urn:smpte:ul:060e2b34.04010107.0d010301.020c0100</r2:ContainerFormat></r1:RGBADescriptor>\
             {context}</r1:Preface>"
        )
    }

    const PACKS: [[u8; 16]; 1] = [ENCRYPTED_CONTAINER];

    fn codes(issues: Vec<ValidationIssue>) -> Vec<String> {
        issues.into_iter().map(|i| i.code).collect()
    }

    fn triplet_codes(t: &[EncryptedTriplet]) -> Vec<String> {
        codes(check_encrypted_triplets(
            &header(CONTEXT),
            t,
            Path::new("/e.mxf"),
            St429_6Edition::V2006,
        ))
    }

    #[test]
    fn st429_6_a_conforming_encrypted_header_passes() {
        let found = check_encrypted_header(
            &header(CONTEXT),
            &[(0, PACKS.to_vec()), (0, vec![])],
            Path::new("/e.mxf"),
            St429_6Edition::V2006,
        );
        assert!(found.is_empty(), "{found:#?}");
        assert!(triplet_codes(&good()).is_empty());
    }

    #[test]
    fn st429_6_header_labels_and_context_are_checked() {
        let plain = "urn:smpte:ul:060e2b34.04010107.0d010301.020c0100";
        // The DM Segment and framework are there; the context is not.
        let xml = header(DM_WITHOUT_CONTEXT)
            .replace(
                "060e2b34.04010107.0d010301.020b0100",
                "060e2b34.04010107.0d010301.020c0100",
            )
            .replace(
                "060e2b34.04010107.0d010401.02010100",
                "060e2b34.04010101.0d010401.01010100",
            )
            .replace(plain, "urn:smpte:ul:060e2b34.04010107.0d010301.020b0100");
        let plain_pack = [parse_ul_bytes(plain).unwrap()];
        let found = codes(check_encrypted_header(
            &xml,
            &[(0, plain_pack.to_vec())],
            Path::new("/e.mxf"),
            St429_6Edition::V2006,
        ));
        assert_eq!(
            found,
            [
                "ST429-6:2006:4/EncryptedContainerLabelMissing",
                "ST429-6:2006:4/FileDescriptorContainerEncrypted",
                "ST429-6:2006:5/CryptographicFrameworkLabelMissing",
                "ST429-6:2006:5/CryptographicContextMissing",
            ]
        );
    }

    const DM_WITHOUT_CONTEXT: &str = "<r1:DescriptiveMarker><r2:DMFramework>\
        <r1:CryptographicFramework/></r2:DMFramework></r1:DescriptiveMarker>";

    /// No DM Segment or framework in the converted header metadata: the
    /// chain may not have been converted, so the context is reported as
    /// not checked, not as missing.
    #[test]
    fn st429_6_context_without_dm_structure_is_not_fully_validated() {
        let found = check_encrypted_header(
            &header(""),
            &[(0, PACKS.to_vec())],
            Path::new("/e.mxf"),
            St429_6Edition::V2006,
        );
        assert_eq!(
            codes(found.clone()),
            ["IMFERNO:Mxf/EncryptionNotFullyValidated"]
        );
        assert!(found[0].detail.as_deref().unwrap_or("").contains("§5"));
        // Each element of the chain alone counts as DM structure.
        for dm in [
            "<r1:DescriptiveMarker/>",
            "<r1:DMSegment></r1:DMSegment>",
            "<CryptographicFramework x=\"1\">",
        ] {
            assert_eq!(
                codes(check_encrypted_header(
                    &header(dm),
                    &[(0, PACKS.to_vec())],
                    Path::new("/e.mxf"),
                    St429_6Edition::V2006,
                )),
                ["ST429-6:2006:5/CryptographicContextMissing"],
                "{dm}"
            );
        }
        // A longer name that merely contains one is not DM structure.
        assert!(!has_element(
            "<r1:DescriptiveMarkerX/>",
            "DescriptiveMarker"
        ));
        assert!(!has_element("</r1:DMSegment>", "DMSegment"));
        // A name in a text value is not an element.
        assert!(!has_element(
            "<r1:Name>a DMSegment b</r1:Name>",
            "DMSegment"
        ));
        assert!(!has_element("<r1:XDMSegment/>", "DMSegment"));
    }

    /// A value that repeats a DM element name is read in linear time.
    #[test]
    fn has_element_is_linear() {
        use crate::test_timing::assert_linear;
        assert_linear(
            "has_element",
            20_000,
            |n| format!("<r1:Name>{}</r1:Name>", "x DMSegment ".repeat(n)),
            |x| has_element(x, "DMSegment"),
        );
    }

    #[test]
    fn st429_6_algorithms_of_tables_7_and_8_are_checked() {
        let none = CONTEXT
            .replace("02090201.01000000", "02090201.02000000")
            .replace(
                "060e2b34.04010107.02090202.01000000",
                "00000000.00000000.00000000.00000000",
            );
        let found = codes(check_encrypted_header(
            &header(&none),
            &[(0, PACKS.to_vec())],
            Path::new("/e.mxf"),
            St429_6Edition::V2006,
        ));
        assert_eq!(found, ["ST429-6:2006:6.5/CipherAlgorithmNotListed"]);
        let no_mic = CONTEXT.replace(
            "<r2:MICAlgorithm>urn:smpte:ul:060e2b34.04010107.02090202.01000000</r2:MICAlgorithm>",
            "",
        );
        let found = codes(check_encrypted_header(
            &header(&no_mic),
            &[(0, PACKS.to_vec())],
            Path::new("/e.mxf"),
            St429_6Edition::V2006,
        ));
        assert_eq!(found, ["ST429-6:2006:6.6/MicAlgorithmNotListed"]);
    }

    #[test]
    fn st429_6_context_links_are_checked() {
        // The InstanceID is accepted as the link too (§7.3).
        let mut by_instance = good();
        for t in &mut by_instance {
            t.context_link = [3; 16];
        }
        assert!(triplet_codes(&by_instance).is_empty());
        let mut unknown = good();
        for t in &mut unknown {
            t.context_link = [9; 16];
        }
        assert_eq!(
            triplet_codes(&unknown),
            ["ST429-6:2006:7.3/ContextLinkUnknown"]
        );
        let mut mixed = good();
        mixed[2].context_link = [3; 16];
        assert_eq!(
            triplet_codes(&mixed),
            ["ST429-6:2006:8.1/TripletContextsDiffer"]
        );
    }

    #[test]
    fn st429_6_plaintext_offset_and_source_key_are_checked() {
        let mut t = good();
        t[1].plaintext_offset = 101;
        assert_eq!(
            triplet_codes(&t),
            ["ST429-6:2006:7.4/PlaintextOffsetBeyondSourceLength"]
        );
        let mut t = good();
        t[0].source_key = [
            0x06, 0x0e, 0x2b, 0x34, 0x02, 0x04, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x7e,
            0x01, 0x00,
        ];
        assert_eq!(
            triplet_codes(&t),
            ["ST429-6:2006:7.5/SourceKeyNotEssenceElement"]
        );
    }

    /// §7.7: 32 bytes, the value and 1 to 16 bytes of padding.
    #[test]
    fn st429_6_encrypted_source_value_length_is_checked() {
        assert_eq!(esv_len(100, 0), Some(144));
        assert_eq!(esv_len(96, 0), Some(144));
        // Plaintext Offset = Source Length: one padding block.
        assert_eq!(esv_len(1000, 1000), Some(1048));
        assert_eq!(esv_len(10, 11), None);
        let mut t = good();
        t[2].source_value_len = 128;
        assert_eq!(
            triplet_codes(&t),
            ["ST429-6:2006:7.7/EncryptedSourceValueLength"]
        );
        // The frame integrity layout without the padding block.
        let mut t = good();
        for x in &mut t {
            x.plaintext_offset = 100;
            x.source_value_len = 132;
        }
        assert_eq!(
            triplet_codes(&t),
            ["ST429-6:2006:7.7/EncryptedSourceValueLength"]
        );
        for x in &mut t {
            x.source_value_len = 148;
        }
        assert!(triplet_codes(&t).is_empty());
    }

    #[test]
    fn st429_6_integrity_items_are_checked() {
        // No MIC, Track File ID or Sequence Number: zero-length items.
        let mut none = good();
        for t in &mut none {
            (t.mic_len, t.track_file_id_len, t.sequence_number_len) = (Some(0), Some(0), Some(0));
            (t.mic, t.track_file_id, t.sequence_number, t.mic_at) = (None, None, None, None);
        }
        assert!(triplet_codes(&none).is_empty());
        let mut short = good();
        short[3].mic_len = None;
        assert_eq!(
            triplet_codes(&short),
            ["ST429-6:2006:7.8/TripletOptionalItems"]
        );
        let mut half = good();
        half[0].track_file_id_len = Some(0);
        half[0].track_file_id = None;
        assert_eq!(
            triplet_codes(&half),
            ["ST429-6:2006:7.8/TripletOptionalItems"]
        );
        let mut ids = good();
        ids[1].track_file_id = Some([4; 16]);
        assert_eq!(
            triplet_codes(&ids),
            ["ST429-6:2006:7.8/TrackFileIdNotConstant"]
        );
    }

    #[test]
    fn st429_6_sequence_numbers_are_checked() {
        let mut gap = good();
        gap[2].sequence_number = Some(7);
        gap[3].sequence_number = Some(8);
        assert_eq!(
            triplet_codes(&gap),
            ["ST429-6:2006:7.9/SequenceNumberNotIncrementing"]
        );
        let mut zero = good();
        for (i, t) in zero.iter_mut().enumerate() {
            t.sequence_number = Some(i as u64);
        }
        assert_eq!(
            triplet_codes(&zero),
            ["ST429-6:2006:7.9/SequenceNumberFirstNotOne"]
        );
    }

    /// FIPS 186-2 G is the SHA-1 compression of one zero-padded block:
    /// for a full 64-byte block of the SHA-1 padding of "abc" it gives the
    /// SHA-1 of "abc" (FIPS 180-2 Appendix A.1).
    #[test]
    fn g_is_the_sha1_compression_function() {
        let mut block = [0u8; 64];
        block[..3].copy_from_slice(b"abc");
        block[3] = 0x80;
        block[63] = 24;
        assert_eq!(hex(&g(&block)), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    /// HMAC-SHA1 against RFC 2202 test case 2.
    #[test]
    fn hmac_sha1_matches_rfc_2202() {
        let mut m = HmacSha1::new(b"Jefe");
        m.update(b"what do ya want ");
        m.update(b"for nothing?");
        assert_eq!(
            hex(&m.finalize()),
            "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79"
        );
    }

    /// A frame integrity triplet (no cipher, Plaintext Offset = Source
    /// Length) whose MIC is made with `key`, in a buffer at offset 0.
    fn signed_triplet(key: &[u8]) -> (Vec<u8>, EncryptedTriplet) {
        let mut v = Vec::new();
        // Encrypted Source Value: IV, Check Value, the plaintext and a
        // padding block (§7.7).
        let plain = b"frame data of the plaintext element";
        v.extend_from_slice(&[0u8; 32]);
        v.extend_from_slice(plain);
        v.extend_from_slice(&[16u8; 16]);
        let value_len = v.len() as u64;
        assert_eq!(
            esv_len(plain.len() as u64, plain.len() as u64),
            Some(value_len)
        );
        v.push(0x83);
        v.extend_from_slice(&16u32.to_be_bytes()[1..]);
        v.extend_from_slice(&[2; 16]);
        v.push(0x83);
        v.extend_from_slice(&8u32.to_be_bytes()[1..]);
        v.extend_from_slice(&1u64.to_be_bytes());
        v.push(0x83);
        v.extend_from_slice(&20u32.to_be_bytes()[1..]);
        let mic_at = v.len() as u64;
        let mut m = HmacSha1::new(key);
        m.update(&v);
        let mic = m.finalize();
        v.extend_from_slice(&mic);
        let t = EncryptedTriplet {
            source_value_at: 0,
            source_value_len: value_len,
            mic_len: Some(20),
            mic_at: Some(mic_at),
            mic: Some(mic),
            ..Default::default()
        };
        (v, t)
    }

    #[test]
    fn frame_integrity_mics_are_verified_with_the_fixed_key() {
        let keys = mic_keys(&FRAME_INTEGRITY_CIPHER_KEY);
        assert_eq!(keys.len(), 6);
        // The common reading of §7.10 passes; each other reading is a
        // Warning, not an Error.
        for (i, key) in keys.iter().enumerate() {
            let (bytes, t) = signed_triplet(key);
            let mut r = std::io::Cursor::new(bytes);
            for ed in [St2067_2Edition::V2016, St2067_2Edition::V2020] {
                let found = codes(check_frame_integrity_key(
                    &mut r,
                    &[t],
                    Path::new("/v.mxf"),
                    ed,
                ));
                if i == 0 {
                    assert!(found.is_empty(), "{found:?}");
                } else {
                    assert_eq!(found, ["ST429-6:2006:7.10/MicKeyDerivation"]);
                }
            }
        }
        let other = mic_keys(&[0x11; 16]);
        let (bytes, t) = signed_triplet(&other[0]);
        let mut r = std::io::Cursor::new(bytes);
        for (ed, code) in [
            (
                St2067_2Edition::V2016,
                "ST2067-2:2016:5.2.4/FrameIntegrityCipherKey",
            ),
            (
                St2067_2Edition::V2020,
                "ST2067-2:2020:5.2.4/FrameIntegrityCipherKey",
            ),
        ] {
            assert_eq!(
                codes(check_frame_integrity_key(
                    &mut r,
                    &[t],
                    Path::new("/v.mxf"),
                    ed
                )),
                [code]
            );
        }
        assert!(check_frame_integrity_key(
            &mut r,
            &[t],
            Path::new("/v.mxf"),
            St2067_2Edition::V2013
        )
        .is_empty());
    }

    /// The MIC key of the frame integrity Cipher Key under the reading
    /// b = 128 bits and the first 128 bits of x1, computed independently.
    #[test]
    fn the_frame_integrity_mic_key_is_derived_as_fips_186_2_gives_it() {
        let keys = mic_keys(&FRAME_INTEGRITY_CIPHER_KEY);
        // Computed with a separate implementation of the SHA-1
        // compression function.
        assert_eq!(hex(&keys[2]), "4582d256b6ed2453492900a276bef050");
    }

    /// The common reading, first: b = 160 bits with the Cipher Key in the
    /// high bits of XKEY and the first 128 bits of x1, as the common
    /// reference implementation computes it.
    #[test]
    fn the_frame_integrity_mic_key_with_the_key_in_the_high_bits() {
        let keys = mic_keys(&FRAME_INTEGRITY_CIPHER_KEY);
        assert_eq!(hex(&keys[0]), "3af751fb6dc34e303c8dcfbe70e73308");
    }

    /// ST 429-6 §4: the Encrypted Essence Container label in the Preface,
    /// a File Descriptor or a partition pack says the essence is
    /// encrypted; a plaintext file says nothing of the kind.
    #[test]
    fn the_encrypted_container_label_says_the_essence_is_encrypted() {
        let plain = header("").replace("0d010301.020b0100", "0d010301.020c0100");
        assert!(!labels_encrypted_essence(&plain, &[]));
        assert!(!labels_encrypted_essence(
            &plain,
            &[(0, vec![[0u8; 16]]), (100, vec![])]
        ));
        assert!(labels_encrypted_essence(&header(""), &[]));
        assert!(labels_encrypted_essence(&plain, &[(0, PACKS.to_vec())]));
        let descriptor = plain.replace(
            "<r2:ContainerFormat>urn:smpte:ul:060e2b34.04010107.0d010301.020c0100",
            "<r2:ContainerFormat>urn:smpte:ul:060e2b34.04010107.0d010301.020b0100",
        );
        assert!(labels_encrypted_essence(&descriptor, &[]));
    }

    /// The plaintext of encrypted triplets is readable without the key
    /// when no cipher is named or every Plaintext Offset equals its Source
    /// Length; not when the cipher hides any byte, nor when a Plaintext
    /// Offset is past its Source Length (§7.4: not a value to trust).
    #[test]
    fn plaintext_is_readable_only_when_no_byte_is_enciphered() {
        let aes = header(CONTEXT);
        assert!(!plaintext_readable(&aes, &good()));
        assert!(!plaintext_readable(&aes, &[]));
        let offset = |o: u64| -> Vec<EncryptedTriplet> {
            good()
                .into_iter()
                .map(|t| EncryptedTriplet {
                    plaintext_offset: o,
                    ..t
                })
                .collect()
        };
        assert!(plaintext_readable(&aes, &offset(100)));
        assert!(!plaintext_readable(&aes, &offset(101)));
        let mut mixed = offset(100);
        mixed[2].plaintext_offset = 50;
        assert!(!plaintext_readable(&aes, &mixed));
        let no_cipher = header(&CONTEXT.replace(
            "060e2b34.04010107.02090201.01000000",
            "00000000.00000000.00000000.00000000",
        ));
        assert!(plaintext_readable(&no_cipher, &good()));
        assert!(plaintext_readable(&no_cipher, &[]));
    }
}
