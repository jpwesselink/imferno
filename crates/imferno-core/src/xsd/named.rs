//! Named schema rules: an uppsala error as a rule of the standard that owns
//! the schema.
//!
//! A schema is one way a standard writes down its requirements. Each type
//! of a vendored schema has a rule per kind of error
//! (`ST2067-3/CompositionPlaylistTypeElementMissing`), generated into
//! [`crate::catalogue::xsd_named`]. An error is mapped to its rule by the
//! kind its message shows and the type it belongs to (uppsala's
//! `type_context`, from the patched fork behind feature `uppsala-patched`).
//! An error that cannot be mapped (an unknown message shape, no type, an
//! xmldsig island, a caller's own schema, or a build without the patched
//! uppsala) keeps one of the generic `XSD/*` rules.

use std::cell::OnceCell;
use std::collections::HashMap;

use uppsala::{Document, NodeId};

use crate::catalogue::xsd::XsdSchema;
use crate::catalogue::xsd_named::{self, XsdKind, XsdSource};
use crate::diagnostics::ValidationIssue;

/// A named schema finding reported in edition `edition` (a label of the
/// rule's spec, `"2020"`) instead of the edition of the vendored schema it
/// was checked against. Some later editions prescribe the same schema (the
/// ST 2067-2:2020 Annex J Packing List is the 2016 Annex K one; ST
/// 2067-21:2020, 2023 and 2026 declare MaxCLL and MaxFALL as 2016 does),
/// and a document does not say which of them it follows: the package's or
/// the Application's edition does. `None` when `issue` is not a named
/// schema rule or the rule has no row for `edition`.
pub fn in_edition(issue: &ValidationIssue, edition: &str) -> Option<ValidationIssue> {
    use crate::diagnostics::Category;
    if issue.category != Category::Schema || issue.rule.0.starts_with("XSD/") {
        return None;
    }
    issue.in_other_edition(edition)
}

/// The source that owns the types of `schema`, the schema of a whole
/// document.
pub(super) fn source_of(schema: XsdSchema) -> Option<XsdSource> {
    Some(match schema {
        XsdSchema::Cpl2013 => XsdSource::Cpl2013,
        XsdSchema::Cpl2016 => XsdSource::Cpl2016,
        XsdSchema::Cpl2020 => XsdSource::Cpl2020,
        XsdSchema::Pkl2016 => XsdSource::Pkl2016,
        XsdSchema::DciPkl2007 => XsdSource::DciPkl2007,
        XsdSchema::Scm2018 => XsdSource::Scm2018,
        XsdSchema::Opl2014 => XsdSource::Opl2014,
        XsdSchema::AssetMap2014 => XsdSource::Am2014,
        XsdSchema::Custom | XsdSchema::NoSchema => return None,
    })
}

/// The kind of schema error an uppsala message reports, if it is one of
/// the kinds the named rules have.
pub(super) fn kind_of(message: &str) -> Option<XsdKind> {
    let has = |s: &str| message.contains(s);
    if has("Expected at least")
        || has("Required element")
        || has("Expected one of the choice alternatives")
        || has("Sequence must occur at least")
    {
        Some(XsdKind::ElementMissing)
    } else if has("Unexpected element")
        || has("does not match any choice alternative")
        || has("should have empty content")
        || has("Duplicate element")
        || has("contain child elements")
        // An xsi:type the element's declared type does not allow: the
        // element, so typed, is not one the schema allows there.
        || has("is not derived from the declared element type")
    {
        Some(XsdKind::UnexpectedElement)
    } else if has("Required attribute") {
        Some(XsdKind::AttributeMissing)
    } else if message.starts_with("Attribute '") && has("is not allowed") {
        Some(XsdKind::UnexpectedAttribute)
    } else if has("does not match pattern")
        || has("is not a valid")
        || has("is not valid")
        || has("is not one of the allowed values")
        || message.starts_with("List has")
        || message.starts_with("Value length")
        || message.starts_with("Value '")
        || has("has fixed value")
    {
        Some(XsdKind::ValueInvalid)
    } else {
        None
    }
}

/// The type an error belongs to (the dcml types imferno inlines go by
/// their own names), or, outside any complex type, the element in error (a
/// global element of a simple type validated on its own).
#[cfg(feature = "uppsala-patched")]
fn context_of(err: &uppsala::ValidationError) -> Option<String> {
    match &err.type_context {
        Some(t) => Some(t.strip_prefix("ImfernoDcml").unwrap_or(t).to_string()),
        None => err.element_path.clone(),
    }
}

#[cfg(not(feature = "uppsala-patched"))]
fn context_of(_err: &uppsala::ValidationError) -> Option<String> {
    None
}

/// The validated document, to name the elements around an error.
pub(super) struct Instance<'d, 'a> {
    doc: &'d Document<'a>,
    src: &'d str,
    positions: OnceCell<HashMap<(usize, usize), NodeId>>,
}

impl<'d, 'a> Instance<'d, 'a> {
    pub(super) fn new(doc: &'d Document<'a>, src: &'d str) -> Self {
        Self {
            doc,
            src,
            positions: OnceCell::new(),
        }
    }

    /// The element that starts at `line`, `column`.
    fn element_at(&self, line: usize, column: usize) -> Option<NodeId> {
        self.positions
            .get_or_init(|| super::compose::element_positions(self.doc, self.src))
            .get(&(line, column))
            .copied()
    }

    /// The path from the root to the element that starts at `line`,
    /// `column` (`CompositionPlaylist/ExtensionProperties/X/Id`), with
    /// `[n]` on a step whose element has earlier siblings of the same name.
    pub(super) fn path_at(&self, line: usize, column: usize) -> Option<String> {
        let node = self.element_at(line, column)?;
        let mut steps = Vec::new();
        for n in std::iter::once(node).chain(self.doc.ancestors(node)) {
            let Some(e) = self.doc.element(n) else {
                continue;
            };
            let name = e.name.local_name.as_ref();
            let nth = 1 + self
                .doc
                .parent(n)
                .map(|p| {
                    self.doc
                        .children_iter(p)
                        .take_while(|&c| c != n)
                        .filter(|&c| {
                            self.doc
                                .element(c)
                                .is_some_and(|s| s.name.local_name.as_ref() == name)
                        })
                        .count()
                })
                .unwrap_or(0);
            steps.push(if nth > 1 {
                format!("{name}[{nth}]")
            } else {
                name.to_string()
            });
        }
        steps.reverse();
        Some(steps.join("/"))
    }

    fn name(&self, node: NodeId) -> Option<String> {
        self.doc
            .element(node)
            .map(|e| e.name.local_name.to_string())
    }
}

/// The text between the first pair of quotes of `message`, without a
/// `{namespace}`.
fn quoted(message: &str) -> Option<&str> {
    let rest = message.split_once('\'')?.1;
    let name = rest.split_once('\'')?.0;
    Some(name.rsplit_once('}').map_or(name, |(_, n)| n))
}

/// The plain sentence a named finding starts with.
fn message(
    kind: XsdKind,
    document: &str,
    err: &uppsala::ValidationError,
    context: &str,
    instance: Option<&Instance>,
) -> String {
    let at = match (instance, err.line, err.column) {
        (Some(i), Some(line), Some(column)) => i.element_at(line, column).map(|n| (i, n)),
        _ => None,
    };
    // The element at the error's position, and its parent.
    let here = at.and_then(|(i, n)| i.name(n));
    let parent = at.and_then(|(i, n)| i.doc.parent(n).and_then(|p| i.name(p)));
    let path = element_path(err);
    match kind {
        XsdKind::ElementMissing => {
            let holder = here.unwrap_or_else(|| context.to_string());
            if err.message.contains("matching wildcard") {
                format!("The {document}'s {holder} has no element where the schema requires one.")
            } else {
                let missing = path
                    .or_else(|| quoted(&err.message).map(str::to_string))
                    .unwrap_or_else(|| "element".to_string());
                format!("The {document}'s {holder} is missing the required element {missing}.")
            }
        }
        XsdKind::UnexpectedElement => {
            if err.message.contains("contain child elements")
                || err.message.contains("should have empty content")
            {
                let el = path.or(here).unwrap_or_else(|| context.to_string());
                format!("The {document}'s {el} has content the schema does not allow in it.")
            } else {
                let holder = parent.unwrap_or_else(|| context.to_string());
                let el = path
                    .or(here)
                    .or_else(|| quoted(&err.message).map(str::to_string))
                    .unwrap_or_else(|| "an element".to_string());
                format!("The {document}'s {holder} has an element {el} the schema does not allow there.")
            }
        }
        XsdKind::ValueInvalid => {
            let el = path.or(here).unwrap_or_else(|| context.to_string());
            format!("The {document}'s {el} has a value that is not of its type in the schema.")
        }
        XsdKind::AttributeMissing => {
            let el = here.or(path).unwrap_or_else(|| context.to_string());
            let attr = quoted(&err.message).unwrap_or("attribute");
            format!("The {document}'s {el} is missing the required attribute {attr}.")
        }
        XsdKind::UnexpectedAttribute => {
            let el = here.or(path).unwrap_or_else(|| context.to_string());
            let attr = quoted(&err.message).unwrap_or("attribute");
            format!("The {document}'s {el} has an attribute {attr} the schema does not declare.")
        }
    }
}

/// The named finding for `err`: the rule of the first of `sources` that
/// declares the error's type, with the plain message. `None` when the
/// error cannot be mapped (see the module docs).
pub(super) fn named_issue(
    err: &uppsala::ValidationError,
    sources: &[XsdSource],
    document: &str,
    instance: Option<&Instance>,
) -> Option<ValidationIssue> {
    let kind = kind_of(&err.message)?;
    let context = context_of(err)?;
    let text = message(kind, document, err, &context, instance);
    sources
        .iter()
        .find_map(|s| xsd_named::issue(*s, &context, kind, text.clone()))
}

#[cfg(feature = "uppsala-patched")]
fn element_path(err: &uppsala::ValidationError) -> Option<String> {
    err.element_path.clone().filter(|p| !p.is_empty())
}

#[cfg(not(feature = "uppsala-patched"))]
fn element_path(_err: &uppsala::ValidationError) -> Option<String> {
    None
}

#[cfg(all(test, feature = "uppsala-patched"))]
mod tests {
    use super::super::validate_cpl_text_as;
    use crate::catalogue::st2067_3::St2067_3Edition;
    use crate::cpl::CplNamespace;
    use crate::diagnostics::IssueSource;
    use crate::ValidationIssue;

    const NS: &str = "http://www.smpte-ra.org/schemas/2067-3/2016";
    const CC: &str = "http://www.smpte-ra.org/schemas/2067-2/2016";

    /// A schema-valid 2016 CPL with `body` in its segment's SequenceList
    /// and `extra` before its SegmentList.
    fn cpl(head: &str, sequences: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<CompositionPlaylist xmlns="{NS}" xmlns:cc="{CC}" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <Id>urn:uuid:00000000-0000-4000-8000-000000000001</Id>
  <IssueDate>2024-01-01T00:00:00Z</IssueDate>
  <ContentTitle>T</ContentTitle>
  {head}
  <SegmentList><Segment>
    <Id>urn:uuid:00000000-0000-4000-8000-000000000002</Id>
    <SequenceList>{sequences}</SequenceList>
  </Segment></SegmentList>
</CompositionPlaylist>"#
        )
    }

    const EDIT_RATE: &str = "<EditRate>24 1</EditRate>";

    fn validate(xml: &str) -> Vec<ValidationIssue> {
        validate_cpl_text_as(
            xml,
            &CplNamespace::Smpte2067_3_2016,
            None,
            Some(St2067_3Edition::V2016),
        )
    }

    /// The first finding of `xml`. (uppsala can report the elements after
    /// a missing or unexpected one too; those are named rules as well.)
    fn one(xml: &str) -> ValidationIssue {
        let issues = validate(xml);
        assert!(
            issues
                .iter()
                .all(|i| i.source == IssueSource::XsdLayer && !i.rule.0.starts_with("XSD/")),
            "{issues:#?}"
        );
        issues.into_iter().next().expect("a finding")
    }

    #[test]
    fn the_base_document_is_clean() {
        assert!(validate(&cpl(EDIT_RATE, "")).is_empty());
    }

    #[test]
    fn a_missing_element_is_a_rule_of_its_type() {
        let issue = one(&cpl("", ""));
        assert_eq!(
            issue.code,
            "ST2067-3:2016:5.1/CompositionPlaylistTypeElementMissing"
        );
        assert_eq!(
            issue.message,
            "The CPL's CompositionPlaylist is missing the required element EditRate."
        );
        assert_eq!(issue.source, IssueSource::XsdLayer);
        assert_eq!(
            issue.location.path.as_deref(),
            Some("CompositionPlaylist/EditRate")
        );
        assert_eq!(issue.location.line, Some(2));
        let detail = issue.detail.unwrap();
        assert!(detail.contains("'EditRate'"), "{detail}");
        assert!(detail.contains("(at line 2, column 1)"), "{detail}");
    }

    /// An anonymous type (SegmentList's) goes by its element's name.
    #[test]
    fn an_unexpected_element_in_an_anonymous_type() {
        let xml = cpl(EDIT_RATE, "").replace("</Segment>", "</Segment><Bogus/>");
        let issue = one(&xml);
        assert_eq!(issue.code, "ST2067-3:2016:5.1/SegmentListUnexpectedElement");
        assert_eq!(
            issue.message,
            "The CPL's SegmentList has an element Bogus the schema does not allow there."
        );
        assert_eq!(
            issue.location.path.as_deref(),
            Some("CompositionPlaylist/SegmentList/Bogus")
        );
    }

    /// A bad value of a simple-typed child is a rule of the parent's type.
    #[test]
    fn a_bad_value_is_a_rule_of_the_parent_type() {
        let xml = cpl(EDIT_RATE, "").replace("2024-01-01T00:00:00Z", "2024-01-01 00:00");
        let issue = one(&xml);
        assert_eq!(
            issue.code,
            "ST2067-3:2016:5.1/CompositionPlaylistTypeValueInvalid"
        );
        assert_eq!(
            issue.message,
            "The CPL's IssueDate has a value that is not of its type in the schema."
        );
        assert!(issue.detail.unwrap().contains("2024-01-01 00:00"));
    }

    #[test]
    fn a_missing_attribute_names_the_attribute() {
        let rating = "<LocaleList><Locale><ContentMaturityRatingList><ContentMaturityRating>\
            <Agency>urn:x</Agency><Rating>R</Rating><Audience>a</Audience>\
            </ContentMaturityRating></ContentMaturityRatingList></Locale></LocaleList>";
        let issue = one(&cpl(&format!("{EDIT_RATE}{rating}"), ""));
        assert_eq!(issue.code, "ST2067-3:2016:5.1/AudienceAttributeMissing");
        assert_eq!(
            issue.message,
            "The CPL's Audience is missing the required attribute scope."
        );
    }

    /// In a Core Constraints sequence, a type of the CPL schema is reported
    /// as an ST 2067-3 rule, a type of the ST 2067-2 schema as an ST 2067-2
    /// rule.
    #[test]
    fn core_constraints_islands_go_to_the_owner_of_the_type() {
        let sequence = |name: &str, extra: &str| {
            format!(
                "<cc:{name}><Id>urn:uuid:00000000-0000-4000-8000-000000000003</Id>\
                 <ResourceList><Resource xsi:type=\"TrackFileResourceType\">\
                 <Id>urn:uuid:00000000-0000-4000-8000-000000000004</Id>\
                 <IntrinsicDuration>24</IntrinsicDuration>\
                 <SourceEncoding>urn:uuid:00000000-0000-4000-8000-000000000005</SourceEncoding>\
                 <TrackFileId>urn:uuid:00000000-0000-4000-8000-000000000006</TrackFileId>\
                 </Resource></ResourceList>{extra}</cc:{name}>"
            )
        };
        // MainImageSequence (cpl:SequenceType) without its TrackId.
        let issue = one(&cpl(EDIT_RATE, &sequence("MainImageSequence", "")));
        assert_eq!(issue.code, "ST2067-3:2016:5.1/SequenceTypeElementMissing");
        assert_eq!(
            issue.message,
            "The CPL's MainImageSequence is missing the required element TrackId."
        );
        // CDPSequence (an anonymous ST 2067-2 type) without ParentTrackID.
        let cdp = sequence("CDPSequence", "").replace(
            "<ResourceList>",
            "<TrackId>urn:uuid:00000000-0000-4000-8000-000000000007</TrackId><ResourceList>",
        );
        let issue = one(&cpl(EDIT_RATE, &cdp));
        assert_eq!(issue.code, "ST2067-2:2016:4.1/CDPSequenceElementMissing");
        assert_eq!(
            issue.message,
            "The CPL's CDPSequence is missing the required element ParentTrackID."
        );
    }

    /// The xmldsig parts keep the generic rules.
    #[test]
    fn a_signer_fault_stays_a_generic_xsd_rule() {
        let signer = "<Signer><ds:Bogus xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\"/></Signer>";
        let xml = cpl(EDIT_RATE, "").replace("</SegmentList>", &format!("</SegmentList>{signer}"));
        let issues = validate(&xml);
        assert!(!issues.is_empty());
        assert!(
            issues.iter().all(|i| i.rule.0.starts_with("XSD/")),
            "{issues:#?}"
        );
    }

    /// An error of a caller's own schema keeps the generic rules.
    #[test]
    fn a_custom_schema_keeps_the_generic_rules() {
        let schema = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
            <xs:element name="r"><xs:complexType><xs:sequence>
                <xs:element name="a" type="xs:int"/>
            </xs:sequence></xs:complexType></xs:element>
        </xs:schema>"#;
        let issues = super::super::validate_against_schema("<r><a>x</a></r>", schema, None);
        assert_eq!(issues.len(), 1, "{issues:#?}");
        assert_eq!(issues[0].rule.0, "XSD/TypeInvalid");
    }
}
