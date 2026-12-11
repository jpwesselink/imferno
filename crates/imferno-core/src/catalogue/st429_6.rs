//! Rule table: SMPTE ST 429-6 (D-Cinema Packaging — MXF Track File Essence
//! Encryption), the encryption of IMF Track Files.
//!
//! ST 2067-2:2016 and 2020 reference ST 429-6:2006 (§5.2.4: Image Track
//! Files may conform to it to let the integrity of each frame be checked).
//! ST 2067-2:2013 references no edition of ST 429-6, so these rules are not
//! applied to Track Files checked against it.
//!
//! What the files show without the cryptographic key is checked: the
//! essence container labels (§4), the Cryptographic Framework label and the
//! Cryptographic Context in the header metadata (§5, §6), and the items of
//! the first encrypted triplets of the essence (§7, §8.1). Not checked: the
//! structure of the Cryptographic Framework DM Track (§8.2), the index
//! tables of encrypted essence (§8.3), the padding bytes and the Check
//! Value (encrypted, so readable only with the key), and that the IV is
//! random. The length of the padding is checked (§7.7).
//! Every row checked against the text of the 2006 edition.

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::{May, Shall, Should};
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::{Category, Severity};

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 429-6 (MXF Track File Essence Encryption) imferno knows.
    pub enum St429_6Edition for Spec::St429_6 {
        V2006 => "2006",
    }
}

type E = St429_6Edition;

/// The scope note every row ends with.
macro_rules! scope {
    () => {
        " Applied to the Track Files of a package checked against ST 2067-2:2016 or 2020, which reference this standard's 2006 edition, when they hold encrypted triplets."
    };
}

/// The triplets that are read.
macro_rules! first {
    () => {
        " Read from the first 8 encrypted triplets of the essence partitions."
    };
}

/// The Preface or a partition pack of a Track File with encrypted triplets does not list the Encrypted Essence Container label (§4).
pub static EncryptedContainerLabelMissing: Rule<E> = Rule {
    name: "EncryptedContainerLabelMissing",
    category: Category::Security,
    description: "A Track File holds encrypted triplets, but its Preface or a partition pack does not list the Encrypted Essence Container label 060e2b34.04010107.0d010301.020b0100 (§4).",
    example: Some("Preface EssenceContainers: only the plaintext JPEG 2000 label"),
    editions: &[checked(E::V2006, "4", Shall).interpret(
        concat!(
            "§4: the Essence Container Label of a track with Encrypted Triplets shall be replaced by the Encrypted Essence Container Label, in the Preface set and in the Partition Pack. Checked in the Preface EssenceContainers and in every partition pack whose Essence Containers batch is not empty. Byte 8 (registry version) is not compared.",
            scope!()
        ),
        None,
    )],
};

/// The File Descriptor of a Track File with encrypted triplets names the Encrypted Essence Container label (§4).
pub static FileDescriptorContainerEncrypted: Rule<E> = Rule {
    name: "FileDescriptorContainerEncrypted",
    category: Category::Security,
    description: "The File Descriptor of an encrypted Track File names the Encrypted Essence Container label, where it shall keep the label of the plaintext essence (§4).",
    example: Some("<ContainerFormat>urn:smpte:ul:060e2b34.04010107.0d010301.020b0100</ContainerFormat>"),
    editions: &[checked(E::V2006, "4", Shall).interpret(
        concat!(
            "§4: the Essence Container Label in the File Descriptor shall remain unchanged to identify the underlying plaintext essence. Checked on the ContainerFormat of every File Descriptor.",
            scope!()
        ),
        None,
    )],
};

/// The Preface or a partition pack of a Track File with encrypted triplets still lists the plaintext essence container label (§4).
pub static PlaintextContainerLabelListed: Rule<E> = Rule {
    name: "PlaintextContainerLabelListed",
    category: Category::Security,
    description: "A Track File holds encrypted triplets, but its Preface or a partition pack still lists the essence container label of the plaintext essence, which §4 replaces there by the Encrypted Essence Container label.",
    example: Some("Preface EssenceContainers: 060e2b34.04010107.0d010301.020b0100 and 060e2b34.0401010d.0d010301.020c0600  <!-- the plaintext JPEG 2000 label is still there -->"),
    editions: &[checked(E::V2006, "4", Shall).interpret(
        concat!(
            "§4 replaces the label of a track with encrypted triplets by the Encrypted Essence Container label in the Preface and in the partition packs. The plaintext label is the Source Essence Container Label of a Cryptographic Context, and the label the File Descriptor names (which §4 leaves unchanged); either one still listed next to the Encrypted Essence Container label, in the Preface EssenceContainers or in the Essence Containers batch of a partition pack, is reported, with at most five places named. A batch that lists the plaintext label in place of the encrypted one is EncryptedContainerLabelMissing alone: the replacement was not made. Byte 8 (registry version) is not compared. A file that also holds a plaintext track of the same essence container would list that label rightly; an IMF Track File holds one essence track.",
            scope!()
        ),
        None,
    )],
};

/// The File Descriptor of a Track File with encrypted triplets names another label than the plaintext essence's (§4).
pub static FileDescriptorContainerNotSource: Rule<E> = Rule {
    name: "FileDescriptorContainerNotSource",
    category: Category::Security,
    description: "The File Descriptor of an encrypted Track File and its Cryptographic Context name different plaintext essence containers: §4 keeps the plaintext label in the File Descriptor and the context's Source Essence Container Label item carries the original label, so one of the two is wrong.",
    example: Some("<ContainerFormat>…0d010301.020c0100</ContainerFormat>  <!-- the Cryptographic Context names …0d010301.020c0600 -->"),
    editions: &[checked(E::V2006, "4", Shall).interpret(
        concat!(
            "§4 keeps the File Descriptor's label unchanged, the label of the plaintext essence, and §6.4 has the Cryptographic Context carry that original label as its Source Essence Container Label. Each File Descriptor's ContainerFormat is compared with the Source Essence Container Labels of the file's Cryptographic Contexts, byte 8 (registry version) aside; one that matches none is reported. A File Descriptor that names the encrypted label is FileDescriptorContainerEncrypted instead, and a file without a Cryptographic Context is not compared.",
            scope!()
        ),
        None,
    )],
};

/// The Cryptographic Key ID of a Cryptographic Context is not a UUID (§6.7).
pub static CryptographicKeyIdNotUuid: Rule<E> = Rule {
    name: "CryptographicKeyIdNotUuid",
    category: Category::Security,
    description: "The Cryptographic Key ID of a Cryptographic Context is shorter than the 16 bytes of a UUID, which §6.7 makes its encoding.",
    example: Some("CryptographicKeyID: 4 bytes 01020304"),
    editions: &[checked(E::V2006, "6.7", Shall).interpret(
        concat!(
            "Read from the header metadata as converted to RegXML, which writes a 16-byte value as a UUID and a shorter one as hex: a shorter value is reported. A value longer than 16 bytes is cut to its first 16 by that conversion and is not seen. A Cryptographic Context without the item is not reported here.",
            scope!()
        ),
        None,
    )],
};

/// The Preface of a Track File with encrypted triplets does not list the Cryptographic Framework label among its DM schemes (§5).
pub static CryptographicFrameworkLabelMissing: Rule<E> = Rule {
    name: "CryptographicFrameworkLabelMissing",
    category: Category::Security,
    description: "An encrypted Track File's Preface does not list the Cryptographic Framework label 060e2b34.04010107.0d010401.02010100 among its DM schemes (§5).",
    example: Some("Preface DescriptiveSchemes: empty"),
    editions: &[checked(E::V2006, "5", Shall).interpret(
        concat!(
            "§5: the Cryptographic Framework Label of Table 2 shall be included in the Preface set as the identifier of the Cryptographic DM Scheme. Checked in the Preface DescriptiveSchemes. Byte 8 (registry version) is not compared.",
            scope!()
        ),
        None,
    )],
};

/// A Track File with encrypted triplets carries no Cryptographic Context (§5).
pub static CryptographicContextMissing: Rule<E> = Rule {
    name: "CryptographicContextMissing",
    category: Category::Security,
    description: "A Track File holds encrypted triplets but its header metadata carries no Cryptographic Context (§5).",
    example: Some("Encrypted triplets in the essence; no CryptographicContext set in the header metadata"),
    editions: &[checked(E::V2006, "5", Shall).interpret(
        concat!(
            "§5: the Cryptographic Context shall be carried in encrypted Track Files as an MXF Descriptive Metadata Framework. Checked as a CryptographicContext set anywhere in the header metadata; the DM Track that holds it (§8.2) is not checked. Reported only when the header metadata shows a DM Segment (DescriptiveMarker) or a Cryptographic Framework, so that the absence is in the file; when it shows neither, the chain may not have been converted and IMFERNO:Mxf/EncryptionNotFullyValidated is reported instead.",
            scope!()
        ),
        None,
    )],
};

/// The Cipher Algorithm of a Cryptographic Context is not one of Table 7 (§6.5).
pub static CipherAlgorithmNotListed: Rule<E> = Rule {
    name: "CipherAlgorithmNotListed",
    category: Category::Security,
    description: "A Cryptographic Context names a cipher algorithm other than 'no cipher' or AES-CBC with a 128-bit key (§6.5 Table 7).",
    example: Some("<CipherAlgorithm>urn:smpte:ul:060e2b34.04010107.02090201.02000000</CipherAlgorithm>"),
    editions: &[checked(E::V2006, "6.5", Shall).interpret(
        concat!(
            "§6.5: the Cipher Algorithm ID shall contain one of the values of Table 7: all zero (no cipher) or 060e2b34.04010107.02090201.01000000 (AES-CBC, 128-bit key). An absent item is reported too (Table 5: required). Byte 8 (registry version) is not compared.",
            scope!()
        ),
        None,
    )],
};

/// The MIC Algorithm of a Cryptographic Context is not one of Table 8 (§6.6).
pub static MicAlgorithmNotListed: Rule<E> = Rule {
    name: "MicAlgorithmNotListed",
    category: Category::Security,
    description: "A Cryptographic Context names a MIC algorithm other than 'no MIC' or HMAC-SHA1 with a 128-bit key (§6.6 Table 8).",
    example: Some("<MICAlgorithm>urn:smpte:ul:060e2b34.04010107.02090202.02000000</MICAlgorithm>"),
    editions: &[checked(E::V2006, "6.6", Shall).interpret(
        concat!(
            "§6.6: the MIC Algorithm ID shall contain one of the values of Table 8: all zero (no MIC) or 060e2b34.04010107.02090202.01000000 (HMAC-SHA1, 128-bit key). An absent item is reported too (Table 5: required). Byte 8 (registry version) is not compared.",
            scope!()
        ),
        None,
    )],
};

/// An encrypted triplet links to no Cryptographic Context of the file (§7.3).
pub static ContextLinkUnknown: Rule<E> = Rule {
    name: "ContextLinkUnknown",
    category: Category::Security,
    description: "An encrypted triplet's Cryptographic Context Link names no Cryptographic Context of the Track File (§7.3).",
    example: Some("Cryptographic Context Link 7f…; the only context has Context ID 12… and InstanceID 34…"),
    editions: &[checked(E::V2006, "7.3", May)
        .severity(Severity::Warning)
        .reason("§7.3 states, with no shall, that the Cryptographic Context Link contains the InstanceID of the target Cryptographic Context; with Table 9 marking the item Req, a link that names no context of the file is reported as a Warning, not an Error.")
        .interpret(
        concat!(
            "A Warning: §7.3 has no shall here. It says descriptively that the item contains a UUID, which is the InstanceID of the target Cryptographic Context, and Table 9 marks the item Req; that the link names a context of the file rests on that text. §6.3, Table 5 and Figure 2 say triplets refer to the Context ID instead. Both are accepted; a link that is neither is reported. Only when the header metadata carries a Cryptographic Context.",
            first!(),
            scope!()
        ),
        None,
    )],
};

/// The encrypted triplets of a Track File refer to different Cryptographic Contexts (§8.1).
pub static TripletContextsDiffer: Rule<E> = Rule {
    name: "TripletContextsDiffer",
    category: Category::Security,
    description: "The encrypted triplets of one Track File refer to different Cryptographic Contexts; one key, and so one context, shall be used for an essence track (§8.1).",
    example: Some("triplet 1 links to context 12…, triplet 2 to context 56…"),
    editions: &[checked(E::V2006, "8.1", Shall).interpret(
        concat!(
            "§8.1: all Encrypted Triplets of an encrypted track shall refer to the same Cryptographic Context. IMF Track Files carry one essence track, so the triplets of the file are compared.",
            first!(),
            scope!()
        ),
        None,
    )],
};

/// The Plaintext Offset of an encrypted triplet exceeds its Source Length (§7.4).
pub static PlaintextOffsetBeyondSourceLength: Rule<E> = Rule {
    name: "PlaintextOffsetBeyondSourceLength",
    category: Category::Security,
    description:
        "An encrypted triplet's Plaintext Offset is greater than its Source Length (§7.4).",
    example: Some("Plaintext Offset 4096, Source Length 1024"),
    editions: &[checked(E::V2006, "7.4", Shall).interpret(
        concat!(
            "§7.4: the Plaintext Offset value shall be less than or equal to the Source Length.",
            first!(),
            scope!()
        ),
        None,
    )],
};

/// The Encrypted Source Value of an encrypted triplet does not have the length §7.7 gives it.
pub static EncryptedSourceValueLength: Rule<E> = Rule {
    name: "EncryptedSourceValueLength",
    category: Category::Security,
    description: "An encrypted triplet's Encrypted Source Value is not 32 + Plaintext Offset + (Source Length - Plaintext Offset + Padding Length) bytes long, with 1 to 16 bytes of padding (§7.7).",
    example: Some("Plaintext Offset = Source Length = 1000, Encrypted Source Value 1032 bytes (no padding block)"),
    editions: &[checked(E::V2006, "7.7", Shall).interpret(
        concat!(
            "§7.7 and Figure 3: the Encrypted Source Value holds the 16-byte IV, the 16-byte Check Value, the source value (its first Plaintext Offset bytes in the clear) and the padding. The padding is at least one byte, brings the encrypted part to a multiple of 16 bytes and is set as the 16-byte block mode of IETF RFC 2898 (1 to 16 bytes). So the length is 32 + Plaintext Offset + the smallest multiple of 16 greater than Source Length - Plaintext Offset. With Plaintext Offset equal to Source Length (frame integrity, ST 2067-2 §5.2.4) that is one 16-byte padding block. Not checked when the Plaintext Offset exceeds the Source Length (§7.4).",
            first!(),
            scope!()
        ),
        None,
    )],
};

/// The Source Key of an encrypted triplet is not the key of an essence element of the plaintext Generic Container (§7.5).
pub static SourceKeyNotEssenceElement: Rule<E> = Rule {
    name: "SourceKeyNotEssenceElement",
    category: Category::Security,
    description: "An encrypted triplet's Source Key is not the key of an essence element of the Generic Container the File Descriptor names (§7.5).",
    example: Some("Source Key 060e2b34.02040101.0d010301.027e0100 (the key of an encrypted triplet)"),
    editions: &[checked(E::V2006, "7.5", May)
        .severity(Severity::Warning)
        .reason("§7.5 states, with no shall, that the Source Key contains the unmodified Key of the source plaintext triplet; with Table 9 marking the item Req, a Source Key that is not an essence element key is reported as a Warning, not an Error.")
        .interpret(
        concat!(
            "A Warning: §7.5 has no shall here. It says descriptively that the Source Key contains the unmodified Key of the source plaintext triplet, and Table 9 marks the item Req; the check rests on that text. §7.5: the Source Key contains the unmodified key of the source plaintext triplet, whose essence container the File Descriptor names (§4). When that container is an MXF Generic Container (label bytes 9 to 12 0d010301), the Source Key is checked to be the key of a Generic Container essence element (bytes 1 to 5 060e2b3401, bytes 9 to 12 0d010301). Which element of the container it is, is not checked.",
            first!(),
            scope!()
        ),
        None,
    )],
};

/// An encrypted triplet lacks one of its last items, or carries the Track File ID and Sequence Number without a MIC or the other way round (§7.8).
pub static TripletOptionalItems: Rule<E> = Rule {
    name: "TripletOptionalItems",
    category: Category::Security,
    description: "An encrypted triplet ends before its Track File ID, Sequence Number or MIC item, carries a MIC without the Track File ID and Sequence Number or those without a MIC, or one of them has the wrong length (§7.8).",
    example: Some("a triplet whose value ends after the Encrypted Source Value"),
    editions: &[checked(E::V2006, "7.8", Shall).interpret(
        concat!(
            "§7: all items of the pack are required; an optional item that has no value has length zero. §7.8 and §7.9: the Track File ID and the Sequence Number are present if and only if the MIC is; §7.10: if the MIC is present, both shall be too. Table 9: the Track File ID is a 16-byte UUID, the Sequence Number an 8-byte UInt64, the MIC 20 bytes.",
            first!(),
            scope!()
        ),
        None,
    )],
};

/// The encrypted triplets of a Track File carry different Track File IDs (§7.8).
pub static TrackFileIdNotConstant: Rule<E> = Rule {
    name: "TrackFileIdNotConstant",
    category: Category::Security,
    description: "The encrypted triplets of one Track File carry different Track File IDs (§7.8).",
    example: Some("triplet 1: Track File ID 9a…; triplet 2: Track File ID 3c…"),
    editions: &[checked(E::V2006, "7.8", Shall).interpret(
        concat!(
            "§7.8: the Track File ID shall have the same value for all Encrypted Triplets of a Track File. Compared among the triplets that carry one.",
            first!(),
            scope!()
        ),
        None,
    )],
};

/// The Sequence Numbers of successive encrypted triplets do not increase by one (§7.9).
pub static SequenceNumberNotIncrementing: Rule<E> = Rule {
    name: "SequenceNumberNotIncrementing",
    category: Category::Security,
    description: "The Sequence Numbers of successive encrypted triplets of a Track File do not increase by one (§7.9).",
    example: Some("Sequence Numbers 1, 2, 4"),
    editions: &[checked(E::V2006, "7.9", Shall).interpret(
        concat!(
            "§7.9: the Sequence Number increments by one for each successive Encrypted Triplet of an essence track. Compared between successive triplets that both carry one.",
            first!(),
            scope!()
        ),
        None,
    )],
};

/// The first encrypted triplet of a Track File does not have Sequence Number 1 (§7.9).
pub static SequenceNumberFirstNotOne: Rule<E> = Rule {
    name: "SequenceNumberFirstNotOne",
    category: Category::Security,
    description: "The first encrypted triplet of a Track File does not have Sequence Number 1 (§7.9, should).",
    example: Some("first triplet: Sequence Number 0"),
    editions: &[checked(E::V2006, "7.9", Should).interpret(
        concat!(
            "§7.9: the Sequence Number of the first Encrypted Triplet of an essence track should be 1. Checked on the first triplet of the essence when it carries one.",
            scope!()
        ),
        None,
    )],
};

/// The MIC of a frame integrity Track File verifies only with a MIC key derived another way than the common reading of §7.10.
pub static MicKeyDerivation: Rule<E> = Rule {
    name: "MicKeyDerivation",
    category: Category::Security,
    description: "The frame integrity codes (MICs) of a Track File verify only with a key derived from the Cipher Key in another way than the common one: FIPS 186-2 with a 160-bit seed key that holds the 128-bit Cipher Key in its high bits, and the first 128 bits of x1. The text of §7.10 can be read either way, so other players may not check these frames.",
    example: Some("MICs made with the first 128 bits of x1 from the 128-bit Cipher Key taken as a 128-bit seed key"),
    editions: &[checked(E::V2006, "7.10", Shall)
        .severity(Severity::Warning)
        .reason("§7.10 says the MIC key shall equal x1 of FIPS 186-2 Appendix 3.1 with the 128-bit Cipher Key as the seed key XKEY, but not how a 128-bit key becomes the b-bit XKEY (FIPS 186-2 requires b of at least 160) nor whether HMAC-SHA1 with a 128-bit key takes all of x1 or its first 128 bits. A MIC made under another of those readings is reported as a Warning, not an Error.")
        .interpret(
        concat!(
            "A Warning: §7.10 is ambiguous about how the 128-bit Cipher Key makes the seed key and how much of x1 keys the HMAC. The common reading, that of the widely used reference implementation, is b = 160 with the Cipher Key in the high bits of XKEY (followed by four zero bytes) and the first 16 bytes of x1. Six readings are tried: b = 128, b = 160 with the key in the high bits and b = 160 with it in the low bits, each with x1 whole or cut to 16 bytes. When the MICs verify only under a reading other than the common one, this is reported; when they verify under none, ST 2067-2 FrameIntegrityCipherKey is reported instead. Checked only on frame integrity Image Track Files (ST 2067-2 §5.2.4), whose Cipher Key is published; other encrypted Track Files cannot be checked without their key.",
            first!(),
            scope!()
        ),
        None,
    )],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &EncryptedContainerLabelMissing,
    &FileDescriptorContainerEncrypted,
    &PlaintextContainerLabelListed,
    &FileDescriptorContainerNotSource,
    &CryptographicKeyIdNotUuid,
    &CryptographicFrameworkLabelMissing,
    &CryptographicContextMissing,
    &CipherAlgorithmNotListed,
    &MicAlgorithmNotListed,
    &ContextLinkUnknown,
    &TripletContextsDiffer,
    &PlaintextOffsetBeyondSourceLength,
    &EncryptedSourceValueLength,
    &SourceKeyNotEssenceElement,
    &TripletOptionalItems,
    &TrackFileIdNotConstant,
    &SequenceNumberNotIncrementing,
    &SequenceNumberFirstNotOne,
    &MicKeyDerivation,
];
