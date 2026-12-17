//! Rule table: SMPTE ST 2067-3 (Composition Playlist).
//!
//! Every row checked against the text of its edition (C1/C4; 2020 rows C9).

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::Shall;
use crate::diagnostics::rule::{absent, checked, AnyRule, Rule, Spec};
use crate::diagnostics::{Category, Severity};

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 2067-3 (Composition Playlist) imferno knows.
    pub enum St2067_3Edition for Spec::St2067_3 {
        V2013 => "2013",
        V2016 => "2016",
        V2020 => "2020",
    }
}

type E = St2067_3Edition;

/// ContentKind uses an unrecognized value under the SMPTE scope.
pub static ContentKindUnknown: Rule<E> = Rule {
    name: "ContentKindUnknown",
    category: Category::Metadata,
    description: "ContentKind uses an unrecognized value under the SMPTE scope.",
    example: Some("<ContentKind>Banana</ContentKind>  <!-- default scope: Table 3 values only -->"),
    editions: &[
        checked(E::V2013, "6.1.8", Shall).interpret("'match' read as exact, case-sensitive comparison against the Table 3/4 tokens (the text does not define case-insensitive matching). ContentKindType extends xs:string, so whitespace around the value is part of it. At least one other validator does not check ContentKind values at all.", None),
        checked(E::V2016, "6.1.8", Shall).interpret("'match' read as exact, case-sensitive comparison against the Table 3/4 tokens (the text does not define case-insensitive matching). ContentKindType extends xs:string, so whitespace around the value is part of it. At least one other validator does not check ContentKind values at all.", None),
        checked(E::V2020, "6.1.8", Shall).interpret("'match' read as exact, case-sensitive comparison against the Table 3/4 tokens (the text does not define case-insensitive matching). ContentKindType extends xs:string, so whitespace around the value is part of it. At least one other validator does not check ContentKind values at all.", None),
    ],
};

/// SourceEncoding present but EssenceDescriptorList absent.
pub static SourceEncodingNoEssenceDescriptorList: Rule<E> = Rule {
    name: "SourceEncodingNoEssenceDescriptorList",
    category: Category::Reference,
    description: "SourceEncoding present but EssenceDescriptorList absent.",
    example: Some("<Resource><SourceEncoding>urn:uuid:…</SourceEncoding></Resource>  <!-- but the CPL has no <EssenceDescriptorList> -->"),
    editions: &[
        checked(E::V2013, "6.12.1", Shall),
        checked(E::V2016, "6.12.1", Shall),
        checked(E::V2020, "6.12.1", Shall),
    ],
};

/// SourceEncoding does not match any EssenceDescriptor Id.
pub static SourceEncodingUnresolved: Rule<E> = Rule {
    name: "SourceEncodingUnresolved",
    category: Category::Reference,
    description: "SourceEncoding does not match any EssenceDescriptor Id.",
    example: Some("<SourceEncoding>urn:uuid:aaaa…</SourceEncoding>  <!-- no EssenceDescriptor with that Id -->"),
    editions: &[
        checked(E::V2013, "6.12.1", Shall),
        checked(E::V2016, "6.12.1", Shall),
        checked(E::V2020, "6.12.1", Shall),
    ],
};

/// EssenceDescriptorList present but contains no descriptors.
pub static EssenceDescriptorListEmpty: Rule<E> = Rule {
    name: "EssenceDescriptorListEmpty",
    category: Category::Structure,
    description: "EssenceDescriptorList present but contains no descriptors.",
    example: Some("<EssenceDescriptorList></EssenceDescriptorList>"),
    editions: &[
        checked(E::V2013, "6.1", Shall),
        checked(E::V2016, "6.1", Shall),
        checked(E::V2020, "6.1", Shall),
    ],
};

/// ContentVersionList present but empty.
pub static ContentVersionListEmpty: Rule<E> = Rule {
    name: "ContentVersionListEmpty",
    category: Category::Structure,
    description: "ContentVersionList present but empty.",
    example: Some("<ContentVersionList></ContentVersionList>"),
    editions: &[
        checked(E::V2013, "6.1", Shall),
        checked(E::V2016, "6.1", Shall),
        checked(E::V2020, "6.1", Shall),
    ],
};

/// ContentVersion/Id is empty (shall be a URI).
pub static ContentVersionIdInvalid: Rule<E> = Rule {
    name: "ContentVersionIdInvalid",
    category: Category::Metadata,
    description: "ContentVersion/Id is empty (shall be a URI).",
    example: Some("<ContentVersion><Id></Id>…</ContentVersion>"),
    editions: &[
        checked(E::V2013, "6.8.1", Shall),
        checked(E::V2016, "6.8.1", Shall),
        checked(E::V2020, "6.8.1", Shall),
    ],
};

/// ContentVersion/LabelText is absent.
pub static ContentVersionLabelTextMissing: Rule<E> = Rule {
    name: "ContentVersionLabelTextMissing",
    category: Category::Metadata,
    description: "ContentVersion/LabelText is absent.",
    example: Some("<ContentVersion><Id>urn:uuid:…</Id></ContentVersion>  <!-- no <LabelText> -->"),
    editions: &[
        checked(E::V2013, "6.8", Shall),
        checked(E::V2016, "6.8", Shall),
        checked(E::V2020, "6.8", Shall),
    ],
};

/// Locale language tag does not conform to RFC 5646.
pub static LocaleLanguageTagInvalid: Rule<E> = Rule {
    name: "LocaleLanguageTagInvalid",
    category: Category::Metadata,
    description: "Locale language tag does not conform to RFC 5646.",
    example: Some("<Locale><LanguageList><Language>en_US</Language></LanguageList></Locale>  <!-- not RFC 5646: subtags are separated by '-' -->"),
    editions: &[
        checked(E::V2013, "6.5.2", Shall).interpret("Checks that the tag is well-formed per the RFC 5646 ABNF (Language-Tag, case-insensitive); whether its subtags are registered (a valid tag) is not checked.", None),
        checked(E::V2016, "6.5.2", Shall).interpret("Checks that the tag is well-formed per the RFC 5646 ABNF (Language-Tag, case-insensitive); whether its subtags are registered (a valid tag) is not checked.", None),
        checked(E::V2020, "6.5.2", Shall).interpret("Checks that the tag is well-formed per the RFC 5646 ABNF (Language-Tag, case-insensitive); whether its subtags are registered (a valid tag) is not checked.", None),
    ],
};

/// TrackId is not unique within a segment.
pub static TrackIdNotUnique: Rule<E> = Rule {
    name: "TrackIdNotUnique",
    category: Category::Structure,
    description: "TrackId is not unique within a segment.",
    example: Some("<Sequence><TrackId>urn:uuid:abc…</TrackId>…</Sequence><Sequence><TrackId>urn:uuid:abc…</TrackId>…</Sequence>  <!-- same TrackId in two sequences of one segment -->"),
    editions: &[
        checked(E::V2013, "6.9.3", Shall),
        checked(E::V2016, "6.9.3", Shall),
        checked(E::V2020, "6.9.3", Shall),
    ],
};

/// Marker offset exceeds the resource IntrinsicDuration.
pub static MarkerOffsetOutOfRange: Rule<E> = Rule {
    name: "MarkerOffsetOutOfRange",
    category: Category::Timing,
    description: "Marker offset exceeds the resource IntrinsicDuration.",
    example: Some("<Marker><Offset>120</Offset></Marker>  <!-- resource IntrinsicDuration=100 -->"),
    editions: &[
        checked(E::V2013, "6.13", Shall).interpret("The bound is IntrinsicDuration, inclusive (Offset == IntrinsicDuration passes); EntryPoint/SourceDuration do not constrain Offset.", None),
        checked(E::V2016, "6.13", Shall).interpret("The bound is IntrinsicDuration, inclusive (Offset == IntrinsicDuration passes); EntryPoint/SourceDuration do not constrain Offset.", None),
        checked(E::V2020, "6.13", Shall).interpret("The bound is IntrinsicDuration, inclusive (Offset == IntrinsicDuration passes); EntryPoint/SourceDuration do not constrain Offset.", None),
    ],
};

/// Marker label is not a recognized SMPTE standard value.
pub static MarkerLabelUnknown: Rule<E> = Rule {
    name: "MarkerLabelUnknown",
    category: Category::Metadata,
    description: "Marker label is not a recognized SMPTE standard value.",
    example: Some("<Marker><Label>NotARealMarker</Label></Marker>"),
    editions: &[
        checked(E::V2013, "6.14.2", Shall).interpret("Labels under the default scope must be in Table 19; other scopes are out of scope. Label is an xs:string, so whitespace around the value is part of it: \" FFOC \" is not FFOC.", None),
        checked(E::V2016, "6.14.1.2", Shall).interpret("The scope attribute shall determine the permissible values; under a standard-marker scope those are the Table 21 values. 'May be used' grants use of the listed values; it does not widen the permissible set (JP, strictest reading). Label is an xs:string, so whitespace around the value is part of it: \" FFOC \" is not FFOC.", None),
        checked(E::V2020, "6.14.1.2", Shall).interpret("The scope attribute shall determine the permissible values; under a standard-marker scope (2013, 2016, or the 2020 scope with FFEI/FFER/FFUN/LFEI/LFER/LFUN) those are the Table 21 values. 'May be used' grants use of the listed values; it does not widen the permissible set (JP, strictest reading). Label is an xs:string, so whitespace around the value is part of it: \" FFOC \" is not FFOC.", None),
    ],
};

/// All virtual tracks in a segment must span the same number of edit units.
pub static SegmentDuration: Rule<E> = Rule {
    name: "SegmentDuration",
    category: Category::Timing,
    description: "All virtual tracks in a segment must span the same number of edit units.",
    example: Some(
        "Segment with MainImageSequence duration = 24f and MainAudioSequence duration = 25f",
    ),
    editions: &[
        checked(E::V2013, "7.2", Shall),
        checked(E::V2016, "7.2", Shall),
        checked(E::V2020, "7.2", Shall),
    ],
};

/// No two ContentVersion elements shall have identical Id values.
pub static ContentVersionIdDuplicate: Rule<E> = Rule {
    name: "ContentVersionIdDuplicate",
    category: Category::Structure,
    description: "No two ContentVersion elements shall have identical Id values.",
    example: Some("<ContentVersion><Id>urn:uuid:a…</Id></ContentVersion><ContentVersion><Id>urn:uuid:a…</Id></ContentVersion>"),
    editions: &[
        checked(E::V2013, "6.1.9", Shall),
        checked(E::V2016, "6.1.9", Shall),
        checked(E::V2020, "6.1.9", Shall),
    ],
};

/// Sequence duration shall be an integer number of Composition Edit Units.
pub static SegmentDurationIntegerEditUnits: Rule<E> = Rule {
    name: "SegmentDurationIntegerEditUnits",
    category: Category::Timing,
    description: "Sequence duration shall be an integer number of Composition Edit Units.",
    example: Some("Sequence duration = 12.5 edit units (must be an integer multiple of the Composition Edit Unit)"),
    editions: &[
        checked(E::V2013, "7.3", Shall),
        checked(E::V2016, "7.3", Shall),
        checked(E::V2020, "7.3", Shall),
    ],
};

/// Duplicate Segment Id within the CPL.
pub static UniqueSegmentId: Rule<E> = Rule {
    name: "UniqueSegmentId",
    category: Category::Structure,
    description: "Duplicate Segment Id within the CPL.",
    example: Some("Two <Segment><Id>urn:uuid:abc…</Id></Segment> with the same Id"),
    editions: &[
        checked(E::V2013, "6.9.1", Shall),
        checked(E::V2016, "6.9.1", Shall),
        checked(E::V2020, "6.9.1", Shall),
    ],
};

/// Duplicate EssenceDescriptor Id within the CPL.
pub static UniqueEssenceDescriptorId: Rule<E> = Rule {
    name: "UniqueEssenceDescriptorId",
    category: Category::Structure,
    description: "Duplicate EssenceDescriptor Id within the CPL.",
    example: Some(
        "Two <EssenceDescriptor><Id>urn:uuid:abc…</Id></EssenceDescriptor> with the same Id",
    ),
    editions: &[
        checked(E::V2013, "6.7.1", Shall),
        checked(E::V2016, "6.7.1", Shall),
        checked(E::V2020, "6.7.1", Shall),
    ],
};

/// Duplicate Resource Id within the CPL.
pub static UniqueResourceId: Rule<E> = Rule {
    name: "UniqueResourceId",
    category: Category::Structure,
    description: "Duplicate Resource Id within the CPL.",
    example: Some("Two <Resource><Id>urn:uuid:abc…</Id></Resource> with the same Id"),
    editions: &[
        checked(E::V2013, "6.11.1", Shall),
        checked(E::V2016, "6.11.1", Shall),
        checked(E::V2020, "6.11.1", Shall).interpret("2020 allows two Resources with the same Id when they are identical; a duplicate Id is reported only when the Resources differ, compared on the raw Resource elements when the source XML is kept (names by namespace URI and local name, attributes sorted without namespace declarations, text with CDATA and character/predefined entity references resolved, trimmed; the Id case-insensitively), else as parsed (which omits content imferno does not parse). Values are compared lexically (01 is not 1) and QName values such as xsi:type are not resolved.", None),
    ],
};

/// EntryPoint shall be less than IntrinsicDuration.
pub static EntryPoint: Rule<E> = Rule {
    name: "EntryPoint",
    category: Category::Timing,
    description: "EntryPoint exceeds IntrinsicDuration, leaving no valid SourceDuration.",
    example: Some("<IntrinsicDuration>100</IntrinsicDuration><EntryPoint>150</EntryPoint>"),
    editions: &[
        checked(E::V2013, "6.11.6", Shall).interpret("Flags EntryPoint > IntrinsicDuration. EntryPoint == IntrinsicDuration is allowed: SourceDuration is then 0, which 6.11.6 permits.", None),
        checked(E::V2016, "6.11.6", Shall).interpret("Flags EntryPoint > IntrinsicDuration. EntryPoint == IntrinsicDuration is allowed: SourceDuration is then 0, which 6.11.6 permits.", None),
        checked(E::V2020, "6.11.6", Shall).interpret("Flags EntryPoint > IntrinsicDuration. EntryPoint == IntrinsicDuration is allowed: SourceDuration is then 0, which 6.11.6 permits.", None),
    ],
};

/// EntryPoint + SourceDuration exceeds IntrinsicDuration.
pub static ResourceDuration: Rule<E> = Rule {
    name: "ResourceDuration",
    category: Category::Timing,
    description: "EntryPoint + SourceDuration exceeds IntrinsicDuration.",
    example: Some("<IntrinsicDuration>100</IntrinsicDuration><EntryPoint>50</EntryPoint><SourceDuration>80</SourceDuration>  <!-- 50+80 > 100 -->"),
    editions: &[
        checked(E::V2013, "6.11.6", Shall),
        checked(E::V2016, "6.11.6", Shall),
        checked(E::V2020, "6.11.6", Shall),
    ],
};

/// RepeatCount shall be a positive integer.
pub static RepeatCount: Rule<E> = Rule {
    name: "RepeatCount",
    category: Category::Timing,
    description: "RepeatCount shall be a positive integer.",
    example: Some("<RepeatCount>0</RepeatCount>"),
    editions: &[
        checked(E::V2013, "6.11", Shall),
        checked(E::V2016, "6.11", Shall),
        checked(E::V2020, "6.11", Shall),
    ],
};

/// A non-marker resource is missing a TrackFileId.
pub static TrackFileId: Rule<E> = Rule {
    name: "TrackFileId",
    category: Category::Reference,
    description: "A non-marker resource is missing a TrackFileId.",
    example: Some("<Resource xsi:type=\"TrackFileResourceType\">…</Resource>  <!-- no <TrackFileId> child -->"),
    editions: &[
        checked(E::V2013, "6.12", Shall),
        checked(E::V2016, "6.12", Shall),
        checked(E::V2020, "6.12", Shall),
    ],
};

/// A non-marker resource is missing its SourceEncoding.
pub static SourceEncodingMissing: Rule<E> = Rule {
    name: "SourceEncodingMissing",
    category: Category::Reference,
    description: "A non-marker resource is missing its SourceEncoding (a required element of TrackFileResourceType).",
    example: Some("<Resource xsi:type=\"TrackFileResourceType\">…<TrackFileId>…</TrackFileId></Resource>  <!-- no <SourceEncoding> child -->"),
    editions: &[
        checked(E::V2013, "6.12", Shall),
        checked(E::V2016, "6.12", Shall),
        checked(E::V2020, "6.12", Shall),
    ],
};

/// A virtual track is missing from one or more segments.
pub static VirtualTrackContinuity: Rule<E> = Rule {
    name: "VirtualTrackContinuity",
    category: Category::Structure,
    description: "A virtual track (MarkerSequence included) is missing from one or more segments.",
    example: Some(
        "Two <Segment> entries, MainAudio track present in segment 0 but absent from segment 1",
    ),
    editions: &[
        checked(E::V2013, "6.9.3", Shall),
        checked(E::V2016, "6.9.3", Shall),
        checked(E::V2020, "6.9.3", Shall),
    ],
};

/// One TrackId used by Sequences of different kinds in different segments.
pub static VirtualTrackSequenceKind: Rule<E> = Rule {
    name: "VirtualTrackSequenceKind",
    category: Category::Structure,
    description: "Sequences with equal TrackId are of different kinds in different segments; they shall belong to one Virtual Track, of a single kind of essence.",
    example: Some(
        "TrackId urn:uuid:abc… on a SubtitlesSequence in segment 1 and on a MainAudioSequence in segment 2",
    ),
    editions: &[
        checked(E::V2013, "6.9.3", Shall).interpret("The kind of a Sequence is its element name (MainImageSequence, MarkerSequence, …); Extension Sequences imferno does not model are not checked.", None),
        checked(E::V2016, "6.9.3", Shall).interpret("The kind of a Sequence is its element name (MainImageSequence, MarkerSequence, …); Extension Sequences imferno does not model are not checked.", None),
        checked(E::V2020, "6.9.3", Shall).interpret("The kind of a Sequence is its element name (MainImageSequence, MarkerSequence, …); Extension Sequences imferno does not model are not checked.", None),
    ],
};

/// A SequenceList child (an Extension Sequence) is not of SequenceType.
pub static ExtensionSequenceNotSequenceType: Rule<E> = Rule {
    name: "ExtensionSequenceNotSequenceType",
    category: Category::Structure,
    description: "An element in SequenceList is not a Sequence derived from SequenceType: in the CPL namespace, its Id or TrackId (UUIDType) is missing or malformed, its ResourceList is missing or has no Resource, or a Resource lacks a UUIDType Id or a non-negative integer IntrinsicDuration.",
    example: Some("<imfsadm:MGASADMSignalSequence>…<Resource><Id>urn:uuid:…</Id><SourceEncoding>…</SourceEncoding></Resource>…  <!-- Resource without IntrinsicDuration -->"),
    editions: &[
        checked(E::V2013, "6.9.3", Shall).interpret(SEQUENCE_TYPE_READ, None),
        checked(E::V2016, "6.9.3", Shall).interpret(SEQUENCE_TYPE_READ, None),
        checked(E::V2020, "6.9.3", Shall).interpret(SEQUENCE_TYPE_READ, None),
    ],
};

const SEQUENCE_TYPE_READ: &str = "\"All Extension Sequences shall be derived, directly or indirectly, from SequenceType\" is read as a rule on the document; \"an implementation shall ignore any Extension Sequence from a namespace it does not recognize\" is a processing rule and does not exempt the document. Checked for the SequenceList children imferno does not model (Extension Sequences), on only the content SequenceType and BaseResourceType require (the same in 2013, 2016 and 2020), in the CPL namespace: Id and TrackId as dcml:UUIDType, a ResourceList with at least one Resource, and per Resource an Id (UUIDType) and an IntrinsicDuration (xs:nonNegativeInteger, any size). Everything else is ignored: elements of other namespaces added by a type derived by extension (also with local names such as Id, TrackId, KeyId or Marker), optional BaseResourceType fields and the fields of derived Resource types such as TrackFileResourceType, which the XSD pass checks where a schema is vendored. When the XSD pass validates the element against a vendored schema (e.g. an ST 2067-2 AncillaryDataSequence) and reports an error inside it, the element is not reported again here (one report per cause). A Sequence of SequenceType that imferno cannot read into its model is not reported here (ExtensionSequenceNotValidated says it was not validated). The element is kept either way: the SourceEncoding and TrackFileId values recovered from it only keep EssenceDescriptors and Track Files from being reported as unreferenced, never raise a finding.";

/// The Resources of one Sequence are of different xsi:types.
pub static ResourceTypeMixed: Rule<E> = Rule {
    name: "ResourceTypeMixed",
    category: Category::Structure,
    description: "The Resource elements of a Sequence are not all of the same type.",
    example: Some("<ResourceList><Resource xsi:type=\"TrackFileResourceType\">…</Resource><Resource xsi:type=\"x:OtherResourceType\">…</Resource></ResourceList>"),
    editions: &[
        checked(E::V2013, "6.10", Shall).interpret("Types are the xsi:type QNames resolved to namespace URI and local name; Resources without xsi:type, or whose prefix is unbound, are not compared. Extension Sequences imferno does not model are not checked.", None),
        checked(E::V2016, "6.10", Shall).interpret("Types are the xsi:type QNames resolved to namespace URI and local name; Resources without xsi:type, or whose prefix is unbound, are not compared. Extension Sequences imferno does not model are not checked.", None),
        checked(E::V2020, "6.10", Shall).interpret("Types are the xsi:type QNames resolved to namespace URI and local name; Resources without xsi:type, or whose prefix is unbound, are not compared. Extension Sequences imferno does not model are not checked.", None),
    ],
};

/// A MarkerSequence holds a Resource that is not a MarkerResourceType.
pub static MarkerSequenceResourceType: Rule<E> = Rule {
    name: "MarkerSequenceResourceType",
    category: Category::Structure,
    description: "A MarkerSequence holds a Resource that is not an instance of MarkerResourceType.",
    example: Some("<MarkerSequence>…<Resource xsi:type=\"TrackFileResourceType\">…</Resource>…</MarkerSequence>"),
    editions: &[
        checked(E::V2013, "6.9.3.1", Shall).interpret("Flags an xsi:type in the CPL namespace other than MarkerResourceType (that namespace defines no subclass of it). A type from another namespace may be a subclass and is not flagged.", None),
        checked(E::V2016, "6.9.3.1", Shall).interpret("Flags an xsi:type in the CPL namespace other than MarkerResourceType (that namespace defines no subclass of it). A type from another namespace may be a subclass and is not flagged.", None),
        checked(E::V2020, "6.9.3.1", Shall).interpret("Flags an xsi:type in the CPL namespace other than MarkerResourceType (that namespace defines no subclass of it). A type from another namespace may be a subclass and is not flagged.", None),
    ],
};

/// EssenceDescriptor present in EssenceDescriptorList but not referenced by any Resource.
pub static DanglingEssenceDescriptor: Rule<E> = Rule {
    name: "DanglingEssenceDescriptor",
    category: Category::Reference,
    description: "EssenceDescriptor present in EssenceDescriptorList but not referenced by any Resource.",
    example: Some("<EssenceDescriptor><Id>urn:uuid:abc…</Id></EssenceDescriptor>  <!-- no Resource references this Id -->"),
    editions: &[
        checked(E::V2013, "6.1.10.1", Shall).interpret("References from Extension Sequences (§6.9.3) count, also from Sequence kinds imferno does not model (e.g. ST 2067-203 MGASADMSignalSequence): §6.9.3's 'shall ignore' is not read as discarding their references.", None),
        checked(E::V2016, "6.1.10.1", Shall).interpret("References from Extension Sequences (§6.9.3) count, also from Sequence kinds imferno does not model (e.g. ST 2067-203 MGASADMSignalSequence): §6.9.3's 'shall ignore' is not read as discarding their references.", None),
        checked(E::V2020, "6.1.10.1", Shall).interpret("References from Extension Sequences (§6.9.3) count, also from Sequence kinds imferno does not model (e.g. ST 2067-203 MGASADMSignalSequence): §6.9.3's 'shall ignore' is not read as discarding their references.", None),
    ],
};

/// ContentTitle is empty.
pub static ContentTitleEmpty: Rule<E> = Rule {
    name: "ContentTitleEmpty",
    category: Category::Metadata,
    description: "ContentTitle is empty; it shall contain a human-readable title.",
    example: Some("<ContentTitle></ContentTitle>"),
    editions: &[
        checked(E::V2013, "6.1.7", Shall),
        checked(E::V2016, "6.1.7", Shall),
        checked(E::V2020, "6.1.7", Shall),
    ],
};

/// A Sequence has an empty ResourceList.
pub static ResourceListEmpty: Rule<E> = Rule {
    name: "ResourceListEmpty",
    category: Category::Structure,
    description: "A Sequence has an empty ResourceList; the SequenceType schema requires one or more Resource elements.",
    example: Some("<MainAudioSequence>…<ResourceList></ResourceList></MainAudioSequence>"),
    editions: &[
        checked(E::V2013, "6.10", Shall).interpret("Sequences sit in an xs:any lax slot, so the runtime XSD layer does not check Resource minOccurs; imferno does.", None),
        checked(E::V2016, "6.10", Shall).interpret("Sequences sit in an xs:any lax slot, so the runtime XSD layer does not check Resource minOccurs; imferno does.", None),
        checked(E::V2020, "6.10", Shall).interpret("Sequences sit in an xs:any lax slot, so the runtime XSD layer does not check Resource minOccurs; imferno does.", None),
    ],
};

/// The Packing List gives a CPL a media type other than text/xml.
pub static CplMediaType: Rule<E> = Rule {
    name: "CplMediaType",
    category: Category::Structure,
    description: "The Packing List Type of a Composition Playlist is not text/xml (§5.3).",
    example: Some("PKL <Asset> of CPL_….xml with <Type>application/xml</Type>"),
    editions: &[
        checked(E::V2013, "5.3", Shall).interpret("The Packing List Type element carries the MIME type of the asset (ST 429-8 6.5), so a CPL listed with another Type is declared with a media type other than text/xml.", None),
        checked(E::V2016, "5.3", Shall).interpret("The Packing List Type element carries the MIME type of the asset (ST 429-8 6.5), so a CPL listed with another Type is declared with a media type other than text/xml.", None),
        checked(E::V2020, "5.3", Shall).interpret("The Packing List Type element carries the MIME type of the asset (ST 429-8 6.5), so a CPL listed with another Type is declared with a media type other than text/xml.", None),
    ],
};

/// Two Sequences share an Id.
pub static UniqueSequenceId: Rule<E> = Rule {
    name: "UniqueSequenceId",
    category: Category::Structure,
    description: "Two Sequences share an Id; the Id shall uniquely identify the Sequence.",
    example: Some("<MainImageSequence><Id>urn:uuid:abc…</Id>…</MainImageSequence><MainAudioSequence><Id>urn:uuid:abc…</Id>…</MainAudioSequence>"),
    editions: &[
        checked(E::V2013, "6.10.1", Shall),
        checked(E::V2016, "6.10.1", Shall),
        checked(E::V2020, "6.10.1", Shall).interpret("2020 allows two Sequences with the same Id when they are identical; 'identical' is judged as for UniqueResourceId (raw Sequence elements compared by namespace URI and local name, attributes sorted, text resolved and trimmed, Ids case-insensitively), else on the parsed Sequences.", None),
    ],
};

/// Two ContentMaturityRating elements of one Locale name the same Agency.
pub static ContentMaturityRatingAgencyDuplicate: Rule<E> = Rule {
    name: "ContentMaturityRatingAgencyDuplicate",
    category: Category::Metadata,
    description: "Two ContentMaturityRating elements of one ContentMaturityRatingList have the same Agency.",
    example: Some("<ContentMaturityRating><Agency>http://www.mpaa.org/2003-ratings</Agency><Rating>R</Rating></ContentMaturityRating><ContentMaturityRating><Agency>http://www.mpaa.org/2003-ratings</Agency><Rating>PG-13</Rating></ContentMaturityRating>"),
    editions: &[
        checked(E::V2013, "6.5.4", Shall).interpret("Checked per ContentMaturityRatingList (one Locale), the list the sentence describes; Agency values are compared as written, after xs:anyURI whitespace collapsing.", None),
        checked(E::V2016, "6.5.4", Shall).interpret("Checked per ContentMaturityRatingList (one Locale), the list the sentence describes; Agency values are compared as written, after xs:anyURI whitespace collapsing.", None),
        checked(E::V2020, "6.5.4", Shall).interpret("Checked per ContentMaturityRatingList (one Locale), the list the sentence describes; Agency values are compared as written, after xs:anyURI whitespace collapsing.", None),
    ],
};

/// A ContentMaturityRating's Agency is empty.
pub static ContentMaturityRatingAgencyEmpty: Rule<E> = Rule {
    name: "ContentMaturityRatingAgencyEmpty",
    category: Category::Metadata,
    description: "A ContentMaturityRating has an empty Agency, which identifies no agency.",
    example: Some(
        "<ContentMaturityRating><Agency></Agency><Rating>R</Rating></ContentMaturityRating>",
    ),
    editions: &[
        checked(E::V2013, "6.6.1", Shall).interpret(AGENCY_EMPTY_READ, None),
        checked(E::V2016, "6.6.1", Shall).interpret(AGENCY_EMPTY_READ, None),
        checked(E::V2020, "6.6.1", Shall).interpret(AGENCY_EMPTY_READ, None),
    ],
};

const AGENCY_EMPTY_READ: &str = "\"The Agency element shall uniquely identify the agency issuing the rating\": an empty value (after xs:anyURI whitespace collapsing), which the schema type allows, identifies no agency. Whether a non-empty value identifies the agency is not checked: assignment and registration of Agency values are beyond the scope of the standard.";

/// Locale Region is not a region subtag.
pub static LocaleRegionInvalid: Rule<E> = Rule {
    name: "LocaleRegionInvalid",
    category: Category::Metadata,
    description: "Locale Region is not a region subtag (RFC 5646: 2ALPHA or 3DIGIT).",
    example: Some("<RegionList><Region>USA</Region></RegionList>  <!-- region subtags are 2 letters or 3 digits -->"),
    editions: &[
        checked(E::V2013, "6.5.3", Shall).interpret("Checks the region subtag syntax (2ALPHA / 3DIGIT, any case); membership of the IANA Language Subtag Registry is not checked.", None),
        checked(E::V2016, "6.5.3", Shall).interpret("Checks the region subtag syntax (2ALPHA / 3DIGIT, any case); membership of the IANA Language Subtag Registry is not checked.", None),
        checked(E::V2020, "6.5.3", Shall).interpret("Checks the region subtag syntax (2ALPHA / 3DIGIT, any case); membership of the IANA Language Subtag Registry is not checked.", None),
    ],
};

/// Signer present without Signature.
pub static SignerWithoutSignature: Rule<E> = Rule {
    name: "SignerWithoutSignature",
    category: Category::Reference,
    description: "The CPL has a Signer element but no Signature element.",
    example: Some("<Signer>…</Signer> as a child of <CompositionPlaylist>, with no <ds:Signature>"),
    editions: &[
        checked(E::V2013, "6.1.17", Shall),
        checked(E::V2016, "6.1.17", Shall),
        checked(E::V2020, "6.1.17", Shall),
    ],
};

/// Signature present without Signer.
pub static SignatureWithoutSigner: Rule<E> = Rule {
    name: "SignatureWithoutSigner",
    category: Category::Reference,
    description: "The CPL has a Signature element but no Signer element.",
    example: Some(
        "<ds:Signature>…</ds:Signature> as a child of <CompositionPlaylist>, with no <Signer>",
    ),
    editions: &[
        checked(E::V2013, "6.1.18", Shall),
        checked(E::V2016, "6.1.18", Shall),
        checked(E::V2020, "6.1.18", Shall),
    ],
};

/// A Resource has a Hash but no HashAlgorithm.
pub static HashAlgorithmMissing: Rule<E> = Rule {
    name: "HashAlgorithmMissing",
    category: Category::Structure,
    description: "A Resource has a Hash element but no HashAlgorithm element.",
    example: Some("<Resource>…<Hash>yCsx…=</Hash></Resource>  <!-- no <HashAlgorithm> -->"),
    editions: &[
        absent(E::V2013).verified(),
        checked(E::V2016, "6.12.4", Shall)
            .severity(Severity::Warning)
            .reason("No sentence of 2016 requires HashAlgorithm when a Hash is present: it is inferred from §6.12.4, so it is reported as a Warning, not an Error.")
            .interpret("Checked under §6.12.4, not §6.12.5: §6.12.4 computes the Hash with \"the algorithm specified by the HashAlgorithm element\", so a Hash without HashAlgorithm leaves the algorithm of §6.12.4 unnamed. §6.12.5 reads \"shall be present if the Hash algorithm is present\", which does not name the Hash element, so no presence requirement is stated.", None),
        checked(E::V2020, "6.12.5", Shall),
    ],
};

/// A Resource has a HashAlgorithm but no Hash.
pub static HashAlgorithmWithoutHash: Rule<E> = Rule {
    name: "HashAlgorithmWithoutHash",
    category: Category::Structure,
    description: "A Resource has a HashAlgorithm element but no Hash element.",
    example: Some("<Resource>…<HashAlgorithm Algorithm=\"http://www.w3.org/2000/09/xmldsig#sha1\"/></Resource>  <!-- no <Hash> -->"),
    editions: &[
        absent(E::V2013).verified(),
        absent(E::V2016).interpret("2016 §6.12.5 reads \"shall be present if the Hash algorithm is present, and shall be absent otherwise\". It does not name the Hash element: read as the HashAlgorithm element itself, the sentence requires nothing, so a HashAlgorithm without a Hash is not reported (a Hash without HashAlgorithm is, under §6.12.4: HashAlgorithmMissing).", None),
        checked(E::V2020, "6.12.5", Shall),
    ],
};

/// The Resource Hash does not match the track file.
pub static ResourceHashMismatch: Rule<E> = Rule {
    name: "ResourceHashMismatch",
    category: Category::Asset,
    description: "The Hash of a Resource does not match the digest of its track file.",
    example: Some("<Hash>AAAA…=</Hash> with HashAlgorithm xmldsig#sha1, while the SHA-1 of the track file is yCsx…="),
    editions: &[
        absent(E::V2013).interpret("2013 §6.12.4 names SHA-256 but \"the resulting 160-bit integer\" (SHA-1's length), so the digest a Hash should equal is not decided by the text; only its length is checked (ResourceHashLength).", None),
        checked(E::V2016, "6.12.4", Shall).interpret("Checked during hash verification, when the Resource has a HashAlgorithm and it is the algorithm of the track file's Packing List hash (the digest computed for the PKL check is reused).", None),
        checked(E::V2020, "6.12.4", Shall).interpret("Checked during hash verification, when the Resource has a HashAlgorithm and it is the algorithm of the track file's Packing List hash (the digest computed for the PKL check is reused).", None),
    ],
};

/// The 2013 Resource Hash is neither 160 nor 256 bits long.
pub static ResourceHashLength: Rule<E> = Rule {
    name: "ResourceHashLength",
    category: Category::Asset,
    description: "The Hash of a Resource decodes to a digest that is neither 160 bits (20 bytes) nor 256 bits (32 bytes) long, so it is neither a SHA-256 digest nor a 160-bit result (§6.12.4).",
    example: Some("<Hash>1B2M2Y8AsgTpgAmY7PhCfg==</Hash>  <!-- 16 bytes -->"),
    editions: &[
        checked(E::V2013, "6.12.4", Shall).interpret(HASH_2013, None),
        absent(E::V2016).verified(),
        absent(E::V2020).verified(),
    ],
};

const HASH_2013: &str = "2013 §6.12.4 names SHA-256 but \"the resulting 160-bit integer\" (SHA-256 gives 256 bits; 160 bits is SHA-1's length). Readings: the full SHA-256 digest (256 bits), or a 160-bit result. A Hash of any other length is wrong under every reading and is reported; one that is not Base64 at all is left to the schema. Which digest a Hash of 160 or 256 bits should equal is not decided by the text, so the value is not compared with the track file.";

/// The CPL declares a character encoding other than UTF-8.
pub static CplNotUtf8: Rule<E> = Rule {
    name: "CplNotUtf8",
    category: Category::Structure,
    description: "The CPL is not encoded in UTF-8: its bytes are not UTF-8 text, or its XML declaration names another encoding (§5.2).",
    example: Some("<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>"),
    editions: &[
        checked(E::V2013, "5.2", Shall).interpret(UTF8_READ, None),
        checked(E::V2016, "5.2", Shall).interpret(UTF8_READ, None),
        checked(E::V2020, "5.2", Shall).interpret(UTF8_READ, None),
    ],
};

const UTF8_READ: &str = "The encoding the CPL declares (XML 1.0 §4.3.3) is compared with UTF-8, ignoring case. A CPL in UTF-16 (recognised by its byte order mark, or by a first character '<' in UTF-16) is decoded, read and reported; a CPL whose bytes are otherwise not UTF-8 text is read with those bytes replaced and reported. Checked on a package read from a local folder.";

/// With X.509 certificates, the Signer does not hold one X509Data with one
/// X509IssuerSerial.
pub static SignerX509Data: Rule<E> = Rule {
    name: "SignerX509Data",
    category: Category::Structure,
    description: "X.509 certificates are used, but the Signer of the CPL does not hold exactly one X509Data element with exactly one X509IssuerSerial element (§6.1.17).",
    example: Some("<Signer><ds:X509Data><ds:X509SubjectName>CN=x</ds:X509SubjectName></ds:X509Data></Signer>  <!-- no X509IssuerSerial -->"),
    editions: &[
        checked(E::V2013, "6.1.17", Shall).interpret(X509_USED, None),
        checked(E::V2016, "6.1.17", Shall).interpret(X509_USED, None),
        checked(E::V2020, "6.1.17", Shall).interpret(X509_USED, None),
    ],
};

const X509_USED: &str = "X.509 certificates are taken to be used when the Signer or the KeyInfo of the Signature holds an X509Data element. Only the structure is checked; the certificate is not read.";

/// TimecodeRate is not the nearest integer of the rate the timecode runs at.
pub static TimecodeRateMismatch: Rule<E> = Rule {
    name: "TimecodeRateMismatch",
    category: Category::Timing,
    description: "TimecodeRate is not the nearest integer to the Composition Edit Rate, the frame rate the canonical synthetic timecode of Clause 8 counts (§6.2.1.2, Clause 8).",
    example: Some("<EditRate>24 1</EditRate> … <TimecodeRate>25</TimecodeRate>"),
    editions: &[
        checked(E::V2013, "6.2.1.2", Shall).severity(Severity::Warning).reason(TC_RATE_WHY).interpret(TC_RATE, None),
        checked(E::V2016, "6.2.1.2", Shall).severity(Severity::Warning).reason(TC_RATE_WHY).interpret(TC_RATE, None),
        checked(E::V2020, "6.2.1.2", Shall).severity(Severity::Warning).reason(TC_RATE_WHY).interpret(TC_RATE, None),
    ],
};

const TC_RATE_WHY: &str = "§6.2.1.2 does not state that TimecodeRate equals the rounded Composition Edit Rate; that is inferred from Clause 8, so it is reported as a Warning, not an Error.";

const TC_RATE: &str = "§6.2.1.2 only says TimecodeRate is the nearest integer frame rate of the timecode. The link to the Edit Rate is inferred from Clause 8, which makes the timecode advance once per Composition Edit Unit up to a TimecodeRate of 30, and once per pair of Edit Units above 30 up to 60 (ST 12-1 frame pairs); either way it counts the frames of the Composition Edit Rate, so TimecodeRate is the nearest integer to that rate (24000/1001 gives 24, 30000/1001 gives 30, 50 gives 50). Not checked when TimecodeRate is above 60 (Clause 8 defines no timecode there) or when the Edit Rate lies exactly halfway between two integers.";

/// TimecodeStartAddress has an hours or frames field out of range.
pub static TimecodeStartAddressOutOfRange: Rule<E> = Rule {
    name: "TimecodeStartAddressOutOfRange",
    category: Category::Timing,
    description: "The hours field of TimecodeStartAddress is above 23, or its frames field is not below the number of frame counts per second of the timecode: the starting value of the canonical synthetic timecode, an ST 12-1 timecode, is out of range (Clause 8).",
    example: Some("<TimecodeRate>24</TimecodeRate><TimecodeStartAddress>01:00:00:24</TimecodeStartAddress>"),
    editions: &[
        checked(E::V2013, "8", Shall).interpret(TC_ADDRESS, None),
        checked(E::V2016, "8", Shall).interpret(TC_ADDRESS, None),
        checked(E::V2020, "8", Shall).interpret(TC_ADDRESS, None),
    ],
};

const TC_ADDRESS: &str = "Clause 8 says the starting timecode value shall be TimecodeStartAddress and the timecode is one specified in ST 12-1, so the fields take the ranges of an ST 12-1 timecode (§6.3 only names the fields): hours 0 to 23; frames 0 to TimecodeRate - 1 up to a rate of 30, and 0 to half the rate (rounded up) - 1 above 30 up to 60, where the timecode counts frame pairs. The schema pattern already limits minutes and seconds to 59. Not checked above a TimecodeRate of 60 (Clause 8 defines no timecode there); drop-frame addresses that ST 12-1 skips are reported on their own (TimecodeStartAddressDropped, TimecodeStartAddressDroppedPair). ST 2067-3:2013 and :2016 cite ST 12-1:2008, ST 2067-3:2020 cites ST 12-1:2014; both editions of ST 12-1 give hours 00 to 23 (§5.2, §6.2 and §7.2). The frame-pair range above 30 is taken from Clause 8 of ST 2067-3 in every edition.";

/// A drop-frame TimecodeStartAddress at TimecodeRate 30 is a frame address
/// drop-frame counting skips.
pub static TimecodeStartAddressDropped: Rule<E> = Rule {
    name: "TimecodeStartAddressDropped",
    category: Category::Timing,
    description: "TimecodeDropFrame is true, TimecodeRate is 30 and TimecodeStartAddress is frame 00 or 01 of second 00 of a minute not divisible by 10: drop-frame counting leaves those frame numbers out, so no timecode starts there (Clause 8).",
    example: Some("<TimecodeDropFrame>true</TimecodeDropFrame><TimecodeRate>30</TimecodeRate><TimecodeStartAddress>01:01:00;00</TimecodeStartAddress>"),
    editions: &[
        checked(E::V2013, "8", Shall).interpret(TC_DROP_2008, None),
        checked(E::V2016, "8", Shall).interpret(TC_DROP_2008, None),
        checked(E::V2020, "8", Shall).interpret(TC_DROP, None),
    ],
};

const TC_DROP: &str = "Clause 8 makes the canonical synthetic timecode an ST 12-1 timecode whose drop-frame flag is TimecodeDropFrame, starting at TimecodeStartAddress, and up to a TimecodeRate of 30 counts it \"subject to the rules in SMPTE ST 12-1 regarding dropframe and non-dropframe counts\". ST 12-1:2014 §5.2.2 says frame numbers 00 and 01 shall be omitted at the start of each minute except minutes 00, 10, 20, 30, 40 and 50 (30-frame counting), so a drop-frame timecode has no such address to start at. ST 12-1 defines drop-frame counting only for 30-frame counting; at TimecodeRate 60 see TimecodeStartAddressDroppedPair.";

const TC_DROP_2008: &str = "Clause 8 makes the canonical synthetic timecode an ST 12-1 timecode whose drop-frame flag is TimecodeDropFrame, starting at TimecodeStartAddress, and up to a TimecodeRate of 30 counts it \"subject to the rules in SMPTE ST 12-1 regarding dropframe and non-dropframe counts\". This edition cites ST 12-1:2008, whose §5.2.2 says frame numbers 00 and 01 shall be omitted at the start of each minute except minutes 00, 10, 20, 30, 40 and 50 (30-frame counting), so a drop-frame timecode has no such address to start at. ST 12-1:2008 defines drop-frame counting only for 30-frame counting; at TimecodeRate 60 see TimecodeStartAddressDroppedPair.";

/// A drop-frame TimecodeStartAddress at TimecodeRate 60 is a frame pair
/// address drop-frame counting skips.
pub static TimecodeStartAddressDroppedPair: Rule<E> = Rule {
    name: "TimecodeStartAddressDroppedPair",
    category: Category::Timing,
    description: "TimecodeDropFrame is true, TimecodeRate is 60 and TimecodeStartAddress is frame pair 00 or 01 of second 00 of a minute not divisible by 10: drop-frame counting of frame pairs leaves those numbers out (Clause 8).",
    example: Some("<TimecodeDropFrame>true</TimecodeDropFrame><TimecodeRate>60</TimecodeRate><TimecodeStartAddress>01:01:00;01</TimecodeStartAddress>"),
    editions: &[
        checked(E::V2013, "8", Shall).severity(Severity::Warning).reason(TC_DROP_PAIR_WHY_2008).interpret(TC_DROP_PAIR_2008, None),
        checked(E::V2016, "8", Shall).severity(Severity::Warning).reason(TC_DROP_PAIR_WHY_2008).interpret(TC_DROP_PAIR_2008, None),
        checked(E::V2020, "8", Shall).severity(Severity::Warning).reason(TC_DROP_PAIR_WHY).interpret(TC_DROP_PAIR, None),
    ],
};

const TC_DROP_PAIR_WHY: &str = "Clause 8 ties only the count up to a TimecodeRate of 30 to the ST 12-1 drop-frame rules, and ST 12-1:2014 §5.2.2 says the same counting \"may\" be applied to the frame pairs of 60/1.001, so the skipped addresses at 60 are inferred, not stated: reported as a Warning, not an Error.";

const TC_DROP_PAIR: &str = "Above a TimecodeRate of 30 Clause 8 counts the timecode once per pair of Composition Edit Units, with the drop-frame flag set to TimecodeDropFrame. ST 12-1:2014 §5.2.2 omits frame numbers 00 and 01 at the start of each minute except minutes 00, 10, 20, 30, 40 and 50, and says that counting may be applied to the frame pairs of 60/1.001 frames per second; §8.3.1 sets the drop-frame flag when compensation as in §5.2.2 is performed. A drop-frame start address at frame pair 00 or 01 of such a minute is reported. Other rates above 30 (48, 50) have no drop-frame counting in ST 12-1 and are not checked.";

const TC_DROP_PAIR_WHY_2008: &str = "Clause 8 ties only the count up to a TimecodeRate of 30 to the ST 12-1 drop-frame rules, and ST 12-1:2008 §5.2.2 says the same counting \"may\" be applied to the frame pairs of 60/1.001, so the skipped addresses at 60 are inferred, not stated: reported as a Warning, not an Error.";

const TC_DROP_PAIR_2008: &str = "Above a TimecodeRate of 30 Clause 8 counts the timecode once per pair of Composition Edit Units, with the drop-frame flag set to TimecodeDropFrame. This edition cites ST 12-1:2008, whose §5.2.2 omits frame numbers 00 and 01 at the start of each minute except minutes 00, 10, 20, 30, 40 and 50, and says that counting may be applied to the frame pairs of 60/1.001 frames per second; its §8.3.1 sets the drop-frame flag when compensation as in §5.2.2 is performed. A drop-frame start address at frame pair 00 or 01 of such a minute is reported. Other rates above 30 (48, 50) have no drop-frame counting in ST 12-1:2008 (§6.2 and §7.2 rule it out for 25 and 24 frame counting) and are not checked.";

/// An encrypted Track File's Resource has no KeyId.
pub static KeyIdMissing: Rule<E> = Rule {
    name: "KeyIdMissing",
    category: Category::Reference,
    description: "A Track File is encrypted (its header lists the encrypted essence container, MXF-GC Frame-wrapped Encrypted Data, or its essence holds encrypted triplets), but a Resource that uses it has no KeyId (§6.12.3).",
    example: Some("<Resource xsi:type=\"TrackFileResourceType\">…<TrackFileId>urn:uuid:…</TrackFileId></Resource>  <!-- Track File encrypted, no <KeyId> -->"),
    editions: &[
        checked(E::V2013, "6.12.3", Shall).interpret(KEY_ID, None),
        checked(E::V2016, "6.12.3", Shall).interpret(KEY_ID, None),
        checked(E::V2020, "6.12.3", Shall).interpret(KEY_ID, None),
    ],
};

const KEY_ID: &str = "A Track File is taken to be encrypted when the Essence Containers batch of its header partition pack holds the MXF-GC Frame-wrapped Encrypted Data label (urn:smpte:ul:060e2b34.04010107.0d010301.020b0100, any version byte), or, when the header does not say so, when the first item of an essence partition is an ST 429-6 encrypted triplet (key 060e2b34.02040101.0d010301.027e0100, any version byte). Only the first item of each essence partition is read, not the essence item by item, so a Track File whose encrypted triplets all follow unencrypted items in their partition is not seen as encrypted. Track Files that are not in the package are not read.";

/// The digest of the CPL, without its Signature, differs from the DigestValue of the Signature: the CPL was changed after it was signed, so the signature does not apply to the entire CPL (§6.1.18).
pub static SignatureDigestMismatch: Rule<E> = Rule {
    name: "SignatureDigestMismatch",
    category: Category::Security,
    description: "The digest of the CPL, without its Signature, differs from the DigestValue of the Signature: the CPL was changed after it was signed, so the signature does not apply to the entire CPL (§6.1.18).",
    example: Some("<Annotation> edited after signing: DigestValue 545I… but the document digests to 8Kd2…"),
    editions: &[
        checked(E::V2013, "6.1.18", Shall).interpret("The signature is verified as W3C XML Signature core validation specifies: Canonical XML 1.0 of the document without its Signature (the enveloped-signature transform) digested with the DigestMethod, and the SignatureValue checked with the RSA key of the signer's certificate in KeyInfo. Digests SHA-1 and SHA-256 and signature methods RSA-SHA256 and RSA-SHA1 are verified; a signature with another algorithm, or one whose certificates cannot be read, is not verified (imferno/SignatureNotValidated).", None),
        checked(E::V2016, "6.1.18", Shall).interpret("The signature is verified as W3C XML Signature core validation specifies: Canonical XML 1.0 of the document without its Signature (the enveloped-signature transform) digested with the DigestMethod, and the SignatureValue checked with the RSA key of the signer's certificate in KeyInfo. Digests SHA-1 and SHA-256 and signature methods RSA-SHA256 and RSA-SHA1 are verified; a signature with another algorithm, or one whose certificates cannot be read, is not verified (imferno/SignatureNotValidated).", None),
        checked(E::V2020, "6.1.18", Shall).interpret("The signature is verified as W3C XML Signature core validation specifies: Canonical XML 1.0 of the document without its Signature (the enveloped-signature transform) digested with the DigestMethod, and the SignatureValue checked with the RSA key of the signer's certificate in KeyInfo. Digests SHA-1 and SHA-256 and signature methods RSA-SHA256 and RSA-SHA1 are verified; a signature with another algorithm, or one whose certificates cannot be read, is not verified (imferno/SignatureNotValidated).", None),
    ],
};

/// The SignatureValue of the CPL does not verify with the key of the signer's certificate: the signature does not authenticate the CPL (§6.1.18).
pub static SignatureValueInvalid: Rule<E> = Rule {
    name: "SignatureValueInvalid",
    category: Category::Security,
    description: "The SignatureValue of the CPL does not verify with the key of the signer's certificate: the signature does not authenticate the CPL (§6.1.18).",
    example: Some("SignatureValue made with another key than the one of the certificate in KeyInfo"),
    editions: &[
        checked(E::V2013, "6.1.18", Shall).interpret("The signature is verified as W3C XML Signature core validation specifies: Canonical XML 1.0 of the document without its Signature (the enveloped-signature transform) digested with the DigestMethod, and the SignatureValue checked with the RSA key of the signer's certificate in KeyInfo. Digests SHA-1 and SHA-256 and signature methods RSA-SHA256 and RSA-SHA1 are verified; a signature with another algorithm, or one whose certificates cannot be read, is not verified (imferno/SignatureNotValidated).", None),
        checked(E::V2016, "6.1.18", Shall).interpret("The signature is verified as W3C XML Signature core validation specifies: Canonical XML 1.0 of the document without its Signature (the enveloped-signature transform) digested with the DigestMethod, and the SignatureValue checked with the RSA key of the signer's certificate in KeyInfo. Digests SHA-1 and SHA-256 and signature methods RSA-SHA256 and RSA-SHA1 are verified; a signature with another algorithm, or one whose certificates cannot be read, is not verified (imferno/SignatureNotValidated).", None),
        checked(E::V2020, "6.1.18", Shall).interpret("The signature is verified as W3C XML Signature core validation specifies: Canonical XML 1.0 of the document without its Signature (the enveloped-signature transform) digested with the DigestMethod, and the SignatureValue checked with the RSA key of the signer's certificate in KeyInfo. Digests SHA-1 and SHA-256 and signature methods RSA-SHA256 and RSA-SHA1 are verified; a signature with another algorithm, or one whose certificates cannot be read, is not verified (imferno/SignatureNotValidated).", None),
    ],
};

/// The Signer of the CPL does not identify the entity that signed it: its X509IssuerSerial names no certificate of KeyInfo, or one whose key does not verify the signature (§6.1.17).
pub static SignerNotSigningCertificate: Rule<E> = Rule {
    name: "SignerNotSigningCertificate",
    category: Category::Security,
    description: "The Signer of the CPL does not identify the entity that signed it: its X509IssuerSerial names no certificate of KeyInfo, or one whose key does not verify the signature (§6.1.17).",
    example: Some("<Signer> names the root certificate; the signer's certificate made the signature"),
    editions: &[
        checked(E::V2013, "6.1.17", Shall).interpret("The Signer's X509IssuerSerial shall name a certificate of KeyInfo, and that certificate's key shall verify the SignatureValue.", None),
        checked(E::V2016, "6.1.17", Shall).interpret("The Signer's X509IssuerSerial shall name a certificate of KeyInfo, and that certificate's key shall verify the SignatureValue.", None),
        checked(E::V2020, "6.1.17", Shall).interpret("The Signer's X509IssuerSerial shall name a certificate of KeyInfo, and that certificate's key shall verify the SignatureValue.", None),
    ],
};

/// The Composition Edit Rate is zero, so a Composition Edit Unit has no duration.
pub static CompositionEditRateZero: Rule<E> = Rule {
    name: "CompositionEditRateZero",
    category: Category::Timing,
    description: "The Composition Edit Rate is zero: a Composition Edit Unit lasts 1 / Composition Edit Rate (§6.1.12), and zero has no inverse.",
    example: Some("<EditRate>0 1</EditRate>"),
    editions: &[
        checked(E::V2013, "6.1.12", Shall).interpret(RATE_ZERO, None),
        checked(E::V2016, "6.1.12", Shall).interpret(RATE_ZERO, None),
        checked(E::V2020, "6.1.12", Shall).interpret(RATE_ZERO, None),
    ],
};

/// A Resource Edit Rate is zero, so its Edit Unit has no duration.
pub static ResourceEditRateZero: Rule<E> = Rule {
    name: "ResourceEditRateZero",
    category: Category::Timing,
    description: "The EditRate of a Resource is zero: a Resource Edit Unit lasts 1 / Resource Edit Rate (§6.11.3), and zero has no inverse.",
    example: Some("<Resource>…<EditRate>0 1001</EditRate>…</Resource>"),
    editions: &[
        checked(E::V2013, "6.11.3", Shall).interpret(RATE_ZERO, None),
        checked(E::V2016, "6.11.3", Shall).interpret(RATE_ZERO, None),
        checked(E::V2020, "6.11.3", Shall).interpret(RATE_ZERO, None),
    ],
};

const RATE_ZERO: &str = "The text sets the duration of an Edit Unit to the multiplicative inverse of the Edit Rate, which does not exist for a rate of zero. The schema type (ST 433 RationalType) already rejects a zero denominator and allows a zero numerator, so only a zero numerator is reported here. A Resource without EditRate takes the Composition Edit Rate (§6.11.3) and is reported only through the Composition Edit Rate. Resources of every Sequence read into the model are checked: the modelled Sequences, Marker Sequences and Extension Sequences; an Extension Sequence that could not be read is not.";

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &SignatureDigestMismatch,
    &SignatureValueInvalid,
    &SignerNotSigningCertificate,
    &ContentTitleEmpty,
    &ResourceListEmpty,
    &ContentKindUnknown,
    &SourceEncodingNoEssenceDescriptorList,
    &SourceEncodingUnresolved,
    &EssenceDescriptorListEmpty,
    &ContentVersionListEmpty,
    &ContentVersionIdInvalid,
    &ContentVersionLabelTextMissing,
    &LocaleLanguageTagInvalid,
    &TrackIdNotUnique,
    &MarkerOffsetOutOfRange,
    &MarkerLabelUnknown,
    &SegmentDuration,
    &ContentVersionIdDuplicate,
    &SegmentDurationIntegerEditUnits,
    &UniqueSegmentId,
    &UniqueEssenceDescriptorId,
    &UniqueResourceId,
    &EntryPoint,
    &ResourceDuration,
    &RepeatCount,
    &TrackFileId,
    &SourceEncodingMissing,
    &VirtualTrackContinuity,
    &VirtualTrackSequenceKind,
    &ExtensionSequenceNotSequenceType,
    &ResourceTypeMixed,
    &MarkerSequenceResourceType,
    &DanglingEssenceDescriptor,
    &CplMediaType,
    &UniqueSequenceId,
    &ContentMaturityRatingAgencyDuplicate,
    &ContentMaturityRatingAgencyEmpty,
    &LocaleRegionInvalid,
    &SignerWithoutSignature,
    &SignatureWithoutSigner,
    &HashAlgorithmMissing,
    &HashAlgorithmWithoutHash,
    &ResourceHashMismatch,
    &ResourceHashLength,
    &CplNotUtf8,
    &SignerX509Data,
    &TimecodeRateMismatch,
    &TimecodeStartAddressOutOfRange,
    &TimecodeStartAddressDropped,
    &TimecodeStartAddressDroppedPair,
    &KeyIdMissing,
    &CompositionEditRateZero,
    &ResourceEditRateZero,
];
