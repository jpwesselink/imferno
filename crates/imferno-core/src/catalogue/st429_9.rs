//! Rule table: SMPTE ST 429-9 (Asset Mapping and File Segmentation).
//!
//! Every row checked against the text of its edition (C1/C4).

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::{Deprecated, Shall, Should};
use crate::diagnostics::rule::{checked, AnyRule, Rule, Spec};
use crate::diagnostics::{Category, Severity};

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 429-9 (Asset Mapping and File Segmentation) imferno knows.
    pub enum St429_9Edition for Spec::St429_9 {
        V2014 => "2014",
    }
}

type E = St429_9Edition;

/// The AssetList of the Asset Map holds no Asset (the schema requires at
/// least one).
pub static AssetListEmpty: Rule<E> = Rule {
    name: "AssetListEmpty",
    category: Category::Structure,
    description:
        "The Asset Map's AssetList contains no Asset element (the §11 schema requires one or more).",
    example: Some("<AssetMap>…<AssetList></AssetList></AssetMap>"),
    editions: &[checked(E::V2014, "11", Shall)
        .severity(Severity::Critical)
        .reason("A package whose Asset Map lists no asset cannot be ingested at all.")
        .interpret("Applied under the ST 2067-2:2016/2020 delivery (§8, ST 429-9:2014); not to an ST 2067-2:2013 package, which references no edition of ST 429-9; a 2013 package with an empty AssetList is reported as ST2067-2 NoPackingList (2013 §7.1).", None)],
};

/// No volume-index document found in the package root.
pub static VolindexMissing: Rule<E> = Rule {
    name: "VolindexMissing",
    category: Category::Structure,
    description: "No volume-index document found in the package root.",
    example: Some("Package root contains ASSETMAP.xml and CPL/PKL XMLs but no VOLINDEX.xml."),
    editions: &[
        checked(E::V2014, "8", Deprecated).severity(Severity::Info).reason("§8 deprecates the VolumeIndex structure, so its absence is the expected state; the Info only notes that a reader of the earlier editions would find no VOLINDEX.xml.").interpret("The 2014 text dropped the VOLINDEX.xml file name; the working group proposes restoring it for legacy content (open).", Some("https://github.com/SMPTE/st429-9/issues/3")),
    ],
};

/// The VOLINDEX.xml document is not well-formed XML.
pub static MalformedXml: Rule<E> = Rule {
    name: "MalformedXml",
    category: Category::Structure,
    description: "The VOLINDEX.xml document is not well-formed XML.",
    example: Some("<VolumeIndex>1<!-- truncated --> — VOLINDEX.xml ends mid-element."),
    editions: &[
        checked(E::V2014, "8", Deprecated).severity(Severity::Info).reason("§8 states the VolumeIndex structure is not used, so a broken VOLINDEX.xml affects nothing a reader of this edition needs; the Info only notes that a reader of the earlier editions could not read it.").interpret("imferno reads nothing from VOLINDEX.xml under the 2014 edition, so a broken file is reported but never counts against the package.", None),
    ],
};

/// Asset Map Path is not a relative-path reference without query or fragment (Basic Map Profile v2).
pub static PathNotRelative: Rule<E> = Rule {
    name: "PathNotRelative",
    category: Category::Structure,
    description: "Asset Map Path is not a relative-path reference without query or fragment (Basic Map Profile v2).",
    example: Some("<Path>/mnt/imp/video.mxf</Path>"),
    editions: &[
        checked(E::V2014, "A.2", Shall),
    ],
};

/// Asset Map Path segment uses characters other than a-z, A-Z, 0-9, dash, underscore and period (Basic Map Profile v2).
pub static PathCharacters: Rule<E> = Rule {
    name: "PathCharacters",
    category: Category::Structure,
    description: "Asset Map Path segment uses characters other than a-z, A-Z, 0-9, dash, underscore and period (Basic Map Profile v2).",
    example: Some("<Path>my video.mxf</Path>  <!-- space -->"),
    editions: &[
        checked(E::V2014, "A.2", Shall),
    ],
};

/// Asset Map Path or one of its segments is longer than 100 characters (Basic Map Profile v2).
pub static PathTooLong: Rule<E> = Rule {
    name: "PathTooLong",
    category: Category::Structure,
    description: "Asset Map Path or one of its segments is longer than 100 characters (Basic Map Profile v2).",
    example: Some("<Path>…111-character file name….mxf</Path>"),
    editions: &[
        checked(E::V2014, "A.2", Shall).interpret("Also reports the length limits of the ST 2067-2 HTTP Map Profile (2016 Annex L.3, 2020 Annex K.3: 128 characters per segment, 1024 per Path). The limit of 100 here is stricter, so every Path that breaks the HTTP profile is found, and a segment of 101 to 128 characters or a Path of 101 to 1024 characters, which the HTTP profile allows, is reported too, under ST 429-9.", None),
    ],
};

/// Asset Map Path has more than 10 segments (Basic Map Profile v2).
pub static PathTooManySegments: Rule<E> = Rule {
    name: "PathTooManySegments",
    category: Category::Structure,
    description: "Asset Map Path has more than 10 segments (Basic Map Profile v2).",
    example: Some("<Path>a/b/c/d/e/f/g/h/i/j/k.mxf</Path>"),
    editions: &[checked(E::V2014, "A.2", Shall)],
};

/// Two Asset Map Paths are identical regardless of case (Basic Map Profile v2).
pub static PathDuplicate: Rule<E> = Rule {
    name: "PathDuplicate",
    category: Category::Structure,
    description: "Two Asset Map Paths are identical regardless of case (Basic Map Profile v2).",
    example: Some("<Path>Video.mxf</Path> and <Path>video.mxf</Path>"),
    editions: &[checked(E::V2014, "A.2", Shall)],
};

/// The Asset Map file is not named exactly ASSETMAP.xml (Basic Map Profile v2).
pub static AssetMapFileName: Rule<E> = Rule {
    name: "AssetMapFileName",
    category: Category::Structure,
    description: "The Asset Map file is not named exactly ASSETMAP.xml (Basic Map Profile v2).",
    example: Some("Package root holds assetmap.xml instead of ASSETMAP.xml"),
    editions: &[checked(E::V2014, "A.4", Shall).interpret(
        "Applied under the ST 2067-2:2016/2020 delivery (§8, ST 429-9:2014); not to an ST 2067-2:2013 package, which references no edition of ST 429-9. A misnamed Asset Map is still found (case-insensitively) and read; issue #80 reported this for every edition.",
        Some("https://github.com/jpwesselink/imferno/issues/80"),
    )],
};

/// AssetMap declares no asset as a PackingList (ST 429-9 §6.3).
pub static AssetMapHasNoPackingList: Rule<E> = Rule {
    name: "AssetMapHasNoPackingList",
    category: Category::Structure,
    description: "AssetMap declares no asset as a PackingList (ST 429-9 §6.3).",
    example: Some("AssetMap whose `<Asset>` entries all omit `<PackingList>true</PackingList>`"),
    editions: &[checked(E::V2014, "6.3", Shall)
        .severity(Severity::Critical)
        .reason("Without a Packing List the package cannot be processed further.")],
};

/// PKL document Id is not declared as a PackingList asset in the AssetMap.
pub static PklIdNotInAssetMap: Rule<E> = Rule {
    name: "PklIdNotInAssetMap",
    category: Category::Reference,
    description: "PKL document Id is not declared as a PackingList asset in the AssetMap.",
    example: Some(
        "PKL `<Id>urn:uuid:abc…</Id>` not present in the AssetMap as a packing-list asset",
    ),
    editions: &[checked(E::V2014, "6.3", Shall).interpret(
        "The AssetMap entry whose Id equals the PKL document Id must carry PackingList true.",
        None,
    )],
};

/// The ASSETMAP.xml document is not well-formed XML.
pub static AssetMapMalformedXml: Rule<E> = Rule {
    name: "AssetMapMalformedXml",
    category: Category::Structure,
    description: "The ASSETMAP.xml document is not well-formed XML.",
    example: Some("ASSETMAP.xml truncated mid-element: `<AssetMap><Id>urn:uuid:…</Id>`"),
    editions: &[
        checked(E::V2014, "11", Shall).interpret("The §11 schema normatively defines the Asset Map structure; a document that is not well-formed XML cannot conform. ST 2067-2 §8.1 only introduces the Asset Map mechanism (no normative verb).", None),
    ],
};

/// An asset flagged `<PackingList>true</PackingList>` is not a Packing List.
pub static PackingListFlagNotPkl: Rule<E> = Rule {
    name: "PackingListFlagNotPkl",
    category: Category::Structure,
    description:
        "An Asset Map asset flagged as a Packing List is not a Packing List document (§6.3).",
    example: Some("`<PackingList>true</PackingList>` on the asset of `video.mxf`, or of a CPL"),
    editions: &[checked(E::V2014, "6.3", Shall)],
};

/// The Asset Map VolumeCount is not 1.
pub static VolumeCountNotOne: Rule<E> = Rule {
    name: "VolumeCountNotOne",
    category: Category::Structure,
    description: "The Asset Map VolumeCount element is not 1 (§5.4).",
    example: Some("<VolumeCount>2</VolumeCount>"),
    editions: &[checked(E::V2014, "5.4", Shall)],
};

/// An Asset Map ChunkList does not contain exactly one Chunk.
pub static ChunkCountNotOne: Rule<E> = Rule {
    name: "ChunkCountNotOne",
    category: Category::Structure,
    description: "An Asset Map ChunkList does not contain exactly one Chunk element (§6.4).",
    example: Some("<ChunkList><Chunk>…</Chunk><Chunk>…</Chunk></ChunkList>"),
    editions: &[checked(E::V2014, "6.4", Shall)],
};

/// A Chunk VolumeIndex is present and not 1.
pub static ChunkVolumeIndexNotOne: Rule<E> = Rule {
    name: "ChunkVolumeIndexNotOne",
    category: Category::Structure,
    description: "A Chunk VolumeIndex element is present and not 1 (§7.2).",
    example: Some("<Chunk><Path>video.mxf</Path><VolumeIndex>2</VolumeIndex></Chunk>"),
    editions: &[checked(E::V2014, "7.2", Shall)],
};

/// A Chunk Offset is present and not 0.
pub static ChunkOffsetNotZero: Rule<E> = Rule {
    name: "ChunkOffsetNotZero",
    category: Category::Structure,
    description: "A Chunk Offset element is present and not 0 (§7.3).",
    example: Some("<Chunk><Path>video.mxf</Path><Offset>1024</Offset></Chunk>"),
    editions: &[checked(E::V2014, "7.3", Shall)],
};

/// A Chunk Length is present and not the length of the asset.
pub static ChunkLengthMismatch: Rule<E> = Rule {
    name: "ChunkLengthMismatch",
    category: Category::Structure,
    description: "A Chunk Length element is present and not the length in bytes of the asset (§7.4).",
    example: Some("<Length>99</Length> on an asset the Packing List gives <Size>1048576</Size>"),
    editions: &[checked(E::V2014, "7.4", Shall).interpret("The length of the asset is the Size its Packing List declares (checked against the file by SizeMismatch); an asset no Packing List lists, or whose Packing Lists disagree on its Size (reported as ST2067-2 PackingListsDisagreeOnAsset), is not checked.", None)],
};

/// An Asset Map Path resolves through a symbolic link.
pub static SymbolicLink: Rule<E> = Rule {
    name: "SymbolicLink",
    category: Category::Structure,
    description: "An Asset Map Path resolves through a symbolic link, which should not be used (Basic Map Profile v2).",
    example: Some("<Path>video.mxf</Path> where video.mxf is a symbolic link to /mnt/media/video.mxf"),
    editions: &[checked(E::V2014, "A.2", Should)],
};

/// The Asset Map is not in the ST 429-9 namespace.
pub static AssetMapNamespace: Rule<E> = Rule {
    name: "AssetMapNamespace",
    category: Category::Structure,
    description: "The root element of the Asset Map is not in the namespace http://www.smpte-ra.org/schemas/429-9/2007/AM (§4.2).",
    example: Some("<AssetMap xmlns=\"http://www.digicine.com/PROTO-ASDCP-AM-20040311#\">"),
    editions: &[checked(E::V2014, "4.2", Shall).interpret("Applied under the ST 2067-2:2016/2020 delivery, as the other Asset Map rules.", None)],
};

/// The package folder holds another Asset Map below it.
pub static MultipleAssetMaps: Rule<E> = Rule {
    name: "MultipleAssetMaps",
    category: Category::Structure,
    description: "A folder below the folder of the Asset Map that holds assets the Asset Map references (or lies on the way to them) holds another file named ASSETMAP.xml, so the Mapped File Set (Annex A.1) holds more than one Asset Map (Clause 5).",
    example: Some("ASSETMAP.xml referencing video/v.mxf, and video/ASSETMAP.xml"),
    editions: &[checked(E::V2014, "5", Shall).interpret("Annex A.1 roots the Mapped File Set of the Basic Map Profile v2 at the directory of the Asset Map, but a delivery folder often holds more than one package (a supplemental package in a subfolder) or copies and system files that are not part of the delivery. Only the folders that hold the assets this Asset Map references, and the folders on the way to them, are taken to belong to its Mapped File Set; another Asset Map elsewhere below the folder is not reported. Hidden folders (a leading '.'), $RECYCLE.BIN and System Volume Information are never looked at. Only files named exactly ASSETMAP.xml are Asset Maps (A.4: similarly named files are ignored). Checked on a package read from a local folder; symbolic links are not followed.", None)],
};

/// An Asset Map Path does not have the case of the file on disk.
pub static PathCase: Rule<E> = Rule {
    name: "PathCase",
    category: Category::Structure,
    description: "An Asset Map Path names a file or folder with a different case than it has on disk (Annex A.2).",
    example: Some("<Path>video.mxf</Path> for the file VIDEO.mxf"),
    editions: &[checked(E::V2014, "A.2", Shall).interpret("Each segment of the Path is compared with the names in its folder: a segment that matches a name only when case is ignored is reported, also on a file system that ignores case. A Path that matches no name, even ignoring case, is reported as missing, not here. On a file system that keeps case, a Path that differs only in case also names no file, so it is reported as missing too. A Path that passes through a folder that is a symbolic link is compared only up to that folder.", None)],
};

/// The Asset Map is not encoded in UTF-8.
pub static AssetMapNotUtf8: Rule<E> = Rule {
    name: "AssetMapNotUtf8",
    category: Category::Structure,
    description: "The Asset Map is not encoded in UTF-8: its bytes are not UTF-8 text, or its XML declaration names another encoding (Annex A.3).",
    example: Some("<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>"),
    editions: &[checked(E::V2014, "A.3", Shall).interpret("A declared encoding is compared with UTF-8, ignoring case. An Asset Map in UTF-16 (by its byte order mark, or a first character '<' in UTF-16) is decoded; one whose bytes are otherwise not UTF-8 is read with the invalid bytes replaced, so the rest of the package can still be checked.", None)],
};

/// The folder that holds the Asset Map has a name longer than 100 characters.
pub static AssetMapFolderNameTooLong: Rule<E> = Rule {
    name: "AssetMapFolderNameTooLong",
    category: Category::Structure,
    description: "The name of the folder that holds the Asset Map is longer than 100 characters (Annex A.4).",
    example: Some("an Asset Map in a top-level folder named with 120 characters"),
    editions: &[checked(E::V2014, "A.4", Shall).interpret(
        "The package folder imferno is given is taken to hold the Asset Map. On disk its path is resolved first (symbolic links, junctions, ..), and the real name of the folder it leads to is checked. That name counts when the folder is not the root of a file system: not the root of its path (a Unix /, a Windows drive or share root), and not where a file system is mounted (a folder on another device, on Windows another volume, than its parent folder). An Asset Map in the root of a file system has no folder name to limit. Characters are counted as Unicode scalar values; in a name that is not valid Unicode each invalid sequence counts as one character. Applied under the ST 2067-2:2016/2020 delivery (§8), not to an ST 2067-2:2013 package. Checked on a package read from a local folder, and on package files given by name (a folder dropped in the browser) by the name of their folder as given, where no file system tells whether it is the root of one. A local copy may sit in a folder with another name than the one the package was delivered in; only the real name of the local folder is checked.",
        None,
    )],
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &AssetMapFolderNameTooLong,
    &AssetListEmpty,
    &VolindexMissing,
    &MalformedXml,
    &PathNotRelative,
    &PathCharacters,
    &PathTooLong,
    &PathTooManySegments,
    &PathDuplicate,
    &AssetMapFileName,
    &AssetMapHasNoPackingList,
    &PklIdNotInAssetMap,
    &AssetMapMalformedXml,
    &PackingListFlagNotPkl,
    &VolumeCountNotOne,
    &ChunkCountNotOne,
    &ChunkVolumeIndexNotOne,
    &ChunkOffsetNotZero,
    &ChunkLengthMismatch,
    &SymbolicLink,
    &AssetMapNamespace,
    &MultipleAssetMaps,
    &PathCase,
    &AssetMapNotUtf8,
];
