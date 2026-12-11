//! Requirements of SMPTE ST 429-6:2006 (MXF Track File Essence
//! Encryption).
//!
//! The 2006 edition is the one ST 2067-2:2016 and :2020 cite (§5.2.4,
//! frame integrity); ST 2067-2:2013 cites none directly. ST 429-5 (2009
//! and 2017, Timed Text Track File), which ST 2067-2 cites, cites the 2006
//! edition too, so every path leads to 2006. No standard imferno checks
//! cites Amendment 1:2018 or the 2023 edition, so those are not listed. The rules apply to the Track Files of a package checked against
//! ST 2067-2:2016 or :2020 that hold encrypted triplets.
//!
//! Without the cipher key imferno reads what the files show in the clear:
//! the labels, the Cryptographic Context, and the items of the first 8
//! encrypted triplets. Only frame integrity Track Files (ST 2067-2 §5.2.4)
//! publish their key; their MICs are verified.

use super::ReqStrength::{Shall, ShallNot, Should};
use super::READERS;
use super::{c, na, nc, part, Entry, Uncounted};

/// The triplets read.
const FIRST8: &str =
    "checked on the first 8 encrypted triplets of the essence; the triplets after them are not read";
/// The Cryptographic Framework DM Track.
const DM_TRACK: &str = "the DM Track that carries the Cryptographic Framework is not checked";
/// What needs the cipher key.
const KEY: &str = "needs the triplets decrypted: only frame integrity Track Files (ST 2067-2 §5.2.4) publish their key, and imferno does not decrypt their Check Value or padding; other Track Files need a key that is not delivered";
/// What the MIC check covers.
const MIC: &str = "verified on frame integrity Image Track Files, whose key ST 2067-2 §5.2.4 publishes, for the first 8 encrypted triplets; the MICs of other Track Files need a key that is not delivered";
/// The dynamic local tags.
const LOCAL_TAGS: &str = "the local tags the Primer Pack gives these items are not checked";

pub(crate) static ENTRIES: &[Entry] = &[
    // 4 Encrypted Essence Container
    part(&["4"], Shall, "A track with encrypted triplets has its essence container label replaced by the Encrypted Essence Container label", "checked that the encrypted label is listed and that the plaintext label (the context's Source Essence Container Label, or the File Descriptor's label) is no longer listed next to it, byte 8 not compared; a partition pack with an empty batch is skipped, and without a Cryptographic Context or a plaintext File Descriptor label the plaintext label is not known", &["EncryptedContainerLabelMissing", "PlaintextContainerLabelListed"]),
    part(&["4"], Shall, "The replacement is made both in the Preface and in the partition packs", "checked that the encrypted label is listed in the Preface and in each partition pack whose Essence Containers batch is not empty, and that none of them lists the plaintext label next to the encrypted one; byte 8 (the version) is not compared, a partition pack with an empty batch is skipped", &["EncryptedContainerLabelMissing", "PlaintextContainerLabelListed"]),
    part(&["4"], Shall, "The File Descriptor keeps the label of the plaintext essence", "checked that no File Descriptor names the encrypted label, and that the label it names is the Source Essence Container Label (§6.4) of a Cryptographic Context of the file (byte 8 not compared); without a Cryptographic Context nothing says what the plaintext label is", &["FileDescriptorContainerEncrypted", "FileDescriptorContainerNotSource"]),
    // 5 Cryptographic Framework
    part(&["5"], Shall, "Encrypted Track Files carry the Cryptographic Context as an MXF descriptive metadata framework", "a Cryptographic Context set anywhere in the header metadata is accepted, and its absence is reported only when the header metadata shows a DM Segment or a Cryptographic Framework; that the context hangs from a framework on a DM Track is not checked", &["CryptographicContextMissing"]),
    c(&["5"], Shall, "The Preface lists the Cryptographic Framework label as a DM scheme", &["CryptographicFrameworkLabelMissing"]),
    nc(&["5"], Shall, "The Cryptographic Framework items other than InstanceID and GenerationUID have dynamically allocated local tags", LOCAL_TAGS),
    // 6 Cryptographic Context
    nc(&["6"], Shall, "The Cryptographic Context items other than InstanceID and GenerationUID have dynamically allocated local tags", LOCAL_TAGS),
    c(&["6.5"], Shall, "Cipher Algorithm is one of the values of Table 7", &["CipherAlgorithmNotListed"]),
    nc(&["6.5"], Shall, "The all-zero Cipher Algorithm marks triplets that need no cipher", "not compared with the triplets: with no cipher their Check Value would read as Table 11 in the clear"),
    c(&["6.6"], Shall, "MIC Algorithm is one of the values of Table 8", &["MicAlgorithmNotListed"]),
    nc(&["6.6"], Shall, "The all-zero MIC Algorithm marks triplets that need no MIC", "not compared with the MIC items of the triplets"),
    part(&["6.7"], Shall, "Cryptographic Key ID is encoded as a UUID", "a value shorter than 16 bytes is reported; one longer than 16 bytes is cut to 16 by the RegXML conversion the item is read from and is not seen", &["CryptographicKeyIdNotUuid"]),
    // 7 Encrypted Triplet
    nc(&["7.4"], Shall, "Plaintext Offset is the offset in the source value at which encryption starts", KEY),
    part(&["7.4"], Shall, "Plaintext Offset is at most Source Length", FIRST8, &["PlaintextOffsetBeyondSourceLength"]),
    na(&["7.4"], Shall, "Implementations handle any legal Plaintext Offset", READERS),
    na(&["7.6"], Shall, "Source Length and Length together give the padding the encryption added", READERS),
    part(&["7.7"], Shall, "The padding bytes follow the 16-byte block mode of IETF RFC 2898 B.2.4", "the length the padding gives the Encrypted Source Value (1 to 16 bytes, up to a multiple of 16) is checked on the first 8 encrypted triplets; the padding bytes are encrypted and not read", &["EncryptedSourceValueLength"]),
    nc(&["7.7"], Shall, "Encryption uses the algorithm and key that the triplet's Cryptographic Context names", KEY),
    nc(&["7.7"], Shall, "The Check Value is the 16 bytes of Table 11", KEY),
    nc(&["7.7"], Should, "The IV is chosen at random for each triplet", "randomness cannot be shown, but an IV repeated among the triplets would show it was not; the IVs are not compared"),
    nc(&["7.7"], ShallNot, "The IV does not follow an easily predicted sequence", "IVs that repeat or count up from triplet to triplet would show it; the IVs are not compared"),
    part(&["7.8"], Shall, "Track File ID is present if and only if the MIC is", FIRST8, &["TripletOptionalItems"]),
    part(&["7.8"], Shall, "Track File ID is the same in every encrypted triplet of the Track File", FIRST8, &["TrackFileIdNotConstant"]),
    part(&["7.8"], Shall, "Without a Track File ID its item has length zero", FIRST8, &["TripletOptionalItems"]),
    part(&["7.9"], Shall, "Sequence Number goes up by one from each triplet of the track to the next", FIRST8, &["SequenceNumberNotIncrementing"]),
    c(&["7.9"], Should, "The first triplet of the track has Sequence Number 1", &["SequenceNumberFirstNotOne"]),
    part(&["7.9"], Shall, "Without a Sequence Number its item has length zero", FIRST8, &["TripletOptionalItems"]),
    part(&["7.10"], Shall, "With a MIC, the Track File ID and Sequence Number are present too", FIRST8, &["TripletOptionalItems"]),
    part(&["7.10"], Shall, "The MIC is computed over every byte from the start of the Encrypted Source Value to the MIC item", MIC, &["ST2067-2/FrameIntegrityCipherKey"]),
    part(&["7.10"], Shall, "The length fields of Track File ID, Sequence Number and MIC are part of what the MIC covers", MIC, &["ST2067-2/FrameIntegrityCipherKey"]),
    part(&["7.10"], Shall, "The MIC key is x1 of FIPS 186-2 Appendix 3.1, with the cipher key as seed key, XSEED zero and G from Appendix 3.3", "verified on frame integrity Image Track Files for the first 8 encrypted triplets, under the common reading and five others of how the 128-bit key seeds the generator; other Track Files need a key that is not delivered", &["MicKeyDerivation", "ST2067-2/FrameIntegrityCipherKey"]),
    part(&["7.10"], Shall, "The mod q of step 3.c is left out when deriving the MIC key", MIC, &["MicKeyDerivation", "ST2067-2/FrameIntegrityCipherKey"]),
    part(&["7.10"], Shall, "x0 is discarded when deriving the MIC key", MIC, &["MicKeyDerivation", "ST2067-2/FrameIntegrityCipherKey"]),
    part(&["7.10"], Shall, "Without a MIC its item has length zero", FIRST8, &["TripletOptionalItems"]),
    // 8 Encrypted Track File Constraints
    nc(&["8"], Shall, "Apart from the encryption, an encrypted Track File follows the plaintext Track File specification, ST 429-3", "ST 429-3 (D-Cinema Track File) is not in imferno; IMF Track Files are checked against ST 2067-5 instead"),
    part(&["8.1"], Shall, "One key, and so one Cryptographic Context, encrypts an essence track", FIRST8, &["TripletContextsDiffer"]),
    part(&["8.1"], Shall, "All encrypted triplets of a track refer to the same Cryptographic Context", FIRST8, &["TripletContextsDiffer"]),
    nc(&["8.2"], Shall, "The Cryptographic Framework DM Track is a Static DM Track", DM_TRACK),
    nc(&["8.2"], Shall, "Each such DM Track has a DM Sequence of one DM Segment that strongly references a Cryptographic Framework", DM_TRACK),
    nc(&["8.2"], Shall, "The DM Track is linked to the essence track by the TrackIDs of its DM Segment", DM_TRACK),
    nc(&["8.2"], Shall, "TrackIDs is given when tracks are encrypted with separate Cryptographic Contexts", DM_TRACK),
    nc(&["8.3"], Shall, "Each index table entry points to an encrypted triplet that wraps one frame", "the index tables of encrypted essence are not compared with the triplets"),
    // 9 Reference Decryption Processing Model
    na(&["9.2.1"], Shall, "The cryptographic filter leaves every other KLV triplet unchanged", READERS),
    na(&["9.2.1"], Shall, "The filter drops the DM Tracks with a Cryptographic Framework and their header metadata", READERS),
    na(&["9.2.1"], Shall, "The filter drops the index tables of an encrypted essence container", READERS),
    na(&["9.2.1"], Shall, "The filter puts back the original essence container label from the Cryptographic Context", READERS),
    na(&["9.2.1"], Shall, "Each encrypted triplet is decrypted as Figure 5 shows", READERS),
    na(&["9.2.1"], Shall, "The filter passes each encrypted triplet on unchanged", READERS),
    na(&["9.2.1"], Shall, "The filter also outputs the Cryptographic Key ID of the triplet's context", READERS),
    na(&["9.2.1"], Shall, "A context link that resolves to no context returns an error", READERS),
    na(&["9.2.2"], Shall, "With a MIC, the MIC key derivation module prepares the key for the integrity module", READERS),
    na(&["9.2.2"], Shall, "The MIC key is derived from the cipher key as 7.10 says", READERS),
    na(&["9.2.3"], Shall, "The integrity module uses HMAC-SHA1", READERS),
    na(&["9.2.3"], Shall, "The integrity module outputs the triplet it was given", READERS),
    na(&["9.2.3"], Shall, "A triplet that is not encrypted or has no MIC is not processed further", READERS),
    na(&["9.2.3"], Shall, "HMAC-SHA1 is computed with the input key over the bytes from the Encrypted Source Value to the MIC", READERS),
    na(&["9.2.3"], Shall, "A MIC that differs returns an error", READERS),
    na(&["9.2.4"], Shall, "The decryption module uses AES-128 in CBC mode", READERS),
    na(&["9.2.4"], Shall, "A triplet that is not encrypted is output as it came, with no other processing", READERS),
    na(&["9.2.4"], Shall, "The output key is the Source Key", READERS),
    na(&["9.2.4"], Shall, "The output length is the Source Length", READERS),
    na(&["9.2.4"], Shall, "With Plaintext Offset equal to the length, the first 32 bytes are skipped and the rest copied, nothing more", READERS),
    na(&["9.2.4"], Shall, "The first 16 bytes of the Encrypted Source Value are the CBC IV", READERS),
    na(&["9.2.4"], Shall, "The next 16 bytes are decrypted with AES-128 CBC", READERS),
    na(&["9.2.4"], Shall, "That block equals the Check Value, or an error is returned and no triplet output", READERS),
    na(&["9.2.4"], Shall, "The next Plaintext Offset bytes are copied to the output as plaintext", READERS),
    na(&["9.2.4"], Shall, "A Plaintext Offset larger than the output length returns an error and no triplet", READERS),
    na(&["9.2.4"], Shall, "A remaining length that is not a multiple of 16 returns an error and no triplet", READERS),
    na(&["9.2.4"], Shall, "The later 16-byte groups are decrypted with AES-128 CBC and the key", READERS),
    na(&["9.2.4"], Shall, "The first length minus Plaintext Offset bytes decrypted go to the output value", READERS),
    na(&["9.2.4"], Shall, "Too few cipher blocks for that returns an error and no triplet", READERS),
    na(&["9.2.5"], Shall, "The index table generator passes plaintext triplets on unchanged while noting their positions", READERS),
];

pub(crate) static UNCOUNTED: &[Uncounted] = &[
    Uncounted {
        rule: "ContextLinkUnknown",
        why: "§7.3 says without a shall that the Cryptographic Context Link holds the InstanceID of its context; the rule is a warning",
    },
    Uncounted {
        rule: "SourceKeyNotEssenceElement",
        why: "§7.5 says without a shall that the Source Key is the key of the plaintext triplet; the rule is a warning",
    },
];
