//! The macro schemas of an OPL: ST 2067-101, ST 2067-102 and ST 2067-103.
//!
//! A `Macro` of an OPL is declared as the abstract `opl:MacroType`; the
//! instance names its concrete type with `xsi:type` (`ism:ImageScaleMacroType`),
//! declared by the schema of another namespace, and that type's content can
//! name further types the same way (a Lanczos `Algorithm`, a `FillColor` of
//! ST 2067-102). uppsala resolves only one namespace from memory, so each
//! macro is validated on its own, as an island (see the `compose` module):
//!
//! 1. The macro's type namespace picks a set of schemas, one per edition of
//!    ST 2067-101 and one for ST 2067-103. A namespace of no set keeps the
//!    primary pass's outcome: the type is listed as not checked.
//! 2. The schemas of the set whose namespaces the macro uses (its elements
//!    and `xsi:type`s), with the schemas they import, are merged into the
//!    OPL schema, each re-targeted to the OPL namespace, with a global
//!    `Macro` element of type `opl:MacroType`.
//! 3. The `Macro` element is cut out with those namespaces rebound to the OPL
//!    namespace and validated against that merged schema.
//!
//! A merged schema holds the schemas of one edition only, and only those
//! one macro uses: ST 2067-102:2014 and 2017 declare the same type names,
//! and no crop macro uses both.
//!
//! The editions: each edition of ST 2067-101 has its own namespaces. ST
//! 2067-102:2017 and 2022 share theirs; the types of 2017 derive from the
//! ColorEncodingType of ST 2067-101:2014, those of 2022 from that of
//! ST 2067-101:2018, so a FillColor type in that namespace is the 2017 one
//! in a 2014 crop and the 2022 one in a 2018 crop. ST 2067-103:2014 and 2021
//! share a namespace and declare the same; the 2014 element is used and a
//! finding is moved to the edition the OPL follows (see
//! [`super::validate_opl_xml`]).

use uppsala::{Document, NodeId};

use super::compose::{self, Island, LineIndex};
use crate::catalogue::xsd::XsdSchema;
use crate::catalogue::xsd_named::XsdSource;
use crate::diagnostics::ValidationIssue;

const OPL_NS: &str = "http://www.smpte-ra.org/schemas/2067-100/2014";
const XSI_NS: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// One macro schema.
struct MacroSchema {
    /// The namespace documents use.
    ns: &'static str,
    /// The target namespace the schema declares. ST 2067-101:2014's
    /// pixel-decoder element (as Table 2 of the standard) puts a space in
    /// front of the URI; documents use it without.
    tns: &'static str,
    xsd: &'static str,
    /// Namespaces (`ns`) of other schemas of the set this one imports.
    imports: &'static [&'static str],
    /// It declares macro types: a `Macro` of a type in `ns` picks this set.
    macros: bool,
    source: Option<XsdSource>,
}

const SCALE_14: &str = "http://www.smpte-ra.org/schemas/2067-101/2014/scale-macro";
const CS_14: &str = "http://www.smpte-ra.org/schemas/2067-101/2014/color-schemes";
const SCALE_18: &str = "http://www.smpte-ra.org/ns/2067-101/2018/scale-macro";
const CS_18: &str = "http://www.smpte-ra.org/ns/2067-101/2018/color-schemes";
const S102_14: &str = "http://www.smpte-ra.org/schemas/2067-102/2014";
const S102_17: &str = "http://www.smpte-ra.org/schemas/2067-102/2017";
const S103: &str = "http://www.smpte-ra.org/schemas/2067-103/2014";

/// ST 2067-101:2014 with the ST 2067-102 editions built on it (2014, 2017).
const SET_101_2014: &[MacroSchema] = &[
    MacroSchema {
        ns: SCALE_14,
        tns: SCALE_14,
        xsd: super::ST2067_101D_2014_XSD,
        imports: &[],
        macros: true,
        source: Some(XsdSource::Scale2014),
    },
    MacroSchema {
        ns: "http://www.smpte-ra.org/schemas/2067-101/2014/lanczos",
        tns: "http://www.smpte-ra.org/schemas/2067-101/2014/lanczos",
        xsd: super::ST2067_101A_2014_XSD,
        imports: &[SCALE_14],
        macros: false,
        source: Some(XsdSource::Lanczos2014),
    },
    MacroSchema {
        ns: "http://www.smpte-ra.org/schemas/2067-101/2014/pixel-decoder",
        tns: " http://www.smpte-ra.org/schemas/2067-101/2014/pixel-decoder",
        xsd: super::ST2067_101B_2014_XSD,
        imports: &[],
        macros: true,
        source: Some(XsdSource::PixelDecoder2014),
    },
    MacroSchema {
        ns: "http://www.smpte-ra.org/schemas/2067-101/2014/pixel-encoder",
        tns: "http://www.smpte-ra.org/schemas/2067-101/2014/pixel-encoder",
        xsd: super::ST2067_101C_2014_XSD,
        imports: &[],
        macros: true,
        source: Some(XsdSource::PixelEncoder2014),
    },
    MacroSchema {
        ns: CS_14,
        tns: CS_14,
        xsd: super::ST2067_101E_2014_XSD,
        imports: &[],
        macros: false,
        source: None,
    },
    MacroSchema {
        ns: "http://www.smpte-ra.org/schemas/2067-101/2014/crop-macro",
        tns: "http://www.smpte-ra.org/schemas/2067-101/2014/crop-macro",
        xsd: super::ST2067_101F_2014_XSD,
        imports: &[CS_14],
        macros: true,
        source: Some(XsdSource::Crop2014),
    },
    MacroSchema {
        ns: S102_14,
        tns: S102_14,
        xsd: super::ST2067_102A_2014_XSD,
        imports: &[CS_14],
        macros: false,
        source: Some(XsdSource::Colors2014),
    },
    MacroSchema {
        ns: S102_17,
        tns: S102_17,
        xsd: super::ST2067_102A_2017_XSD,
        imports: &[CS_14],
        macros: false,
        source: Some(XsdSource::Colors2017),
    },
];

/// ST 2067-101:2018 with the ST 2067-102 edition built on it (2022).
const SET_101_2018: &[MacroSchema] = &[
    MacroSchema {
        ns: SCALE_18,
        tns: SCALE_18,
        xsd: super::ST2067_101D_2018_XSD,
        imports: &[],
        macros: true,
        source: Some(XsdSource::Scale2018),
    },
    MacroSchema {
        ns: "http://www.smpte-ra.org/ns/2067-101/2018/lanczos",
        tns: "http://www.smpte-ra.org/ns/2067-101/2018/lanczos",
        xsd: super::ST2067_101A_2018_XSD,
        imports: &[SCALE_18],
        macros: false,
        source: Some(XsdSource::Lanczos2018),
    },
    MacroSchema {
        ns: "http://www.smpte-ra.org/ns/2067-101/2018/pixel-decoder",
        tns: "http://www.smpte-ra.org/ns/2067-101/2018/pixel-decoder",
        xsd: super::ST2067_101B_2018_XSD,
        imports: &[],
        macros: true,
        source: Some(XsdSource::PixelDecoder2018),
    },
    MacroSchema {
        ns: "http://www.smpte-ra.org/ns/2067-101/2018/pixel-encoder",
        tns: "http://www.smpte-ra.org/ns/2067-101/2018/pixel-encoder",
        xsd: super::ST2067_101C_2018_XSD,
        imports: &[],
        macros: true,
        source: Some(XsdSource::PixelEncoder2018),
    },
    MacroSchema {
        ns: CS_18,
        tns: CS_18,
        xsd: super::ST2067_101E_2018_XSD,
        imports: &[],
        macros: false,
        source: None,
    },
    MacroSchema {
        ns: "http://www.smpte-ra.org/ns/2067-101/2018/crop-macro",
        tns: "http://www.smpte-ra.org/ns/2067-101/2018/crop-macro",
        xsd: super::ST2067_101F_2018_XSD,
        imports: &[CS_18],
        macros: true,
        source: Some(XsdSource::Crop2018),
    },
    MacroSchema {
        ns: S102_17,
        tns: S102_17,
        xsd: super::ST2067_102A_2022_XSD,
        imports: &[CS_18],
        macros: false,
        source: Some(XsdSource::Colors2022),
    },
];

/// ST 2067-103 (the 2014 element; 2021 declares the same).
const SET_103: &[MacroSchema] = &[MacroSchema {
    ns: S103,
    tns: S103,
    xsd: super::ST2067_103B_2014_XSD,
    imports: &[],
    macros: true,
    source: Some(XsdSource::AudioRouting2014),
}];

const SETS: &[&[MacroSchema]] = &[SET_101_2014, SET_101_2018, SET_103];

/// A compiled merged schema: the set and the schemas of it merged.
struct Compiled {
    set: usize,
    members: Vec<usize>,
    /// The schema text and its validator.
    schema: Result<(String, uppsala::XsdValidator), String>,
}

/// What the macro pass found.
pub(super) struct Outcome {
    pub issues: Vec<ValidationIssue>,
    /// Namespaces whose types were validated (no longer "not checked").
    pub validated: Vec<&'static str>,
    /// `{ns}T` names of `xsi:type`s inside a macro that no schema has.
    pub unchecked: Vec<String>,
}

/// Validate every `Macro` of the OPL `doc` (parsed from `src`) whose type
/// belongs to a macro schema imferno has.
pub(super) fn validate(src: &str, doc: &Document, primary_xsd: &str) -> Outcome {
    let mut out = Outcome {
        issues: Vec::new(),
        validated: Vec::new(),
        unchecked: Vec::new(),
    };
    let Some(root) = doc.document_element() else {
        return out;
    };
    let macros: Vec<NodeId> = doc
        .children_iter(root)
        .filter(|&n| is(doc, n, "MacroList"))
        .flat_map(|list| doc.children_iter(list).filter(|&n| is(doc, n, "Macro")))
        .collect();
    if macros.is_empty() {
        return out;
    }
    let lines = LineIndex::new(src);
    let instance = super::named::Instance::new(doc, src);
    let mut compiled: Vec<Compiled> = Vec::new();
    for node in macros {
        let Some(type_ns) = xsi_type_ns(doc, node) else {
            continue;
        };
        let Some((set_at, set)) = SETS
            .iter()
            .enumerate()
            .find(|(_, s)| s.iter().any(|m| m.macros && m.ns == type_ns))
        else {
            continue;
        };
        let members = members(doc, node, set);
        let schema = match compiled
            .iter()
            .position(|c| c.set == set_at && c.members == members)
        {
            Some(at) => at,
            None => {
                compiled.push(Compiled {
                    set: set_at,
                    schema: merged_schema(primary_xsd, set, &members).and_then(|text| {
                        let validator = compose::compile_validator(&text)?;
                        Ok((text, validator))
                    }),
                    members: members.clone(),
                });
                compiled.len() - 1
            }
        };
        let (schema_text, validator) = match &compiled[schema].schema {
            Ok((text, v)) => (text, v),
            Err(e) => {
                out.issues.push(
                    ValidationIssue::from_rule(
                        &crate::catalogue::xsd::ValidationAborted,
                        XsdSchema::Opl2014,
                        "Skipped part of the schema check: imferno could not load the schema for it.",
                    )
                    .with_detail(format!("Schema for {type_ns}: {e}")),
                );
                continue;
            }
        };
        for &m in &members {
            if !out.validated.contains(&set[m].ns) {
                out.validated.push(set[m].ns);
            }
        }
        let collapse: Vec<(&str, &str)> = members.iter().map(|&m| (set[m].ns, OPL_NS)).collect();
        let Some(island) = Island::cut(src, doc, node, None, &collapse) else {
            continue;
        };
        let island_doc = match uppsala::parse(&island.text) {
            Ok(d) => d,
            Err(e) => {
                out.issues.push(
                    ValidationIssue::from_rule(
                        &crate::catalogue::xsd::ValidationAborted,
                        XsdSchema::Opl2014,
                        "Skipped the schema check of a Macro: it could not be read.",
                    )
                    .with_detail(format!("Failed to cut out the Macro: {e:?}")),
                );
                continue;
            }
        };
        let mut errors = validator.validate(&island_doc);
        if !errors.is_empty() {
            let schema_doc = uppsala::parse(schema_text).expect("the merged schema compiled");
            errors = super::drop_unnormalized_pattern_misses(errors, &schema_doc);
        }
        let errors = compose::split_unknown_xsi_types(
            super::drop_redundant(errors),
            &island_doc,
            &island.text,
            &[OPL_NS, compose::XMLDSIG_NS],
            &mut out.unchecked,
        );
        // The types of the macro's own schema first: an anonymous type goes
        // by its element's name, which schemas of one set share.
        let own = set.iter().position(|m| m.ns == type_ns);
        let sources: Vec<XsdSource> = own
            .into_iter()
            .chain(members.iter().copied().filter(|&m| Some(m) != own))
            .filter_map(|m| set[m].source)
            .chain(std::iter::once(XsdSource::Opl2014))
            .collect();
        let island_lines = LineIndex::new(&island.text);
        for mut err in errors {
            if let (Some(line), Some(column)) = (err.line, err.column) {
                if let Some(at) = island_lines.offset(line, column) {
                    let (line, column) = lines.position(island.original_offset(at));
                    err.line = Some(line);
                    err.column = Some(column);
                }
            }
            out.issues.push(super::translate_in(
                err,
                None,
                XsdSchema::Opl2014,
                &sources,
                Some(&instance),
            ));
        }
    }
    out
}

/// Whether `node` is the OPL element `local`.
fn is(doc: &Document, node: NodeId, local: &str) -> bool {
    doc.element(node).is_some_and(|e| {
        e.name.local_name == local && e.name.namespace_uri.as_deref() == Some(OPL_NS)
    })
}

/// The namespace of the `xsi:type` of `node`, if it has one that resolves.
fn xsi_type_ns(doc: &Document, node: NodeId) -> Option<String> {
    let e = doc.element(node)?;
    let value = e.attributes.iter().find_map(|a| {
        (a.name.local_name == "type" && a.name.namespace_uri.as_deref() == Some(XSI_NS))
            .then(|| a.value.trim().to_string())
    })?;
    let prefix = value.split_once(':').map_or("", |(p, _)| p);
    compose::resolve_prefix(doc, node, prefix)
}

/// The schemas of `set` the macro `node` uses, with those they import, in
/// set order.
fn members(doc: &Document, node: NodeId, set: &[MacroSchema]) -> Vec<usize> {
    let mut used: Vec<String> = Vec::new();
    for n in std::iter::once(node).chain(doc.descendants(node)) {
        let Some(e) = doc.element(n) else {
            continue;
        };
        if let Some(ns) = e.name.namespace_uri.as_deref() {
            if !used.iter().any(|u| u == ns) {
                used.push(ns.to_string());
            }
        }
        if let Some(ns) = xsi_type_ns(doc, n) {
            if !used.contains(&ns) {
                used.push(ns);
            }
        }
    }
    let mut take: Vec<bool> = set.iter().map(|m| used.iter().any(|u| u == m.ns)).collect();
    // Close over the imports.
    loop {
        let mut changed = false;
        for i in 0..set.len() {
            if !take[i] {
                continue;
            }
            for imp in set[i].imports {
                if let Some(j) = set.iter().position(|m| m.ns == *imp) {
                    if !take[j] {
                        take[j] = true;
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    (0..set.len()).filter(|&i| take[i]).collect()
}

/// The OPL schema with the `members` of `set` merged in (see the module
/// docs), ready to compile.
fn merged_schema(
    primary_xsd: &str,
    set: &[MacroSchema],
    members: &[usize],
) -> Result<String, String> {
    let rebind: Vec<&str> = members.iter().map(|&m| set[m].tns).collect();
    let mut text = compose::add_root_prefix_and_definitions(
        primary_xsd,
        "imfopl",
        OPL_NS,
        "\n  <xs:element name=\"Macro\" type=\"imfopl:MacroType\"/>\n",
    );
    for &m in members {
        // The patched uppsala checks the macro schemas as written.
        #[cfg(feature = "uppsala-patched")]
        let xsd = set[m].xsd;
        #[cfg(not(feature = "uppsala-patched"))]
        let xsd = &for_uppsala(set[m].xsd);
        text = compose::merge_into_primary(&text, xsd, &rebind, OPL_NS)?;
    }
    Ok(compose::prepare(&super::inline_dcml_types(&text)).text)
}

/// A macro schema rewritten for three constructs uppsala 0.12 from
/// crates.io does not check; the patched fork (feature `uppsala-patched`)
/// checks them as written and takes the schema unchanged.
///
/// - A complex-content extension with no particles of its own (LanczosType
///   extends the empty ScalingAlgorithmType with an attribute) gets an empty
///   `xs:sequence`: uppsala gives such a type no content model and accepts
///   any child element in it. The rewritten type allows the same.
/// - A simple-content restriction by an inner simple type (each ST 2067-102
///   type restricts ColorEncodingType to a triplet type) becomes a
///   simple-content extension of that triplet type, and FillColor (declared
///   ColorEncodingType, which extends xs:anyType) is declared without a
///   type: uppsala checks the text of such a restriction against its base,
///   so no value would be checked. What is lost is the check that the
///   xsi:type of a FillColor derives from ColorEncodingType; the OPL checks
///   report a FillColor type that names no Pixel Color Scheme
///   (`ST2067-101/FillColorUnknown`).
/// - A list type whose item type is an anonymous simple type, restricted to
///   a length (the triplet types of ST 2067-102), is split into a named
///   item type, a named list type and the restriction: uppsala checks the
///   length of such a list but neither the type nor the bounds of its
///   items. The split types accept the same values.
#[cfg(not(feature = "uppsala-patched"))]
fn for_uppsala(xsd: &str) -> String {
    use std::sync::OnceLock;
    static EXTENSION: OnceLock<regex::Regex> = OnceLock::new();
    static RESTRICTION: OnceLock<regex::Regex> = OnceLock::new();
    static TRIPLET: OnceLock<regex::Regex> = OnceLock::new();
    let triplet = TRIPLET.get_or_init(|| {
        regex::Regex::new(
            r#"<xs:simpleType name="([^"]+)">\s*<xs:restriction>\s*<xs:simpleType>\s*<xs:list>\s*<xs:simpleType>\s*(<xs:restriction base="[^"]+">(?s:.*?)</xs:restriction>)\s*</xs:simpleType>\s*</xs:list>\s*</xs:simpleType>\s*(<xs:length value="[0-9]+"\s*/>)\s*</xs:restriction>\s*</xs:simpleType>"#,
        )
        .expect("a valid pattern")
    });
    let extension = EXTENSION.get_or_init(|| {
        regex::Regex::new(
            r#"(<xs:complexContent>\s*<xs:extension base="([^"]+)">)((?:\s*<xs:attribute\b[^>]*/>)*\s*</xs:extension>)"#,
        )
        .expect("a valid pattern")
    });
    let restriction = RESTRICTION.get_or_init(|| {
        regex::Regex::new(
            r#"<xs:restriction base="[^"]+">\s*<xs:simpleType>\s*<xs:restriction base="([^"]+)"\s*/>\s*</xs:simpleType>\s*</xs:restriction>"#,
        )
        .expect("a valid pattern")
    });
    let text = triplet.replace_all(xsd, |c: &regex::Captures| {
        let name = &c[1];
        format!(
            "<xs:simpleType name=\"Imferno{name}Item\">{}</xs:simpleType>\n\
             <xs:simpleType name=\"Imferno{name}List\"><xs:list itemType=\"oplc:Imferno{name}Item\"/></xs:simpleType>\n\
             <xs:simpleType name=\"{name}\"><xs:restriction base=\"oplc:Imferno{name}List\">{}</xs:restriction></xs:simpleType>",
            &c[2], &c[3]
        )
    });
    let text = extension.replace_all(&text, |c: &regex::Captures| {
        if c[2].ends_with(":anyType") {
            c[0].to_string()
        } else {
            format!("{}<xs:sequence/>{}", &c[1], &c[3])
        }
    });
    let text = restriction.replace_all(&text, r#"<xs:extension base="$1"/>"#);
    text.replace(
        r#"<xs:element name="FillColor" type="oplc:ColorEncodingType"/>"#,
        r#"<xs:element name="FillColor"/>"#,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rewrites of [`for_uppsala`] apply to the schemas they are for.
    #[cfg(not(feature = "uppsala-patched"))]
    #[test]
    fn the_uppsala_rewrites_apply() {
        use super::super::*;
        for lanczos in [ST2067_101A_2014_XSD, ST2067_101A_2018_XSD] {
            assert!(for_uppsala(lanczos).contains("<xs:sequence/>"));
        }
        for colors in [
            ST2067_102A_2014_XSD,
            ST2067_102A_2017_XSD,
            ST2067_102A_2022_XSD,
        ] {
            let text = for_uppsala(colors);
            assert!(!text.contains(r#"<xs:restriction base="oplcs:ColorEncodingType""#));
            assert!(text.contains(r#"<xs:extension base="oplc:Integer256TripletType"/>"#));
            assert!(text.contains(r#"<xs:list itemType="oplc:ImfernoInteger256TripletTypeItem"/>"#));
            assert!(!text.contains("<xs:list>"));
        }
        for crop in [ST2067_101F_2014_XSD, ST2067_101F_2018_XSD] {
            assert!(for_uppsala(crop).contains(r#"<xs:element name="FillColor"/>"#));
        }
        // ColorEncodingType extends xs:anyType: left alone.
        for cs in [ST2067_101E_2014_XSD, ST2067_101E_2018_XSD] {
            assert_eq!(for_uppsala(cs), cs);
        }
    }

    /// Every merged schema of every set compiles, and no two of its
    /// schemas declare the same name.
    #[test]
    fn every_set_compiles() {
        for set in SETS {
            for (i, m) in set.iter().enumerate() {
                let mut members = vec![i];
                let mut k = 0;
                while k < members.len() {
                    for imp in set[members[k]].imports {
                        let j = set
                            .iter()
                            .position(|s| s.ns == *imp)
                            .expect("import in set");
                        if !members.contains(&j) {
                            members.push(j);
                        }
                    }
                    k += 1;
                }
                members.sort();
                let text = merged_schema(super::super::IMF_OPL_2014_XSD, set, &members)
                    .unwrap_or_else(|e| panic!("{}: {e}", m.ns));
                compose::compile_validator(&text).unwrap_or_else(|e| panic!("{}: {e}", m.ns));
            }
        }
    }
}
