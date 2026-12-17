//! Rule table: imferno engine.
//!
//! Generated from the pre-C0 per-edition code enums; edit by hand from now on.

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::{row, AnyRule, Rule, Spec};
use crate::diagnostics::{Category, Severity};

crate::diagnostics::rule::editions! {
    /// Editions of imferno engine imferno knows.
    pub enum ImfernoEdition for Spec::Imferno {
        Current => "",
    }
}

type E = ImfernoEdition;

/// MXF file could not be opened for reading.
pub static OpenFailed: Rule<E> = Rule {
    name: "OpenFailed",
    category: Category::Container,
    description: "MXF file could not be opened for reading.",
    example: Some("fs::File::open(\"audio1.mxf\") returned Err (file missing or unreadable)"),
    editions: &[row(E::Current, "Mxf", Severity::Critical).reason(
        "Prevents the package or file from being processed further (pre-C0 catalogue severity).",
    )],
};

/// MXF header partition pack failed to parse.
pub static PartitionPackParseFailed: Rule<E> = Rule {
    name: "PartitionPackParseFailed",
    category: Category::Container,
    description: "MXF header partition pack failed to parse.",
    example: Some("Header partition pack KLV is malformed (e.g. BER length undershoots the minimum 88-byte body)"),
    editions: &[
        row(E::Current, "Mxf", Severity::Critical)
            .reason("Prevents the package or file from being processed further (pre-C0 catalogue severity)."),
    ],
};

/// MXF header metadata could not be converted to RegXML.
pub static RegXmlConversionFailed: Rule<E> = Rule {
    name: "RegXmlConversionFailed",
    category: Category::Container,
    description: "MXF header metadata could not be converted to RegXML.",
    example: Some(
        "smpte-mxf could not convert header metadata to RegXML (e.g. unknown KLV set in header)",
    ),
    editions: &[row(E::Current, "Mxf", Severity::Warning)],
};

/// The MXF header partition could not be read by the package-level header
/// reader (truncated or corrupt file).
pub static MxfHeaderUnreadable: Rule<E> = Rule {
    name: "MxfHeaderUnreadable",
    category: Category::Asset,
    description: "MXF file could not be parsed; it may be truncated or corrupt.",
    example: Some("An MXF file that was truncated mid-transfer; the footer partition is missing or the RIP is unreadable."),
    editions: &[row(E::Current, "Mxf", Severity::Warning)],
};

/// Informational trace of how many essence containers the MXF declares.
pub static EssenceContainersDetected: Rule<E> = Rule {
    name: "EssenceContainersDetected",
    category: Category::Container,
    description: "Informational trace of how many essence containers the MXF declares.",
    example: Some("Header partition pack declares N essence container ULs — info notice surfaces the count for traceability"),
    editions: &[
        row(E::Current, "Mxf", Severity::Info),
    ],
};

/// An I/O error prevented the asset from being read.
pub static IoError: Rule<E> = Rule {
    name: "IoError",
    category: Category::Asset,
    description: "An I/O error prevented the asset from being read.",
    example: Some("Underlying filesystem refused the read (permissions, device error, etc.)"),
    editions: &[row(E::Current, "General", Severity::Error)],
};

/// Asset is present in the AssetMap but not referenced by any CPL Virtual Track and has no SCM declaration. Likely a sidecar essence without an SCM. Not reported for a file that is neither MXF nor XML and that the Packing List lists as neither, such as a QC report or a README: ST 2067-2:2016 and 2020 §7.3.1 and ST 2067-2:2013 §7.2 let the Packing List reference assets not listed in Table 19 (2013: Table 18). Whether a file is MXF or XML is decided from the file, not from its listed type.
pub static UnreferencedAsset: Rule<E> = Rule {
    name: "UnreferencedAsset",
    category: Category::Structure,
    description: "Asset is present in the AssetMap but not referenced by any CPL Virtual Track and has no SCM declaration. Likely a sidecar essence without an SCM. Not reported for a file that is neither MXF nor XML and that the Packing List lists as neither, such as a QC report or a README: ST 2067-2:2016 and 2020 §7.3.1 and ST 2067-2:2013 §7.2 let the Packing List reference assets not listed in Table 19 (2013: Table 18). Whether a file is MXF or XML is decided from the file, not from its listed type.",
    example: Some("ASSETMAP lists urn:uuid:abc… as an Asset, but no CPL Virtual Track resource and no SCM Asset entry references it."),
    editions: &[
        row(E::Current, "Package", Severity::Info),
    ],
};

/// File is present in the package directory but not listed in the AssetMap. The file is invisible to any conforming IMF reader.
pub static UnlistedEssence: Rule<E> = Rule {
    name: "UnlistedEssence",
    category: Category::Structure,
    description: "File is present in the package directory but not listed in the AssetMap. The file is invisible to any conforming IMF reader.",
    example: Some("BONUS_AUDIO.mxf sits next to ASSETMAP.xml on disk but does not appear in any <Asset> entry of ASSETMAP.xml."),
    editions: &[
        row(E::Current, "Package", Severity::Info),
    ],
};

/// IMF package failed to parse due to a structural error.
pub static ParseError: Rule<E> = Rule {
    name: "ParseError",
    category: Category::Structure,
    description: "IMF package failed to parse due to a structural error. Nothing was validated, so the report is not fully validated (is_fully_validated = false), also when the rules turn this finding off.",
    example: Some("Top-level error parsing ASSETMAP.xml — e.g. missing root <AssetMap> element or truncated stream."),
    editions: &[
        row(E::Current, "Package", Severity::Critical)
            .reason("Prevents the package or file from being processed further (pre-C0 catalogue severity)."),
    ],
};

/// A Packing List referenced by the AssetMap could not be parsed.
pub static PklParseError: Rule<E> = Rule {
    name: "PklParseError",
    category: Category::Structure,
    description: "A Packing List referenced by the AssetMap could not be parsed. It was not validated, so the report is not fully validated (is_fully_validated = false), also when the rules turn this finding off.",
    example: Some("PKL_<uuid>.xml is referenced from ASSETMAP but is malformed XML or violates the PKL schema."),
    editions: &[
        row(E::Current, "Package", Severity::Error),
    ],
};

/// An XML asset could not be parsed as CPL, OPL, or SCM.
pub static XmlAssetParseError: Rule<E> = Rule {
    name: "XmlAssetParseError",
    category: Category::Structure,
    description: "An XML asset could not be parsed as CPL, OPL, or SCM. It was not validated, so the report is not fully validated (is_fully_validated = false), also when the rules turn this finding off.",
    example: Some("An asset listed with a .xml suffix doesn't parse as CPL, OPL, or SCM (likely a misnamed file or a sidecar XML)."),
    editions: &[
        row(E::Current, "Package", Severity::Warning),
    ],
};

/// A Composition Playlist could not be read: its rules were not checked.
///
/// Fires for an XML asset in an ST 2067-3 namespace whose root element is
/// `CompositionPlaylist` when imferno cannot build its model of it. The
/// schema pass still runs on the raw text and reports what the CPL breaks
/// as Errors (ST 2067-3 §5.1 schema findings, or `XSD/ValidationAborted`
/// when the document is not well-formed). This rule is a Warning: when the
/// CPL is schema-valid the failure is imferno's own limitation, not a
/// SHALL the CPL breaks, so it names what was not checked instead. It is
/// in [`NOT_VALIDATED`]: the report is not fully validated, also when the
/// rules turn this notice off.
pub static CplUnparseable: Rule<E> = Rule {
    name: "CplUnparseable",
    category: Category::Structure,
    description: "A Composition Playlist could not be read, so its ST 2067-3, Core Constraints and application rules were not checked. Violations found by the schema pass on its text are reported separately as Errors. The report is not fully validated (is_fully_validated = false), also when the rules turn this finding off.",
    example: Some("<CompositionPlaylist xmlns=\"http://www.smpte-ra.org/schemas/2067-3/2016\"> … <IntrinsicDuration>99999999999999999999999</IntrinsicDuration>"),
    editions: &[
        row(E::Current, "Package", Severity::Warning).reason(
            "imferno's own limitation is not a SHALL the CPL breaks: the schema pass reports the CPL's violations as Errors, and this notice names what was not checked.",
        ),
    ],
};

/// An XML file could not be read from disk.
pub static XmlReadError: Rule<E> = Rule {
    name: "XmlReadError",
    category: Category::Structure,
    description: "An XML file could not be read from disk.",
    example: Some("ASSETMAP.xml exists in the manifest but couldn't be opened (permission denied, network read failure, etc.)."),
    editions: &[
        row(E::Current, "Package", Severity::Warning),
    ],
};

/// Could not scan the package directory.
pub static ReadDirError: Rule<E> = Rule {
    name: "ReadDirError",
    category: Category::Structure,
    description: "Could not scan the package directory.",
    example: Some(
        "The package root directory could not be enumerated (permission denied or path missing).",
    ),
    editions: &[row(E::Current, "Package", Severity::Info)],
};

/// Could not read a directory entry while scanning for unlisted essences.
pub static DirEntryError: Rule<E> = Rule {
    name: "DirEntryError",
    category: Category::Structure,
    description: "Could not read a directory entry while scanning for unlisted essences.",
    example: Some(
        "A specific directory entry returned an error during scanning (often a broken symlink).",
    ),
    editions: &[row(E::Current, "Package", Severity::Info)],
};

/// An asset chunk path attempts to escape the package root directory (path traversal).
pub static PathTraversal: Rule<E> = Rule {
    name: "PathTraversal",
    category: Category::Structure,
    description: "An asset chunk path attempts to escape the package root directory (path traversal): lexically, or through a symbolic link whose target is outside the root. Such an asset is not read.",
    example: Some("<Chunk><Path>../../etc/passwd</Path></Chunk> — the asset path resolves outside the package root."),
    editions: &[
        row(E::Current, "Package", Severity::Error),
    ],
};

/// Application-profile validation was not performed for the CPL: ApplicationIdentification is absent or lists URIs imferno has no validator for.
pub static ApplicationProfileNotValidated: Rule<E> = Rule {
    name: "ApplicationProfileNotValidated",
    category: Category::Structure,
    description: "Application-profile validation was not performed for the CPL: ApplicationIdentification is absent or lists URIs imferno has no validator for.",
    example: Some("<ExtensionProperties> without <ApplicationIdentification>, or listing only http://example.org/unknown-app"),
    editions: &[
        row(E::Current, "Package", Severity::Warning),
    ],
};

/// Internal: a check reported a rule against an edition whose table row says the edition does not contain it. The finding was dropped; please report this as an imferno bug.
pub static RuleNotInEdition: Rule<E> = Rule {
    name: "RuleNotInEdition",
    category: Category::Structure,
    description: "Internal: a check reported a rule against an edition whose table row says the edition does not contain it. The finding was dropped; please report this as an imferno bug.",
    example: Some("IMFERNO:Engine/RuleNotInEdition — ST2067-21/HtIrvParameterBMax was reported for ST2067-21 2014, which does not contain it"),
    editions: &[
        row(E::Current, "Engine", Severity::Warning),
    ],
};

/// The edition of a spec applied to a document (package, CPL, Asset Map)
/// could not be determined from its namespace and contents; the newest
/// candidate was applied. The message names the namespace seen and the
/// edition used.
pub static EditionAssumed: Rule<E> = Rule {
    name: "EditionAssumed",
    category: Category::Structure,
    description: "The edition of a spec applied to a document (the package, a CPL, an MXF track file, the Asset Map) could not be determined: its namespace is shared by several editions and nothing in it tells them apart, or the evidence names no single one of them (for a track file: the CPLs that reference it disagree). The newest candidate was applied; the message names the namespace seen and the edition used. Also given when the ST 2067-201 edition of a CPL is inferred only from its ST 2067-2 edition (the one ST 2067-201 edition that cites it), since the CPL itself names none; and when an MXF track file, which carries no namespace, is checked against the ST 2067-2 edition its referencing CPLs agree on rather than the package's.",
    example: Some("Could not tell which ST 2067-2 edition this CPL follows, so it was checked against ST 2067-2:2020. That is the newest; its namespace `http://www.smpte-ra.org/schemas/2067-3/2016` is used by ST 2067-2:2016 and ST 2067-2:2020, and nothing in it tells them apart. If you know the edition, pin it (coreSpec / --core-spec)."),
    editions: &[row(E::Current, "Package", Severity::Info)],
};

/// The namespace of a document allows one edition of a spec, but other
/// evidence in it names another; the namespace's edition was applied.
pub static EditionConflict: Rule<E> = Rule {
    name: "EditionConflict",
    category: Category::Structure,
    description: "The namespace of a document allows only one edition of a spec, but other evidence in it (e.g. the ApplicationIdentification) names another edition. The namespace's edition was applied; the message names both editions and the evidence.",
    example: Some("This CPL's namespace says ST 2067-2:2013 but its contents say ST 2067-2:2016; checked against ST 2067-2:2013. Its namespace `http://www.smpte-ra.org/schemas/2067-3/2013` allows only ST 2067-2:2013; its ApplicationIdentification lists ST 2067-21:2016, which references ST 2067-2:2016. If you know the edition, pin it (coreSpec / --core-spec)."),
    editions: &[row(E::Current, "Package", Severity::Warning)],
};

/// The package is an ST 2067-2:2013 IMP: that edition defines no delivery
/// requirements, so delivery rules of later editions were not checked.
pub static DeliveryNotChecked: Rule<E> = Rule {
    name: "DeliveryNotChecked",
    category: Category::Structure,
    description: "The package follows ST 2067-2:2013, which defines no delivery requirements (§7: an IMP is a Packing List and the assets it references): the delivery rules of later editions (Asset Map ingest, ASSETMAP.xml name, ST 429-9 Annex A paths, VOLINDEX) were not checked. Packing List Size and Hash are checked under ST 429-8.",
    example: Some("Skipped the Asset Map, file name and folder checks: the package follows the 2013 version of ST 2067-2, which has none."),
    editions: &[row(E::Current, "Package", Severity::Info)],
};

/// The disk checks did not run: only the XML was given (in-memory XML, or
/// remote input such as `s3://`), or the caller turned them off. The
/// package files were not read, so this is a coverage notice: it clears
/// `ValidationReport::is_fully_validated`.
pub static DiskChecksNotRun: Rule<E> = Rule {
    name: "DiskChecksNotRun",
    category: Category::Asset,
    description: "The file checks did not run: asset presence, size and hash, and the MXF headers. Either only the XML was given (in-memory XML, or remote input such as s3://), or the checks were turned off (skipDiskChecks / --skip-disk-checks); the message says which. The package files were not read, so the report is not fully validated, also when this rule is switched off.",
    example: Some("Skipped the file checks (presence, size, hash, MXF headers): only the XML was given, not the package files."),
    editions: &[row(E::Current, "Package", Severity::Info)],
};

/// One document (an Asset Map, Packing List, CPL, Volume Index, Output
/// Profile List or Sidecar Composition Map) was validated on its own, not
/// as part of a package: the checks that need the other documents or the
/// package files did not run. A coverage notice: it clears
/// `ValidationReport::is_fully_validated`.
pub static PackageChecksNotRun: Rule<E> = Rule {
    name: "PackageChecksNotRun",
    category: Category::Structure,
    description: "One document (an Asset Map, Packing List, Composition Playlist, Volume Index, Output Profile List or Sidecar Composition Map) was validated on its own, not as part of a package. Its schema and its own rules were checked: structure, Ids, Asset Map paths, signatures, the edition it follows. The checks that need the rest of the package did not run: the references between the Asset Map, the Packing Lists and the CPLs, the Track Files a CPL uses, asset presence, size and hashes, and the MXF checks. Nor are findings about documents that are not there (no Asset Map, no Packing List) reported. For a timed text (TTML) document validated on its own, not in a Timed Text Track File, the document gets the checks it gets in a Track File of the ST 2067-2 edition that cites its IMSC version (IMSC 1.0: 2016, IMSC 1.1: 2020), with the images it references read from the files next to it; the ST 2067-2 rules that compare it with the Track File do not run: the Timed Text Descriptor (profile designator, language list, Resource ID), the Ancillary Resources (images and fonts carried, their ids, the font files) and the Track File's own structure and durations. The report is not fully validated, also when this rule is switched off.",
    example: Some("Validated the Composition Playlist 'CPL.xml' on its own: the checks that need the rest of the package did not run."),
    editions: &[row(E::Current, "Package", Severity::Info)],
};

/// A document validated on its own as the type the caller named (`--as`,
/// the typed functions such as `validateCpl`) has the root element of
/// another type, or of none.
pub static DocumentTypeMismatch: Rule<E> = Rule {
    name: "DocumentTypeMismatch",
    category: Category::Structure,
    description: "A document validated on its own as the type the caller named (--as, or a typed function such as validateCpl) does not have the root element of that type: it is another IMF document, or none imferno knows. It is still validated as the type named, so the findings of that type's schema and reader show what is wrong with it. Without a type named, imferno tells the type from the root element and does not validate a document of no known type.",
    example: Some("'CPL.xml' is not a Composition Playlist."),
    editions: &[row(E::Current, "Package", Severity::Error)],
};

/// An image a timed text document validated on its own references was not
/// read by imferno's choice: a URI that is no relative path, a path that
/// leaves the document's folder, or a folder that cannot be resolved. A
/// coverage notice: it clears `ValidationReport::is_fully_validated`.
pub static TimedTextImageNotRead: Rule<E> = Rule {
    name: "TimedTextImageNotRead",
    category: Category::Subtitle,
    description: "A timed text document validated on its own (not in a Timed Text Track File) references an image (smpte:backgroundImage, or the src of an image element) that imferno did not read, so the checks of that image did not run: that it is a PNG file, its pixels are square, its color space and its size against the size the document gives it. imferno reads an image only as a relative path inside the folder of the document: a URI with a scheme (http:, urn:, file:), an absolute path, a path whose .. steps or symbolic links leave that folder, an image past the first 4096 of a document, or any image when the document's folder cannot be resolved, is not read. Nothing is known to be wrong with the document: such a reference may be right where the document is used. A file that is not there is TimedTextImageMissing. The report is not fully validated (is_fully_validated = false), also when this rule is switched off.",
    example: Some("An image the timed text document references was not read, so it was not checked."),
    editions: &[row(E::Current, "Mxf", Severity::Info)],
};

/// A relative path a timed text document validated on its own references
/// as an image names no file next to it. Coverage too: it clears
/// `ValidationReport::is_fully_validated`.
pub static TimedTextImageMissing: Rule<E> = Rule {
    name: "TimedTextImageMissing",
    category: Category::Subtitle,
    description: "A timed text document validated on its own (not in a Timed Text Track File) references an image (smpte:backgroundImage, or the src of an image element) by a relative path, and there is no file at that path in the document's folder (or what is there is no file; with images given in memory, none of that name was given). The checks of that image did not run. In a Track File the images are Ancillary Resources, and ST 2067-2 TimedTextImageResourceMissing reports one that is not carried. The images may be delivered apart from the document, so this is a Warning, not an Error. The report is not fully validated (is_fully_validated = false).",
    example: Some("An image the timed text document references is not next to it, so it was not checked."),
    editions: &[row(E::Current, "Mxf", Severity::Warning).reason(
        "The document references a file that is not there, which is worth a look; it is not an Error because the images may be delivered apart from the document.",
    )],
};

/// A timed text document validated on its own names only IMSC 1.0
/// designators in ttp:profile and was checked as IMSC 1.1.
pub static TimedTextImscVersionAssumed: Rule<E> = Rule {
    name: "TimedTextImscVersionAssumed",
    category: Category::Subtitle,
    description: "A timed text document validated on its own (not in a Timed Text Track File), with no IMSC version given (--imsc), names only IMSC 1.0 profile designators, all in ttp:profile (on tt or as a ttp:profile element), and was checked as IMSC 1.1. A ttp:profile names the profile a processor needs to present the document, not a claim of what the document conforms to (TTML2 §6.2.7), and the IMSC 1.1 Text and Image Profiles include those of IMSC 1.0 (IMSC 1.1 Annex I.6), so an IMSC 1.1 processor presents the document, and a TTML2 document may name the IMSC 1.0 processor profile. The IMSC 1.0 designator still names the profile (Text or Image). An IMSC 1.0 designator in ebuttm:conformsToStandard is a claim of conformance (IMSC 1.0 §6.9), so such a document is checked as IMSC 1.0 and this notice is not given. Give --imsc 1.0 to check the document as IMSC 1.0.",
    example: Some("The timed text document names only an IMSC 1.0 processor profile, so it was checked as IMSC 1.1, whose profiles include those of IMSC 1.0."),
    editions: &[row(E::Current, "Mxf", Severity::Info)],
};

/// Some MXF checks of a Track File read by random access (a browser's file)
/// did not run: the scans of its essence item by item, off for a large
/// file, or checks that needed more of the file than may be read.
pub static EssenceChecksNotRun: Rule<E> = Rule {
    name: "EssenceChecksNotRun",
    category: Category::Asset,
    description: "Some MXF checks of a Track File did not run where the package is read by random access (in the browser): the checks that scan the essence item by item (the KLV items of each partition: their lengths, gaps, order and byte counts, and the ST 377-1 index table segment rules read from them; the Wave clip-wrapped length fields, the ISXD and ACES essence) are off for a file over 64 MiB, and a file gives the other checks at most 64 MiB in 10 000 reads. The header, footer and body partition packs, the header metadata, the index tables and the Random Index Pack are read. Not reported by the CLI, which reads the files from disk. A coverage notice: it clears is_fully_validated.",
    example: Some("Skipped the checks that scan the essence of 'video.mxf' item by item: in the browser only the partitions, header metadata and index tables of a large file are read."),
    editions: &[row(E::Current, "Mxf", Severity::Info)],
};

/// The edition of a spec applied to a document was set by the caller: pinned
/// directly by an option, or following from another pinned edition (ST
/// 2067-2, ST 2067-3, ST 2067-201) through the dated references between
/// them. For the package and CPLs reported whenever
/// a pin was applied, also when it agrees with the document, so a report
/// always shows manual choices; for an MXF track file only when the pins
/// change its editions.
pub static EditionPinned: Rule<E> = Rule {
    name: "EditionPinned",
    category: Category::Structure,
    description: "The edition of a spec applied to a document (the package, a CPL, an MXF track file) was set by the caller: pinned by an option (coreSpec / --core-spec, cplSpec / --cpl-spec, iabSpec / --iab-spec), or following from another pinned edition (ST 2067-2, ST 2067-3, ST 2067-201) through the dated references between them; where two pins point to different editions of one spec, the pin for that spec wins, else coreSpec, then cplSpec, then iabSpec, and the notice names the pin that pointed elsewhere. The message names the edition applied, the pin it comes from, what the document itself declares and would give on its own (and whether that would have been an EditionConflict or EditionAssumed), and any evidence in the document that points elsewhere (the pin wins). For the package and CPLs reported whenever a pin was applied, also when it agrees with the document; for an MXF track file (ST 2067-2 when a cplSpec or iabSpec pin sets it, ST 377-1, ST 377-4, ST 2067-201 in one notice) only when the pins change its editions.",
    example: Some("ST 2067-3:2016 applied: follows from the ST 2067-2:2016 pin (coreSpec / --core-spec). Without pins, this CPL gives ST 2067-3:2013 (its namespace `http://www.smpte-ra.org/schemas/2067-3/2013`)."),
    editions: &[row(E::Current, "Package", Severity::Info)],
};

/// A pin the caller gave could not be applied: it names no edition imferno
/// knows, another pin for the same spec overrides it, or it was given where
/// it is not a pin (a Core Constraints URI in application_identification_uris).
pub static PinNotApplied: Rule<E> = Rule {
    name: "PinNotApplied",
    category: Category::Structure,
    description: "A pin the caller gave could not be applied: a core_namespace_uri that is no Core Constraints namespace (nothing is pinned; the edition is resolved from the documents), a core_namespace_uri that disagrees with coreSpec / --core-spec (coreSpec wins), or a Core Constraints namespace URI in application_identification_uris (not applied: no validator, no pin, no evidence; pin with coreSpec / core_namespace_uri). The message names the pin and what was applied instead. Reported once per package (once per CPL when a CPL is validated on its own).",
    example: Some("core_namespace_uri `urn:example` is not a Core Constraints namespace, so it pins nothing; the ST 2067-2 edition was resolved from the documents."),
    editions: &[row(E::Current, "Package", Severity::Warning)],
};

/// The CPL contains Sequences of a kind imferno does not validate (ST 2067-3
/// §6.9.3 Extension Sequences, e.g. ST 2067-203 MGASADMSignalSequence). One
/// notice per Sequence kind and CPL. A coverage notice, not a finding: it
/// clears `ValidationReport::is_fully_validated`, not `is_compliant`.
pub static ExtensionSequenceNotValidated: Rule<E> = Rule {
    name: "ExtensionSequenceNotValidated",
    category: Category::Structure,
    description: "The CPL contains Sequences of a kind imferno does not validate (Extension Sequences, e.g. ST 2067-203 MGASADMSignalSequence or ST 2067-2 AncillaryDataSequence). Their EssenceDescriptor and Track File references are counted, but their essence, their Track Files and the constraints of the specification that defines them were not checked. For ST 2067-203 MGASADMSignalSequence and ST 2067-204 ADMAudioSequence, whose CPL-level constraints imferno checks, the notice says so and names what was still not validated (the Track Files and the audio metadata). A ForcedNarrativeSequence outside the ST 2067-2:2020 namespace is one of these Sequences: only the 2020 edition declares the element (Table 14), so in the 2013 or 2016 namespace it is not read as Forced Narrative. The report is therefore not fully validated (is_fully_validated = false); is_compliant is unaffected because nothing is known to be wrong.",
    example: Some("Skipped the S-ADM audio (ST 2067-203) in this CPL: imferno cannot check this kind yet."),
    editions: &[row(E::Current, "Cpl", Severity::Warning).reason(
        "Content went unchecked, so a clean report must not read as fully validated; it is not an Error because no requirement is known to be violated.",
    )],
};

/// The CPL XML could not be read to its end while its Extension Sequences
/// were collected: it is not well-formed. Sequences after that point, and
/// their references, are unknown. A coverage notice: the well-formedness
/// error itself is reported by `XSD/ValidationAborted`.
pub static SequenceListUnreadable: Rule<E> = Rule {
    name: "SequenceListUnreadable",
    category: Category::Structure,
    description: "The CPL XML is not well-formed (e.g. an end tag whose prefix differs from its start tag, which the namespace-stripping CPL model does not notice), so its Extension Sequences could not all be collected. Sequences after that point and their references are unknown: DanglingEssenceDescriptor is not checked for this CPL and the report is not fully validated (is_fully_validated = false). The well-formedness error itself is reported by the XSD pre-pass (XSD/ValidationAborted).",
    example: Some("<imfadm:MGASADMSignalSequence>…</imfsadm:MGASADMSignalSequence>"),
    editions: &[row(E::Current, "Cpl", Severity::Warning).reason(
        "Says what went unchecked because of the malformed XML; the XML error itself is reported once, by XSD/ValidationAborted.",
    )],
};

/// The Top-level File Package UID of an MXF Track File could not be read, so
/// its Packing List Asset Id and the CPL TrackFileIds that resolve to it were
/// not compared with it (ST 2067-2 §6.5, §7.2/§7.3.1). A coverage notice.
pub static TrackFileIdentityNotValidated: Rule<E> = Rule {
    name: "TrackFileIdentityNotValidated",
    category: Category::Reference,
    description: "The Top-level File Package UID of an MXF Track File could not be read (its header metadata did not convert, or no single File Package is referenced by the Material Package), so its Packing List Asset Id and the CPL TrackFileIds that resolve to it were not compared with it (ST 2067-2 §6.5, 2013 §7.2 / 2016, 2020 §7.3.1). The report is not fully validated (is_fully_validated = false).",
    example: Some("Skipped the ID check of 'audio.mxf': its Material Package references 2 File Packages."),
    editions: &[row(E::Current, "Mxf", Severity::Warning).reason(
        "A requirement went unchecked, so a clean report must not read as fully validated; it is not an Error because no requirement is known to be violated.",
    )],
};

/// The footer partition of an MXF file could not be located: neither the
/// FooterPartition item nor a Random Index Pack points at it, and the KLV
/// items could not be walked to the end of the file. A coverage notice: it
/// clears `ValidationReport::is_fully_validated`.
pub static MxfFooterNotLocated: Rule<E> = Rule {
    name: "MxfFooterNotLocated",
    category: Category::Container,
    description: "The footer partition of the MXF file could not be located: the FooterPartition item and the Random Index Pack do not point at a footer partition pack, and the KLV items could not be walked from the header partition to the end of the file (malformed KLV or a read error). Whether the footer partition is present (ST 377-1 §6.2.7), whether an Open header is closed by it (§6.2.4) and its essence container batch (§7.1) and KAG size (ST 2067-5 §5.2.5) were therefore not checked, and the report is not fully validated (is_fully_validated = false).",
    example: Some("A KLV item after the header metadata declares a length that runs past the end of the file, and the file has no Random Index Pack."),
    editions: &[row(E::Current, "Mxf", Severity::Warning).reason(
        "Says which checks did not run; it is not an Error because no requirement is known to be violated.",
    )],
};

/// An essence container label of an MXF file is not one imferno knows, so
/// whether the essence is wrapped in the MXF Generic Container (ST 2067-5
/// §5.1.2) was not checked. A coverage notice: it clears
/// `ValidationReport::is_fully_validated`.
pub static EssenceContainerNotRecognised: Rule<E> = Rule {
    name: "EssenceContainerNotRecognised",
    category: Category::Container,
    description: "An essence container label in the header partition pack of an MXF file is neither an MXF Generic Container label (060e2b34.0401010x.0d010301.02..., ST 379-2 Table 4) nor an essence container label that an IMF plug-in specification prescribes for its Generic Container mapping (ST 2067-202 ISXD), nor another container kind under the SMPTE essence container node. Whether the essence of the file is wrapped in the MXF Generic Container (ST 2067-5 §5.1.2) was therefore not checked, and the report is not fully validated (is_fully_validated = false).",
    example: Some("A track file whose header partition pack lists the essence container label 060e2b34.04010101.0d010302.06010200."),
    editions: &[row(E::Current, "Mxf", Severity::Warning).reason(
        "A label imferno does not know may name a Generic Container mapping registered after it was written; it is not an Error because no requirement is known to be violated.",
    )],
};

/// A Track File holds encrypted triplets, but its header metadata as
/// converted shows no Cryptographic Context and no Descriptive Metadata
/// segment or framework, so whether the Cryptographic Context is carried
/// (ST 429-6 §5) could not be told. A coverage notice: it clears
/// `ValidationReport::is_fully_validated`.
pub static EncryptionNotFullyValidated: Rule<E> = Rule {
    name: "EncryptionNotFullyValidated",
    category: Category::Security,
    description: "An MXF Track File holds encrypted triplets, but its header metadata as imferno converted it shows no Cryptographic Context and no Descriptive Metadata segment (DMSegment / DescriptiveMarker) or Cryptographic Framework at all, so the chain that carries the Cryptographic Context may not have been converted. Whether the Cryptographic Context is present (ST 429-6 §5), its cipher and MIC algorithms (§6.5, §6.6) and the Cryptographic Context Links of the triplets (§7.3, §8.1) were therefore not checked. When the Descriptive Metadata is present and holds no Cryptographic Context, ST429-6/CryptographicContextMissing is reported instead. The report is not fully validated (is_fully_validated = false).",
    example: Some("Skipped checking the cryptographic context of track file 'video.mxf': its header metadata shows no descriptive metadata segment."),
    editions: &[row(E::Current, "Mxf", Severity::Warning).reason(
        "The absence may be a gap in imferno's conversion of the header metadata rather than in the file; it is not an Error because no requirement is known to be violated.",
    )],
};

/// The essence of Track Files is encrypted (ST 429-6), so the checks that
/// read the essence itself did not run: they need the key. A coverage
/// notice: it clears `ValidationReport::is_fully_validated`.
pub static EncryptedEssenceNotChecked: Rule<E> = Rule {
    name: "EncryptedEssenceNotChecked",
    category: Category::Security,
    description: "The essence of one or more Track Files is encrypted, so the checks that read the essence itself did not run: they need the key, which imferno does not have. A Track File counts as encrypted when its essence holds ST 429-6 Encrypted Triplets, or when its Preface, a partition pack or its File Descriptor carries the Encrypted Essence Container label (ST 429-6 §4). Its structure, header metadata, index tables and the items of the encrypted triplets are still checked; what is not checked is what the plaintext would show, such as the JPEG 2000 codestreams of Image Track Files (ST 2067-20, ST 2067-21), the IAB frames (ST 2067-201), the ISXD XML documents (ST 2067-202), the ANC packets of ancillary data, the timed text resources, the WAVE audio element lengths and the ACES images. An Image Track File that uses ST 429-6 only for frame integrity (ST 2067-2:2016 and 2020 §5.2.4: no cipher, or every Plaintext Offset equal to its Source Length) is not counted: its essence is not hidden, and the codestream checks read the plaintext of its frames. The Plaintext Offsets are judged on the first 8 encrypted triplets of the file. The message names the Track File when there is one; the detail names them all; the report is not fully validated (is_fully_validated = false), and is_compliant is unaffected because nothing is known to be wrong.",
    example: Some("Track File picture.mxf is encrypted; its content was not checked, which needs the key."),
    editions: &[row(E::Current, "Package", Severity::Info)],
};

/// The codestream of one or more frames of a JPEG 2000 Image Track File
/// was not read, so the codestream rules of ST 2067-20 and ST 2067-21 did
/// not run on them. A coverage notice: it clears
/// `ValidationReport::is_fully_validated`.
pub static CodestreamNotChecked: Rule<E> = Rule {
    name: "CodestreamNotChecked",
    category: Category::Asset,
    description: "The JPEG 2000 codestream of one or more frames of an Image Track File that an Application #2 or #2E CPL plays was not read, so the codestream rules (ST 2067-20, ST 2067-21: one codestream per frame, the sub-descriptor and ComponentDepth against the main header, the HT-J2K table) did not run on those frames. imferno reads the main header and tile-part headers of every frame; a frame is not read when no picture element was found, an item of the essence cannot be read or runs past its partition, or a partition pack gives more header metadata and index table bytes (HeaderByteCount, IndexByteCount) than its partition holds (the frames after it are not read either), for a frame integrity file (ST 429-6 with frames in plaintext) a triplet holds enciphered bytes or less than its Source Length, or the codestream is past what imferno reads: a main header or tile-part header over 1 MiB, more than 4096 tile-parts, or frames of more than 1024 different headers, or whose different headers take more than 64 MiB to keep (the frames after it are not read either). The browser reads only the first frame of a Track File over 64 MiB, and of a smaller one the frames up to a quarter of what it reads of one file; the frames it does not read are named here. One notice per Track File: when its first frame was not read, the message says so; else it names how many frames were not read and the first of them. A Track File whose essence is encrypted is named in EncryptedEssenceNotChecked instead. The detail says why; the report is not fully validated (is_fully_validated = false), and is_compliant is unaffected because nothing is known to be wrong.",
    example: Some("Skipped the JPEG 2000 codestream checks of 'picture.mxf': its first frame was not read."),
    editions: &[row(E::Current, "Mxf", Severity::Info)],
};

/// The IA frame headers of one or more frames of an IAB Track File were
/// not read, so the ST 2067-201 rules on them did not run on those frames.
/// A coverage notice: it clears `ValidationReport::is_fully_validated`.
pub static IabFramesNotChecked: Rule<E> = Rule {
    name: "IabFramesNotChecked",
    category: Category::Asset,
    description: "The header of one or more IA frames of an IAB Track File (ST 2067-201) was not read, so the rules on the frame headers (ST 2067-201 §5.6: BitDepth, FrameRate and SampleRate constant and 24 bits; §5.9: the IAB Essence Descriptor against the first frame; §5.4: the edit units against the frames) did not run on those frames. imferno reads the Preamble and IAFrame tags and lengths and the IAFrame header of every frame, one after another by their lengths, without decoding the audio. A frame is not read when no IAB element can be found, or its bytes cannot be read from the file (the frames after it are not read either). A frame that is not a whole IA frame (a wrong tag, a length past the IAB element, no IAFrame element) is ST 2067-201 BitstreamFrameInvalid, not this notice. The notice also names the frames whose ObjectDefinitions were counted but not read because the frame's FrameRate code is reserved (ST 2098-2 Table 17), which leaves no way to tell where the fields of an object end; the rules on the fields of objects did not run on those, while the frames' other checks did. The browser reads only the first frame of a Track File over 64 MiB, and of a smaller one the frames up to a quarter of what it reads of one file; the frames it does not read are named here. One notice per Track File: when its first frame was not read, the message says so; else the detail says how many frames were read. A Track File whose IAB element is encrypted is named in EncryptedEssenceNotChecked instead. The detail says why; the report is not fully validated (is_fully_validated = false), and is_compliant is unaffected because nothing is known to be wrong.",
    example: Some("Skipped the IAB frame checks of some frames of 'iab.mxf'."),
    editions: &[row(E::Current, "Mxf", Severity::Info)],
};

/// The timing of the timed text document of a Track File that a CPL plays
/// was not evaluated, so the ST 2067-2 §6.3.3 duration rules and the
/// sparse timed text annex did not run on it. A coverage notice: it clears
/// `ValidationReport::is_fully_validated`.
pub static TimedTextTimingNotChecked: Rule<E> = Rule {
    name: "TimedTextTimingNotChecked",
    category: Category::Subtitle,
    description: "The timing of the timed text document in a Track File that a CPL plays could not be evaluated, so imferno did not check that the timed text Resources last until the last moment an element of the document is active (ST 2067-2 §6.3.3: TimedTextResourceDurationShort, TimedTextActiveWithoutEnd, TimedTextNonMediaDurationShort), nor whether a timed text Sequence that shows nothing in a Segment holds one Resource there (2013, 2016 Annex E; 2020 Annex D: SparseTimedTextNotSingleResource). The timing is not evaluated when the document is not UTF-8 or not a well-formed TTML document, uses the smpte time base in discontinuous marker mode (its times are markers rather than places on a timeline), uses a time expression or timing parameter imferno cannot read, under ST 2067-2:2013 (which cites TTML 1.0 of 2010) has a dur of zero or a set element with neither end nor dur (TTML 1.0 leaves both to SMIL 2.1, which imferno does not read), or has more than 100 000 nodes, including anonymous spans, or more than 64 levels of elements. One notice per Track File and CPL; the detail says why. A Track File whose essence is encrypted is named in EncryptedEssenceNotChecked instead. The report is not fully validated (is_fully_validated = false), and is_compliant is unaffected because nothing is known to be wrong.",
    example: Some("Skipped the timing checks of a timed text document: its timing could not be evaluated."),
    editions: &[row(E::Current, "Mxf", Severity::Info)],
};

/// The XML reader stopped at one of its own limits on a timed text
/// document, so none of the document's checks ran. A coverage notice: it
/// clears `ValidationReport::is_fully_validated`.
pub static TimedTextDocumentNotChecked: Rule<E> = Rule {
    name: "TimedTextDocumentNotChecked",
    category: Category::Subtitle,
    description: "The timed text document in a Track File was not read to its end because it passes a limit of imferno's XML reader: more than 4096 namespace declarations in scope at once, or elements nested more than 65 535 levels deep. None of the checks of the document ran (well-formedness, the TTML and IMSC rules, languages, resource ID, images and fonts). Also reported for a timed text document validated on its own whose IMSC version or profile is neither given (--imsc, --imsc-profile) nor signalled by the document with a designator of that version: without the version only well-formedness is checked; without the profile the checks that depend on it do not run. Nothing is known to be wrong with the document: this is not a finding against it. The detail names what was not determined, or the limit and where it was reached. The report is not fully validated (is_fully_validated = false), and is_compliant is unaffected.",
    example: Some("Skipped the checks of the timed text document in 'subtitles.mxf': it declares more namespaces at once than imferno reads."),
    editions: &[row(E::Current, "Mxf", Severity::Info)],
};

/// An Application validator ran, but part of the Application's requirements
/// were not checked: what the Track Files' essence shows, or the Track
/// Files themselves when they were not read. A coverage notice: it clears
/// `ValidationReport::is_fully_validated`.
pub static ApplicationNotFullyValidated: Rule<E> = Rule {
    name: "ApplicationNotFullyValidated",
    category: Category::Structure,
    description: "The CPL's Application was validated on what the CPL shows (ApplicationIdentification, the essence descriptors and the composition) and, when they are in the package, on the Track Files, but some of its requirements were not checked. For Application #5 (ST 2067-50), when the Image Track Files were not read: the ACES images (ST 2065-4 image layout and the ST 2065-5 homogeneity, wrapping and partition rules), the Target Frames (Annexes B and C, the Ancillary Resource partitions and IDs) and the descriptor values derived from the ACES image headers; when they were read, the picture element keys, the image sizes and the Target Frame partitions, count, format and TIFF and PNG constraints are checked, and the notice names what is still not: the ACES image content and the values derived from it, the ST 429-5 wrapping and SHA-1 derived IDs of the Target Frames, and the values the CPL alone does not show. For Application #2E (ST 2067-21) it is the mastering display items when the CPL XML cannot be read to its end. The notice names them; the report is not fully validated (is_fully_validated = false), and is_compliant is unaffected because nothing is known to be wrong.",
    example: Some("Checked the ACES application rules on the CPL only: the ACES images and Target Frames in the track files were not read."),
    editions: &[row(E::Current, "Cpl", Severity::Warning).reason(
        "Requirements went unchecked, so a clean report must not read as fully validated; it is not an Error because no requirement is known to be violated.",
    )],
};

/// A CPL uses Track Files that are neither in this package nor in the
/// packages it was validated with (a supplemental package whose original
/// is not available), or whose file in such a package could not be read.
/// A coverage notice: it clears `ValidationReport::is_fully_validated`.
pub static SupplementalTrackFilesNotValidated: Rule<E> = Rule {
    name: "SupplementalTrackFilesNotValidated",
    category: Category::Reference,
    description: "A CPL uses Track Files that are not in this package (a Partial IMP, ST 2067-2:2013 §7.6 and 2016 §7.2.3; the 2020 edition, §7.1 informative, says an IMP need not hold complete compositions), or that this package lists in its Packing List without its Asset Map (2016 and 2020 also report that as UnresolvedUuid) or in its Asset Map without any of its Packing Lists, and were not found in the packages it was validated with either, or were found there but their file could not be read (or was read by random access past its read limits). What depends on those Track Files was not checked: their Packing List entries against this package's, the CPL TrackFileIds against the files' own package Ids, the CPL's essence descriptors against the files (ST 2067-2 §6.8), and the audio checks across the Composition's track files. One notice per CPL, naming the Track Files. Validate the package together with the package that holds them (--with / `with` / ValidationOptions::dependencies). The report is not fully validated (is_fully_validated = false); is_compliant is unaffected because nothing is known to be wrong.",
    example: Some("Skipped checking 1 track file this CPL uses: it is not in this package. Validate it together with the package that holds it (--with)."),
    editions: &[row(E::Current, "Package", Severity::Info).reason(
        "An IMP may leave out Track Files its CPLs use, so nothing is wrong; but what depends on them went unchecked, so a clean report must not read as fully validated.",
    )],
};

/// Part of an Output Profile List was not checked: macros of a
/// specification imferno does not know, Handles of a form it does not know,
/// a CPL that is not in the package, or what only the essence shows. A
/// coverage notice: it clears `ValidationReport::is_fully_validated`.
pub static OplNotFullyValidated: Rule<E> = Rule {
    name: "OplNotFullyValidated",
    category: Category::Structure,
    description: "An Output Profile List was checked against ST 2067-100 and the macros of ST 2067-101, ST 2067-102 and ST 2067-103, but part of it was not: macros of other specifications (their inputs, outputs and parameters), Handles of a form those specifications do not define, Pixel Color Schemes of other specifications, Handles into a CPL that is not in the package, the audio channels an MCA Handle selects (they are in the Track Files), and whether the macros fit the essence they are applied to (image or audio, pixel representation), which only the essence shows. The notice names what was skipped; the report is not fully validated (is_fully_validated = false), and is_compliant is unaffected because nothing is known to be wrong.",
    example: Some("Skipped part of this OPL that imferno cannot check. Not checked: 1 macro(s) of a type imferno does not know: ex:SharpenMacroType ('x-1')."),
    editions: &[row(E::Current, "Package", Severity::Warning).reason(
        "Content went unchecked, so a clean report must not read as fully validated; it is not an Error because no requirement is known to be violated.",
    )],
};

/// The Signer and Signature of a Packing List or CPL were not checked: the
/// document's elements nest too deep to be read. A coverage notice: it
/// clears `ValidationReport::is_fully_validated`.
pub static SignatureNotValidated: Rule<E> = Rule {
    name: "SignatureNotValidated",
    category: Category::Structure,
    description: "The Signer and Signature of a Packing List, Composition Playlist or Sidecar Composition Map were not checked, or the signature was not verified in full. Either elements of the document nest deeper than 256 levels and imferno stops reading there, so the ST 429-8 §5.9/§5.10 checks of a Packing List or the ST 2067-2 §6.9 and ST 2067-3 §6.1.17 checks of a CPL did not run; or part of the signature could not be verified: an algorithm imferno does not verify (it verifies Canonical XML 1.0, SHA-1 and SHA-256 digests, RSA-SHA256 and RSA-SHA1 signatures), a certificate that cannot be read or has no RSA key, or a document that cannot be canonicalized (an internal DTD subset, an entity other than the predefined ones). The detail says what was skipped. The report is not fully validated (is_fully_validated = false), and is_compliant is unaffected because nothing is known to be wrong.",
    example: Some("Skipped verifying part of the signature of Packing List 'PKL.xml'. Detail: the SignatureMethod http://www.w3.org/2001/04/xmldsig-more#rsa-sha512 is not one imferno supports"),
    editions: &[row(E::Current, "Package", Severity::Warning).reason(
        "Requirements went unchecked, so a clean report must not read as fully validated; it is not an Error because no requirement is known to be violated.",
    )],
};

/// A Marker Label uses a scope whose permitted values imferno does not know.
pub static MarkerLabelScopeNotValidated: Rule<E> = Rule {
    name: "MarkerLabelScopeNotValidated",
    category: Category::Metadata,
    description: "A Marker Label has a scope attribute that is not one of the standard-marker scopes of the applied ST 2067-3 edition (2016, 2020). Under those editions the scope determines the permitted Label values (§6.14.1.2), and imferno does not know the values of other scopes, so the Label was not checked. Under 2013 a Label of another scope is outside that edition (§6.14.2) and nothing is reported. The report is not fully validated; is_compliant is unaffected because nothing is known to be wrong.",
    example: Some("Skipped checking 1 Marker Label of this CPL: its scope http://example.com/markers is not one imferno knows."),
    editions: &[row(E::Current, "Cpl", Severity::Warning).reason(
        "A requirement went unchecked, so a clean report must not read as fully validated; it is not an Error because no requirement is known to be violated.",
    )],
};

/// The package spans several volumes (an Asset Map VolumeCount above 1,
/// the multi-volume form of ST 429-9:2007) and more than one was given:
/// they were read as one package.
pub static MultiVolumePackage: Rule<E> = Rule {
    name: "MultiVolumePackage",
    category: Category::Structure,
    description: "The package spans several volumes: its Asset Map gives a VolumeCount above 1, and imferno was given a folder that holds more than one of them, each a folder with the same Asset Map and a VOLINDEX.xml naming its Index (the multi-volume form of ST 429-9:2007, §5.4, §8, Annex A.4 and A.5). Each Chunk was read from the volume its VolumeIndex names, and an asset split into chunks (§7) was joined in the order of its ChunkList before its size, hash and MXF headers were checked. A volume is known by the Index in its VOLINDEX.xml, not by its folder name. Whether the edition of the package allows more than one volume or chunk is a separate finding: the ST 2067-2:2016 and 2020 delivery (ST 429-9:2014) allows one of each.",
    example: Some("The package spans 2 volumes; both were read as one package."),
    editions: &[row(E::Current, "Package", Severity::Info)],
};

/// The package spans several volumes and some of the volumes that hold its
/// assets were not given: those assets were not checked.
pub static VolumesNotGiven: Rule<E> = Rule {
    name: "VolumesNotGiven",
    category: Category::Structure,
    description: "The package spans several volumes (an Asset Map VolumeCount above 1), and assets of the Asset Map have chunks on volumes imferno was not given, or on a volume whose folder it did not read (two folders give its Index). Those assets were not checked (presence, size, hash, MXF headers), and are not reported missing one by one. Give the folder that holds every volume, one folder per volume, each with its ASSETMAP.xml and VOLINDEX.xml. The report is not fully validated (is_fully_validated = false); is_compliant is unaffected because nothing is known to be wrong.",
    example: Some("The package spans 2 volumes, but only volume 1 was given: 1 asset on volume 2 was not checked."),
    editions: &[row(E::Current, "Package", Severity::Info).reason(
        "A volume left out of the input is not a fault of the package, but what is on it went unchecked, so a clean report must not read as fully validated.",
    )],
};

/// The volumes of a multi-volume package do not fit together, or a folder
/// beside them was left out: two say the same Index, an Index is outside
/// the VolumeCount, a volume has no Volume Index, its Asset Map differs, a
/// Chunk names a volume outside the set, or a folder holds another package,
/// is a symbolic link, or is past the folders looked at.
pub static VolumeSetInconsistent: Rule<E> = Rule {
    name: "VolumeSetInconsistent",
    category: Category::Structure,
    description: "The volumes of a package that spans several volumes do not fit together, or a folder beside them was not read. Each such folder is named: two or more folders give the same Index in their VOLINDEX.xml (none of them is read, and that volume counts as not given), an Index is 0 or above the VolumeCount, a folder has no readable VOLINDEX.xml (the Basic Map Profile, ST 429-9:2007 A.5, has one on every volume), a volume's Asset Map is not the same document as that of the first volume read (A.4 has the same Asset Map on each volume), a Chunk has a VolumeIndex of 0 or above the VolumeCount, a folder beside the volumes holds another package or volume set or an Asset Map that cannot be read, a folder is a symbolic link (imferno does not follow it out of the folder it was given), or the folder holds more than 256 folders (the rest are not looked at). At most 10 of these are listed, the rest counted in one more. What is in a folder that is not read, and an asset with a chunk on a volume outside the set, is not checked. The report is not fully validated (is_fully_validated = false). Not an Error: no edition of ST 2067-2 refers to the multi-volume form of ST 429-9:2007, so imferno does not report it as a requirement.",
    example: Some("Folders 'vol2' and 'vol3' both say they are volume 2, so neither was read."),
    editions: &[row(E::Current, "Package", Severity::Warning).reason(
        "What the volume set holds is unclear, so part of it went unchecked; it is not an Error because no edition of ST 2067-2 applies the multi-volume form.",
    )],
};

/// The chunks of a segmented asset do not join into one file.
pub static ChunksNotJoined: Rule<E> = Rule {
    name: "ChunksNotJoined",
    category: Category::Asset,
    description: "An asset of the Asset Map is split into several chunks, but the chunks do not join into one file, so the asset as a whole was not checked (presence, size, hash, MXF headers). Chunks are the general structure of ST 429-9:2007 (§6.4, §7); its file-system Basic Map Profile (Annex A.6) does not segment assets, and ST 429-9:2014 allows one chunk only. The chunks are joined in the order of the ChunkList: each needs a Length, the first an Offset of 0 (or none), and each next one the Offset where the one before ends; a chunk's file must be as long as its Length. A gap, an overlap, an Offset or Length past the end, a file of another length, or more than 1024 chunks stops the join. With several volumes the asset is not read; in a package of one volume (VolumeCount 1) the file of the last chunk is read, as before chunks were joined, and the finding says so. At most 10 are listed, the rest counted in one more. The report is not fully validated (is_fully_validated = false).",
    example: Some("The 2 chunks of 'picture.mxf.aa' do not join into one file, so it was not checked."),
    editions: &[row(E::Current, "Package", Severity::Warning).reason(
        "The asset went unchecked as a whole, so a clean report must not read as fully validated; it is not an Error because no edition of ST 2067-2 applies the segmented form of ST 429-9:2007 (ST 429-9:2014 reports a ChunkList of more than one Chunk itself).",
    )],
};

/// Rules whose findings mean part of the input was not validated: any of
/// them in a report, also suppressed or demoted by the rules, clears
/// `ValidationReport::is_fully_validated`. A package or document that
/// failed to parse was not validated either.
pub static NOT_VALIDATED: &[&dyn AnyRule] = &[
    &VolumesNotGiven,
    &VolumeSetInconsistent,
    &ChunksNotJoined,
    &ExtensionSequenceNotValidated,
    &DiskChecksNotRun,
    &PackageChecksNotRun,
    &EssenceChecksNotRun,
    &MarkerLabelScopeNotValidated,
    &OplNotFullyValidated,
    &ApplicationNotFullyValidated,
    &SignatureNotValidated,
    &SequenceListUnreadable,
    &TrackFileIdentityNotValidated,
    &SupplementalTrackFilesNotValidated,
    &MxfFooterNotLocated,
    &EssenceContainerNotRecognised,
    &EncryptionNotFullyValidated,
    &EncryptedEssenceNotChecked,
    &CodestreamNotChecked,
    &IabFramesNotChecked,
    &TimedTextTimingNotChecked,
    &TimedTextDocumentNotChecked,
    &TimedTextImageNotRead,
    &TimedTextImageMissing,
    &ParseError,
    &PklParseError,
    &XmlAssetParseError,
    &CplUnparseable,
];

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &MultiVolumePackage,
    &VolumesNotGiven,
    &VolumeSetInconsistent,
    &ChunksNotJoined,
    &ExtensionSequenceNotValidated,
    &MarkerLabelScopeNotValidated,
    &OplNotFullyValidated,
    &SequenceListUnreadable,
    &TrackFileIdentityNotValidated,
    &SupplementalTrackFilesNotValidated,
    &EditionAssumed,
    &EditionConflict,
    &EditionPinned,
    &PinNotApplied,
    &DeliveryNotChecked,
    &DiskChecksNotRun,
    &PackageChecksNotRun,
    &DocumentTypeMismatch,
    &EssenceChecksNotRun,
    &OpenFailed,
    &PartitionPackParseFailed,
    &RegXmlConversionFailed,
    &MxfHeaderUnreadable,
    &MxfFooterNotLocated,
    &EssenceContainerNotRecognised,
    &EncryptionNotFullyValidated,
    &EncryptedEssenceNotChecked,
    &CodestreamNotChecked,
    &IabFramesNotChecked,
    &TimedTextTimingNotChecked,
    &TimedTextDocumentNotChecked,
    &TimedTextImageNotRead,
    &TimedTextImageMissing,
    &TimedTextImscVersionAssumed,
    &EssenceContainersDetected,
    &IoError,
    &UnreferencedAsset,
    &UnlistedEssence,
    &ParseError,
    &PklParseError,
    &XmlAssetParseError,
    &CplUnparseable,
    &XmlReadError,
    &ReadDirError,
    &DirEntryError,
    &PathTraversal,
    &ApplicationProfileNotValidated,
    &ApplicationNotFullyValidated,
    &SignatureNotValidated,
    &RuleNotInEdition,
];
