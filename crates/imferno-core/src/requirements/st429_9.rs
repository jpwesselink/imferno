//! Requirements of SMPTE ST 429-9:2014 (Asset Mapping and File
//! Segmentation).

use super::ReqStrength::{Shall, ShallNot, Should, ShouldNot};
use super::{c, na, nc, part, Entry, Uncounted};
use super::{DEF, READERS, SPECS};

const MEDIUM: &str =
    "imferno is given a package folder; the layout of the delivery medium around it is not known";

pub(crate) static ENTRIES: &[Entry] = &[
    na(
        &["4.2"],
        Shall,
        "The standard has a unique XML namespace",
        SPECS,
    ),
    c(
        &["4.2"],
        Shall,
        "The namespace is the ST 429-9 2007 AM namespace",
        &["AssetMapNamespace"],
    ),
    na(
        &["4.2"],
        Shall,
        "Implementations accept any namespace prefix",
        READERS,
    ),
    c(
        &["5"],
        ShallNot,
        "An Asset Map maps every asset of a package it maps; a package does not span Asset Maps",
        &["ST2067-2/UnresolvedUuid", "PklIdNotInAssetMap"],
    ),
    part(
        &["5"],
        Shall,
        "A Mapped File Set holds exactly one Asset Map",
        "only the folders that hold the assets the Asset Map references are searched: whether an Asset Map in another folder below belongs to this Mapped File Set or to another package, copy or system folder kept next to it is not recorded in the files",
        &["MultipleAssetMaps"],
    ),
    na(
        &["5.2"],
        Shall,
        "Without a language attribute, the language is en",
        DEF,
    ),
    na(
        &["5.3"],
        Shall,
        "Without a language attribute, the language is en",
        DEF,
    ),
    c(&["5.4"], Shall, "VolumeCount is 1", &["VolumeCountNotOne"]),
    na(
        &["5.6"],
        Shall,
        "Without a language attribute, the language is en",
        DEF,
    ),
    na(
        &["6.2"],
        Shall,
        "Without a language attribute, the language is en",
        DEF,
    ),
    c(
        &["6.3"],
        Shall,
        "PackingList is true for a Packing List asset and absent or false otherwise",
        &["PackingListFlagNotPkl", "AssetMapHasNoPackingList"],
    ),
    c(
        &["6.4"],
        Shall,
        "ChunkList holds one Chunk",
        &["ChunkCountNotOne"],
    ),
    c(
        &["7.2"],
        Shall,
        "VolumeIndex is 1 or absent",
        &["ChunkVolumeIndexNotOne"],
    ),
    c(
        &["7.3"],
        Shall,
        "Offset is 0 or absent",
        &["ChunkOffsetNotZero"],
    ),
    c(
        &["7.4"],
        Shall,
        "Length is absent or the length of the asset in bytes",
        &["ChunkLengthMismatch"],
    ),
    na(
        &["9"],
        Shall,
        "A Map Profile says how a Mapped File Set is retrieved from its media",
        SPECS,
    ),
    na(
        &["9"],
        Shall,
        "A Map Profile references this standard and follows it unless noted",
        SPECS,
    ),
    na(
        &["9.1"],
        Shall,
        "A Map Profile defines the Mapped File Set for its media",
        SPECS,
    ),
    na(
        &["9.3"],
        Should,
        "A Map Profile names an XML encoding",
        SPECS,
    ),
    na(
        &["9.4"],
        Shall,
        "A Map Profile says how Asset Maps are located",
        SPECS,
    ),
    na(
        &["11"],
        Shall,
        "The prose takes precedence over the schema",
        DEF,
    ),
    c(
        &["A.2"],
        Shall,
        "Each Path is a relative-path reference",
        &["PathNotRelative"],
    ),
    c(
        &["A.2"],
        ShallNot,
        "A Path has no query or fragment",
        &["PathNotRelative"],
    ),
    na(
        &["A.2"],
        Shall,
        "A Path is resolved against the location of the Asset Map",
        DEF,
    ),
    c(
        &["A.2"],
        Shall,
        "A resolved Path stays inside the folder of the Asset Map",
        &["IMFERNO/PathTraversal"],
    ),
    c(
        &["A.2"],
        ShouldNot,
        "Paths do not go through symbolic links",
        &["SymbolicLink"],
    ),
    c(
        &["A.2"],
        Shall,
        "Path segments use only a-z, A-Z, 0-9, dash, underscore and period",
        &["PathCharacters"],
    ),
    c(
        &["A.2"],
        ShallNot,
        "No segment and no Path is longer than 100 characters",
        &["PathTooLong"],
    ),
    c(
        &["A.2"],
        Shall,
        "A Path has at most 10 segments",
        &["PathTooManySegments"],
    ),
    c(
        &["A.2"],
        Shall,
        "A Path has the same case as the file on disk",
        &["PathCase"],
    ),
    c(
        &["A.2"],
        ShallNot,
        "No two Paths are equal ignoring case",
        &["PathDuplicate"],
    ),
    c(
        &["A.3"],
        Shall,
        "The Asset Map is UTF-8",
        &["AssetMapNotUtf8"],
    ),
    nc(
        &["A.4"],
        Shall,
        "Asset Maps are in the root folder of the file system or in top-level folders, not both",
        MEDIUM,
    ),
    part(
        &["A.4"],
        Shall,
        "The folder holding an Asset Map has a name of at most 100 characters",
        "checked on the real name of the local package folder once links are resolved (the name it was delivered under may differ), and for package files given by name under a folder (a folder dropped in the browser) by that folder's name; not for a single file given without a folder",
        &["AssetMapFolderNameTooLong"],
    ),
    c(
        &["A.4"],
        Shall,
        "The Asset Map file is named ASSETMAP.xml",
        &["AssetMapFileName"],
    ),
];

/// Rules that check what the edition states without a "shall".
pub(crate) static UNCOUNTED: &[Uncounted] = &[
    Uncounted { rule: "AssetListEmpty", why: "the Clause 11 schema requires one or more Asset elements; Clause 11 has no shall sentence on it" },
    Uncounted { rule: "AssetMapMalformedXml", why: "the Asset Map is an XML document (Clause 11 schema); no shall sentence" },
    Uncounted { rule: "VolindexMissing", why: "Clause 8 describes the Volume Index without a shall" },
    Uncounted { rule: "MalformedXml", why: "Clause 8 describes the Volume Index without a shall" },
    Uncounted { rule: "UserTextUnexpectedElement", why: SCHEMA_RULE },
    Uncounted { rule: "UserTextValueInvalid", why: SCHEMA_RULE },
    Uncounted { rule: "UserTextUnexpectedAttribute", why: SCHEMA_RULE },
    Uncounted { rule: "ChunkTypeElementMissing", why: SCHEMA_RULE },
    Uncounted { rule: "ChunkTypeUnexpectedElement", why: SCHEMA_RULE },
    Uncounted { rule: "ChunkTypeValueInvalid", why: SCHEMA_RULE },
    Uncounted { rule: "ChunkTypeUnexpectedAttribute", why: SCHEMA_RULE },
    Uncounted { rule: "AssetTypeElementMissing", why: SCHEMA_RULE },
    Uncounted { rule: "AssetTypeUnexpectedElement", why: SCHEMA_RULE },
    Uncounted { rule: "AssetTypeValueInvalid", why: SCHEMA_RULE },
    Uncounted { rule: "AssetTypeUnexpectedAttribute", why: SCHEMA_RULE },
    Uncounted { rule: "ChunkListElementMissing", why: SCHEMA_RULE },
    Uncounted { rule: "ChunkListUnexpectedElement", why: SCHEMA_RULE },
    Uncounted { rule: "ChunkListUnexpectedAttribute", why: SCHEMA_RULE },
    Uncounted { rule: "AssetMapTypeElementMissing", why: SCHEMA_RULE },
    Uncounted { rule: "AssetMapTypeUnexpectedElement", why: SCHEMA_RULE },
    Uncounted { rule: "AssetMapTypeValueInvalid", why: SCHEMA_RULE },
    Uncounted { rule: "AssetMapTypeUnexpectedAttribute", why: SCHEMA_RULE },
    Uncounted { rule: "AssetListElementMissing", why: SCHEMA_RULE },
    Uncounted { rule: "AssetListUnexpectedElement", why: SCHEMA_RULE },
    Uncounted { rule: "AssetListUnexpectedAttribute", why: SCHEMA_RULE },
    Uncounted { rule: "VolumeIndexTypeElementMissing", why: SCHEMA_RULE },
    Uncounted { rule: "VolumeIndexTypeUnexpectedElement", why: SCHEMA_RULE },
    Uncounted { rule: "VolumeIndexTypeValueInvalid", why: SCHEMA_RULE },
    Uncounted { rule: "VolumeIndexTypeUnexpectedAttribute", why: SCHEMA_RULE },
];

/// Why the named schema rules are not counted.
const SCHEMA_RULE: &str = "a named rule of the Clause 11 schema; Clause 11 has no shall sentence that makes the document conform to it (the shall sentences on single elements are listed as covered by the schema)";
