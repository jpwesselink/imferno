//! Encrypted Track Files (ST 429-6:2006) and frame integrity Image Track
//! Files (ST 2067-2:2016/2020 §5.2.4): each essence element wrapped in an
//! Encrypted Triplet, with the Cryptographic Framework and Context as
//! descriptive metadata of the top-level File Package (a static DM track,
//! its Sequence, a DM Segment, the framework and the context).
//!
//! TEST VALUES ONLY. In [`Mode::Aes`] the essence is encrypted with
//! AES-128-CBC under a key derived from the seed ([`content_key`]), which
//! anyone can derive: it protects nothing and must never encrypt anything
//! real. [`Mode::Integrity`] uses the fixed Cipher Key and Key ID of
//! §5.2.4, which the standard publishes.
//!
//! The MIC (§7.10) is HMAC-SHA1 with the MIC key derived from the Cipher
//! Key by FIPS 186-2 Appendix 3.1 (x1, XSEED 0, no "mod q"). ST 429-6
//! leaves open how a 128-bit key becomes the seed-key XKEY and whether the
//! 160-bit x1 or its first 128 bits key the HMAC; the builder takes the
//! common reading, that of the widely used reference implementation
//! (asdcplib): b = 160 with the 16-byte Cipher Key in the high bits of
//! XKEY, and the first 16 bytes of x1 (see `mxf::encryption::mic_keys` in
//! imferno-core for the readings imferno accepts).

use sha1::Sha1;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::klv::{val, LocalSet, Ul};
use crate::mxf::TrackFileModel;
use crate::register::register;

/// ST 2067-2 §5.2.4: the Cipher Key of frame integrity Image Track Files.
pub const FRAME_INTEGRITY_CIPHER_KEY: [u8; 16] = [
    0xcd, 0xea, 0x9b, 0x5a, 0x9b, 0xf0, 0x0a, 0x0d, 0x56, 0x4d, 0xd5, 0xff, 0x0c, 0x19, 0x75, 0x7d,
];
/// ST 2067-2 §5.2.4: the Cryptographic Key ID of frame integrity files.
pub const FRAME_INTEGRITY_KEY_ID: Uuid = uuid::uuid!("42b5ea14-233d-415c-b7d8-8b2dbd95ad39");

/// ST 429-6 Table 10: the Encrypted Triplet key.
pub const TRIPLET_KEY: Ul = Ul([
    0x06, 0x0e, 0x2b, 0x34, 0x02, 0x04, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x7e, 0x01, 0x00,
]);
/// ST 429-6 Table 7: AES-128 in CBC mode.
pub const AES_CBC: Ul = Ul([
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x07, 0x02, 0x09, 0x02, 0x01, 0x01, 0x00, 0x00, 0x00,
]);
/// ST 429-6 Table 8 (and ST 2067-2 §5.2.4): HMAC-SHA1 with a 128-bit key.
pub const HMAC_SHA1: Ul = Ul([
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x07, 0x02, 0x09, 0x02, 0x02, 0x01, 0x00, 0x00, 0x00,
]);
/// ST 429-6 Table 11: the Check Value, "CHUK" four times.
const CHECK_VALUE: [u8; 16] = *b"CHUKCHUKCHUKCHUK";

/// How the essence is wrapped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// ST 429-6: AES-128-CBC with a TEST key from the seed, HMAC-SHA1 MIC.
    Aes,
    /// ST 2067-2 §5.2.4: no cipher, plaintext (Plaintext Offset = Source
    /// Length), HMAC-SHA1 MIC under the fixed key.
    Integrity,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Mode> {
        match s {
            "aes" => Some(Mode::Aes),
            "integrity" => Some(Mode::Integrity),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Mode::Aes => "aes",
            Mode::Integrity => "integrity",
        }
    }
}

/// What the Context Link of a triplet names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    /// The Context ID of the Cryptographic Context.
    ContextId,
    /// Its InstanceID (ST 429-6 §7.3 names this one, Figure 2 the other).
    InstanceId,
    /// A UUID no context of the file has.
    Unknown,
}

/// Changes to the triplets, for recipe mutations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TripletEdits {
    /// The Plaintext Offset of every triplet.
    pub plaintext_offset: Option<u64>,
    /// The Source Key of every triplet.
    pub source_key: Option<Ul>,
    /// Per triplet (from 0): its Context Link.
    pub links: Vec<(usize, Link)>,
    /// Per triplet: its Track File ID.
    pub track_file_ids: Vec<(usize, Uuid)>,
    /// Per triplet: its Sequence Number.
    pub sequence_numbers: Vec<(usize, u64)>,
    /// No Track File ID, Sequence Number and MIC (each item empty).
    pub no_integrity_items: bool,
    /// The MIC item this many bytes long (its first bytes) instead of 20.
    pub mic_len: Option<usize>,
    /// The MIC made with another key.
    pub other_mic_key: bool,
    /// The MIC key derived with b = 128 (the 16-byte Cipher Key as XKEY)
    /// instead of the common b = 160 reading.
    pub b128_mic_key: bool,
    /// No padding after the source value (frame integrity mode only).
    pub no_padding: bool,
}

/// The TEST content key of `seed` for [`Mode::Aes`].
pub fn content_key(seed: u64) -> [u8; 16] {
    let d = Sha256::digest(format!("{seed}/test-only-content-key").as_bytes());
    let mut k = [0u8; 16];
    k.copy_from_slice(&d[..16]);
    k
}

/// The Cryptographic Key ID of `seed`'s TEST content key.
pub fn content_key_id(seed: u64) -> Uuid {
    crate::derived_uuid(seed, "test-only-content-key-id")
}

/// The Cryptographic Key ID of a Track File encrypted in `mode`.
pub fn key_id(seed: u64, mode: Mode) -> Uuid {
    match mode {
        Mode::Aes => content_key_id(seed),
        Mode::Integrity => FRAME_INTEGRITY_KEY_ID,
    }
}

/// The Cryptographic Key ID of a Track File whose essence is encrypted.
pub fn key_id_of(model: &TrackFileModel) -> Option<Uuid> {
    model.key_id
}

// ─── AES-128 (FIPS 197), encryption only ────────────────────────────────────

const SBOX: [u8; 256] = {
    // Built from the multiplicative inverse in GF(2^8) and the affine map.
    let mut s = [0u8; 256];
    let mut p: u8 = 1;
    let mut q: u8 = 1;
    loop {
        // p ← p · 3, q ← q / 3.
        p = p ^ (p << 1) ^ (if p & 0x80 != 0 { 0x1b } else { 0 });
        q ^= q << 1;
        q ^= q << 2;
        q ^= q << 4;
        if q & 0x80 != 0 {
            q ^= 0x09;
        }
        let x = q ^ q.rotate_left(1) ^ q.rotate_left(2) ^ q.rotate_left(3) ^ q.rotate_left(4);
        s[p as usize] = x ^ 0x63;
        if p == 1 {
            break;
        }
    }
    s[0] = 0x63;
    s
};

fn xtime(b: u8) -> u8 {
    (b << 1) ^ if b & 0x80 != 0 { 0x1b } else { 0 }
}

/// The 11 round keys of AES-128.
fn expand(key: &[u8; 16]) -> [[u8; 16]; 11] {
    let mut w = [[0u8; 4]; 44];
    for i in 0..4 {
        w[i].copy_from_slice(&key[4 * i..4 * i + 4]);
    }
    let mut rcon = 1u8;
    for i in 4..44 {
        let mut t = w[i - 1];
        if i % 4 == 0 {
            t = [
                SBOX[t[1] as usize] ^ rcon,
                SBOX[t[2] as usize],
                SBOX[t[3] as usize],
                SBOX[t[0] as usize],
            ];
            rcon = xtime(rcon);
        }
        for j in 0..4 {
            w[i][j] = w[i - 4][j] ^ t[j];
        }
    }
    let mut out = [[0u8; 16]; 11];
    for (r, k) in out.iter_mut().enumerate() {
        for c in 0..4 {
            k[4 * c..4 * c + 4].copy_from_slice(&w[4 * r + c]);
        }
    }
    out
}

fn encrypt_block(keys: &[[u8; 16]; 11], block: &mut [u8; 16]) {
    let add = |b: &mut [u8; 16], k: &[u8; 16]| b.iter_mut().zip(k).for_each(|(x, y)| *x ^= y);
    add(block, &keys[0]);
    for (round, key) in keys.iter().enumerate().skip(1) {
        // SubBytes and ShiftRows (column-major state).
        let s = *block;
        for c in 0..4 {
            for r in 0..4 {
                block[4 * c + r] = SBOX[s[4 * ((c + r) % 4) + r] as usize];
            }
        }
        if round < 10 {
            for c in 0..4 {
                let a = [
                    block[4 * c],
                    block[4 * c + 1],
                    block[4 * c + 2],
                    block[4 * c + 3],
                ];
                let all = a[0] ^ a[1] ^ a[2] ^ a[3];
                for r in 0..4 {
                    block[4 * c + r] = a[r] ^ all ^ xtime(a[r] ^ a[(r + 1) % 4]);
                }
            }
        }
        add(block, key);
    }
}

/// AES-128-CBC of `data` (a multiple of 16 bytes) under `key` and `iv`.
fn cbc(key: &[u8; 16], iv: &[u8; 16], data: &[u8]) -> Vec<u8> {
    let keys = expand(key);
    let mut prev = *iv;
    let mut out = Vec::with_capacity(data.len());
    for chunk in data.chunks(16) {
        let mut b = [0u8; 16];
        b.copy_from_slice(chunk);
        b.iter_mut().zip(&prev).for_each(|(x, y)| *x ^= y);
        encrypt_block(&keys, &mut b);
        out.extend_from_slice(&b);
        prev = b;
    }
    out
}

// ─── MIC ────────────────────────────────────────────────────────────────────

/// G(t, c) of FIPS 186-2 Appendix 3.3: the SHA-1 compression function on
/// `c` padded with zeros to one block, from the SHA-1 initial value.
fn g(c: &[u8]) -> [u8; 20] {
    let mut block = [0u8; 64];
    block[..c.len()].copy_from_slice(c);
    let mut state = [
        0x6745_2301u32,
        0xefcd_ab89,
        0x98ba_dcfe,
        0x1032_5476,
        0xc3d2_e1f0,
    ];
    sha1::block_api::compress(&mut state, &[block]);
    let mut out = [0u8; 20];
    for (o, w) in out.chunks_mut(4).zip(state) {
        o.copy_from_slice(&w.to_be_bytes());
    }
    out
}

/// x1 of FIPS 186-2 Appendix 3.1 with the seed-key `xkey` (b = 8 × its
/// length, big-endian), XSEED 0 and no "mod q": x0 = G(XKEY),
/// XKEY = (1 + XKEY + x0) mod 2^b, x1 = G(XKEY).
fn fips186_x1(xkey: &[u8]) -> [u8; 20] {
    let x0 = g(xkey);
    let mut k = xkey.to_vec();
    let mut carry = 1u16;
    for i in 0..k.len() {
        let at = k.len() - 1 - i;
        let sum = u16::from(k[at]) + u16::from(x0[19 - i]) + carry;
        k[at] = sum as u8;
        carry = sum >> 8;
    }
    g(&k)
}

/// The MIC key of `cipher_key`: the first 16 bytes of x1 of FIPS 186-2
/// Appendix 3.1 with b = 160, the key in the high bits of XKEY (followed
/// by four zero bytes), XSEED 0, no "mod q".
pub fn mic_key(cipher_key: &[u8; 16]) -> [u8; 16] {
    let mut xkey = [0u8; 20];
    xkey[..16].copy_from_slice(cipher_key);
    let mut out = [0u8; 16];
    out.copy_from_slice(&fips186_x1(&xkey)[..16]);
    out
}

/// The MIC key of `cipher_key` under the reading b = 128: the key itself
/// as XKEY, the first 16 bytes of x1. Only for the test case of a MIC
/// that verifies under another reading of §7.10 than the common one.
pub fn mic_key_b128(cipher_key: &[u8; 16]) -> [u8; 16] {
    let mut out = [0u8; 16];
    out.copy_from_slice(&fips186_x1(cipher_key)[..16]);
    out
}

fn hmac_sha1(key: &[u8], data: &[u8]) -> [u8; 20] {
    let mut k = [0u8; 64];
    k[..key.len()].copy_from_slice(key);
    let mut inner = Sha1::new();
    inner.update(k.map(|b| b ^ 0x36));
    inner.update(data);
    let mut outer = Sha1::new();
    outer.update(k.map(|b| b ^ 0x5c));
    outer.update(inner.finalize());
    let mut out = [0u8; 20];
    out.copy_from_slice(&outer.finalize());
    out
}

// ─── The triplets and the header metadata ───────────────────────────────────

/// An item of the triplet pack: a 4-byte BER length and the value.
fn item(out: &mut Vec<u8>, value: &[u8]) {
    out.push(0x83);
    out.extend_from_slice(&(value.len() as u32).to_be_bytes()[1..]);
    out.extend_from_slice(value);
}

/// The ids of the crypto sets of a Track File.
struct Ids {
    context: Uuid,
    context_id: Uuid,
    framework: Uuid,
    marker: Uuid,
    sequence: Uuid,
    track: Uuid,
}

fn ids(seed: u64, file: Uuid) -> Ids {
    let u = |l: &str| crate::derived_uuid(seed, &format!("{file}/crypto/{l}"));
    Ids {
        context: u("context"),
        context_id: u("context-id"),
        framework: u("framework"),
        marker: u("dm-segment"),
        sequence: u("dm-sequence"),
        track: u("dm-track"),
    }
}

/// Wrap the frames of `model` (the Track File `file`, of `seed`) in
/// Encrypted Triplets in `mode`, with `edits`, and add the Cryptographic
/// Framework and Context.
pub fn encrypt(
    model: &mut TrackFileModel,
    seed: u64,
    file: Uuid,
    mode: Mode,
    edits: &TripletEdits,
) {
    let reg = register();
    let e = |s: &str| reg.element(s);
    let ids = ids(seed, file);
    let plaintext_container = model.essence_containers[0];
    let encrypted_container = reg.label("MXFGCFrameWrappedEncryptedData");
    let source_key = edits.source_key.unwrap_or(model.essence.key);
    let (cipher_key, cipher) = match mode {
        Mode::Aes => (content_key(seed), AES_CBC),
        Mode::Integrity => (FRAME_INTEGRITY_CIPHER_KEY, Ul([0; 16])),
    };
    let mic_key = if edits.other_mic_key {
        mic_key(&content_key(seed ^ 0x5eed))
    } else if edits.b128_mic_key {
        mic_key_b128(&cipher_key)
    } else {
        mic_key(&cipher_key)
    };

    let mut triplets = Vec::new();
    for (i, v) in model.essence.elements.iter().enumerate() {
        let len = v.len() as u64;
        let iv: [u8; 16] = crate::derived_uuid(seed, &format!("{file}/crypto/iv/{i}")).into_bytes();
        let (offset, esv) = match mode {
            Mode::Aes => {
                // Plaintext Offset 0: the Check Value, the whole value and
                // its PKCS #5 padding (RFC 2898 B.2.4), encrypted.
                let mut plain = CHECK_VALUE.to_vec();
                plain.extend_from_slice(v);
                let pad = 16 - (v.len() % 16);
                plain.extend(std::iter::repeat_n(pad as u8, pad));
                let mut esv = iv.to_vec();
                esv.extend(cbc(&cipher_key, &iv, &plain));
                (0, esv)
            }
            Mode::Integrity => {
                // No cipher, Plaintext Offset = Source Length: IV and
                // Check Value, the value as it is, and the padding (ST 429-6
                // §7.7: 1 to 16 bytes as RFC 2898 sets them, bringing the
                // part after the Plaintext Offset to a multiple of 16; a
                // whole block after an empty one). Sized from the offset
                // written, so a changed offset breaks no other rule.
                let offset = edits.plaintext_offset.unwrap_or(len).min(len);
                let pad = 16 - ((len - offset) % 16) as usize;
                let mut esv = iv.to_vec();
                esv.extend_from_slice(&CHECK_VALUE);
                esv.extend_from_slice(v);
                if !edits.no_padding {
                    esv.extend(std::iter::repeat_n(pad as u8, pad));
                }
                (len, esv)
            }
        };
        let link = match edits.links.iter().rev().find(|(k, _)| *k == i) {
            Some((_, Link::InstanceId)) => ids.context,
            Some((_, Link::Unknown)) => crate::derived_uuid(seed, "crypto/no-such-context"),
            _ => ids.context_id,
        };
        let pick = |list: &[(usize, Uuid)], default: Uuid| {
            list.iter()
                .rev()
                .find(|(k, _)| *k == i)
                .map_or(default, |(_, x)| *x)
        };
        let mut t = Vec::new();
        item(&mut t, link.as_bytes());
        item(
            &mut t,
            &edits.plaintext_offset.unwrap_or(offset).to_be_bytes(),
        );
        item(&mut t, &source_key.0);
        item(&mut t, &len.to_be_bytes());
        item(&mut t, &esv);
        let esv_at = t.len() - esv.len();
        if edits.no_integrity_items {
            for _ in 0..3 {
                item(&mut t, &[]);
            }
        } else {
            item(&mut t, pick(&edits.track_file_ids, file).as_bytes());
            let seq = edits
                .sequence_numbers
                .iter()
                .rev()
                .find(|(k, _)| *k == i)
                .map_or(i as u64 + 1, |(_, n)| *n);
            item(&mut t, &seq.to_be_bytes());
            // The MIC covers the Encrypted Source Value up to the MIC
            // item's value, its length field included.
            let mic_len = edits.mic_len.unwrap_or(20);
            let mut covered = t[esv_at..].to_vec();
            covered.push(0x83);
            covered.extend_from_slice(&(mic_len as u32).to_be_bytes()[1..]);
            let mic = hmac_sha1(&mic_key, &covered);
            item(&mut t, &mic[..mic_len.min(20)]);
        }
        triplets.push(t);
    }
    model.essence.key = TRIPLET_KEY;
    model.key_id = Some(key_id(seed, mode));
    model.essence.elements = triplets;
    model.essence_containers = vec![encrypted_container];
    // A batch of the header partition pack of its own: the Encrypted
    // Essence Container label in place of the plaintext one, any other
    // label it lists kept.
    if let Some(header) = &mut model.header_essence_containers {
        for ul in header.iter_mut().filter(|u| **u == plaintext_container) {
            *ul = encrypted_container;
        }
    }

    // The header metadata: Preface labels, and the DM track of the File
    // Package with the framework and context.
    let generation = model.header_metadata[0]
        .get(&e("LinkedGenerationID"))
        .map(<[u8]>::to_vec);
    let with_generation = |mut s: LocalSet| {
        if let Some(g) = &generation {
            s.set(e("LinkedGenerationID"), g.clone());
        }
        s
    };
    let preface = model.set_mut("Preface").expect("a Preface");
    preface.set(
        e("EssenceContainers"),
        val::ul_batch(&[encrypted_container]),
    );
    // Added to the schemes the Preface lists (a DM track of another scheme
    // keeps its label).
    let schemes = val::ul_batch_with(
        preface.get(&e("DescriptiveSchemes")),
        reg.label("MXFCryptographicFrameworkLabel"),
    );
    preface.set(e("DescriptiveSchemes"), schemes);
    let package = model
        .header_metadata
        .iter_mut()
        .find(|s| s.key == reg.set_key("SourcePackage"))
        .expect("a File Package");
    let mut tracks: Vec<Uuid> = package
        .get(&e("PackageTracks"))
        .map(|b| {
            b[8..]
                .chunks(16)
                .map(|c| Uuid::from_slice(c).expect("16 bytes"))
                .collect()
        })
        .unwrap_or_default();
    tracks.push(ids.track);
    package.set(e("PackageTracks"), val::uuid_batch(&tracks));

    let dm = val::ul(reg.label("DescriptiveMetadataTrack"));
    let essence_track_id = val::batch(&[val::u32(2)], 4);
    let new_sets = [
        LocalSet::new(reg.set_key("StaticTrack"))
            .with(e("InstanceID"), val::uuid(ids.track))
            .with(e("TrackID"), val::u32(3))
            .with(e("TrackName"), val::utf16("Cryptographic Framework"))
            .with(e("TrackSegment"), val::uuid(ids.sequence)),
        LocalSet::new(reg.set_key("Sequence"))
            .with(e("InstanceID"), val::uuid(ids.sequence))
            .with(e("ComponentDataDefinition"), dm.clone())
            .with(e("ComponentObjects"), val::uuid_batch(&[ids.marker])),
        LocalSet::new(reg.set_key("DescriptiveMarker"))
            .with(e("InstanceID"), val::uuid(ids.marker))
            .with(e("ComponentDataDefinition"), dm)
            .with(e("DescribedTrackIDs"), essence_track_id)
            .with(e("DescriptiveFrameworkObject"), val::uuid(ids.framework)),
        LocalSet::new(reg.set_key("CryptographicFramework"))
            .with(e("InstanceID"), val::uuid(ids.framework))
            .with(e("CryptographicContextObject"), val::uuid(ids.context)),
        LocalSet::new(reg.set_key("CryptographicContext"))
            .with(e("InstanceID"), val::uuid(ids.context))
            .with(e("CryptographicContextID"), val::uuid(ids.context_id))
            .with(e("SourceContainerFormat"), val::ul(plaintext_container))
            .with(e("CipherAlgorithm"), val::ul(cipher))
            .with(e("MICAlgorithm"), val::ul(HMAC_SHA1))
            .with(e("CryptographicKeyID"), val::uuid(key_id(seed, mode))),
    ];
    for s in new_sets {
        model.header_metadata.push(with_generation(s));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aes_128_of_fips_197_appendix_c1() {
        let key: [u8; 16] = std::array::from_fn(|i| i as u8);
        let mut b: [u8; 16] = std::array::from_fn(|i| (i as u8) * 0x11);
        encrypt_block(&expand(&key), &mut b);
        assert_eq!(
            b,
            [
                0x69, 0xc4, 0xe0, 0xd8, 0x6a, 0x7b, 0x04, 0x30, 0xd8, 0xcd, 0xb7, 0x80, 0x70, 0xb4,
                0xc5, 0x5a
            ]
        );
    }

    /// The MIC key of the frame integrity Cipher Key (ST 2067-2 §5.2.4),
    /// the value the validator's test and the common reference
    /// implementation compute independently.
    #[test]
    fn mic_key_of_the_frame_integrity_cipher_key() {
        let hex = |k: [u8; 16]| k.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(
            hex(mic_key(&FRAME_INTEGRITY_CIPHER_KEY)),
            "3af751fb6dc34e303c8dcfbe70e73308"
        );
        assert_eq!(
            hex(mic_key_b128(&FRAME_INTEGRITY_CIPHER_KEY)),
            "4582d256b6ed2453492900a276bef050"
        );
    }

    #[test]
    fn hmac_sha1_of_rfc_2202_case_2() {
        let mac = hmac_sha1(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(
            mac.iter().map(|b| format!("{b:02x}")).collect::<String>(),
            "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79"
        );
    }
}
