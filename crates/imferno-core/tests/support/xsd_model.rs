//! A model of the vendored SMPTE schemas, for the named schema rules.
//!
//! Shared by `cargo xtask generate-xsd-rules` (which writes one catalogue
//! rule per schema type and kind of error, see
//! `crates/imferno-core/src/catalogue/xsd_named.rs`) and the test that
//! proves each of those rules fires (`tests/xsd_named_rules.rs`, which also
//! builds the instance documents from this model). Both include this file
//! with `#[path]`.
//!
//! It covers the part of XML Schema the vendored schemas use: global and
//! local element declarations, `xs:sequence` of elements and `xs:any`,
//! complex types with element or simple content, derivation by extension,
//! attributes, and simple types restricted by pattern, enumeration and
//! length facets, or built as lists. Anything else panics, so a new schema
//! that uses more is noticed when the rules are generated.

#![allow(dead_code)]

use std::collections::BTreeMap;

pub const XS: &str = "http://www.w3.org/2001/XMLSchema";
pub const XMLDSIG: &str = "http://www.w3.org/2000/09/xmldsig#";
pub const DCML: &str = "http://www.smpte-ra.org/schemas/433/2008/dcmlTypes/";

/// The dcml types the IMF schemas use (imferno inlines these).
pub const DCML_TYPES: [&str; 3] = ["UUIDType", "UserTextType", "RationalType"];

/// The vendored schema directory, relative to the workspace root.
pub const SPECS_DIR: &str = "crates/imferno-core/specs";

/// A qualified name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QName {
    pub ns: String,
    pub name: String,
}

/// The type of an element or attribute: a named type (a built-in one in
/// the XML Schema namespace) or an anonymous one.
#[derive(Debug, Clone)]
pub enum TypeRef {
    Named(QName),
    Complex(Box<Complex>),
    Simple(Box<Simple>),
}

/// An element declaration.
#[derive(Debug, Clone)]
pub struct Element {
    pub name: String,
    pub ns: String,
    pub ty: TypeRef,
    pub min: u32,
    /// `None`: unbounded.
    pub max: Option<u32>,
}

/// A particle of a sequence.
#[derive(Debug, Clone)]
pub enum Particle {
    Element(Element),
    /// `xs:any`, or a reference to a global element of another namespace
    /// (`ref="ds:Signature"`), which the validator treats as a slot too.
    Any {
        /// `namespace="##other"` (else `##any`, or the referenced
        /// element's namespace).
        other: bool,
        min: u32,
    },
}

/// What a complex type contains.
#[derive(Debug, Clone)]
pub enum Content {
    /// A sequence of particles (possibly empty).
    Elements(Vec<Particle>),
    /// Text of a simple type.
    Simple(TypeRef),
}

/// A complex type.
#[derive(Debug, Clone)]
pub struct Complex {
    /// `None` for an anonymous type.
    pub name: Option<String>,
    pub ns: String,
    pub is_abstract: bool,
    /// The complex type it extends (`xs:complexContent/xs:extension`).
    pub base: Option<QName>,
    /// The complex type it restricts (`xs:simpleContent/xs:restriction`),
    /// for the types derived from that one. Its content is its own.
    pub restricts: Option<QName>,
    /// It extends `xs:anyType`: any element, attribute and text is allowed.
    pub open: bool,
    /// Its own content (without the base's).
    pub content: Content,
    /// Its own attributes (without the base's).
    pub attributes: Vec<Attribute>,
}

/// An attribute declaration.
#[derive(Debug, Clone)]
pub struct Attribute {
    pub name: String,
    pub ty: TypeRef,
    pub required: bool,
}

/// A simple type.
#[derive(Debug, Clone)]
pub struct Simple {
    pub name: Option<String>,
    pub base: SimpleBase,
    pub patterns: Vec<String>,
    pub enumerations: Vec<String>,
    pub min_length: Option<u32>,
    pub length: Option<u32>,
}

#[derive(Debug, Clone)]
pub enum SimpleBase {
    Restriction(TypeRef),
    List(TypeRef),
}

/// One schema document.
#[derive(Debug, Clone)]
pub struct Schema {
    pub tns: String,
    pub elements: Vec<Element>,
    pub complex: Vec<Complex>,
    pub simple: BTreeMap<String, Simple>,
}

/// The kinds of schema error a type has a rule for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// A required child element is absent.
    ElementMissing,
    /// A child element the content model does not allow where it is.
    UnexpectedElement,
    /// The value of a child element, an attribute or the text content
    /// breaks its simple type.
    ValueInvalid,
    /// A required attribute is absent.
    AttributeMissing,
    /// An attribute the type does not declare.
    UnexpectedAttribute,
}

impl Kind {
    pub const ALL: [Kind; 5] = [
        Kind::ElementMissing,
        Kind::UnexpectedElement,
        Kind::ValueInvalid,
        Kind::AttributeMissing,
        Kind::UnexpectedAttribute,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::ElementMissing => "ElementMissing",
            Kind::UnexpectedElement => "UnexpectedElement",
            Kind::ValueInvalid => "ValueInvalid",
            Kind::AttributeMissing => "AttributeMissing",
            Kind::UnexpectedAttribute => "UnexpectedAttribute",
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Parsing
// ─────────────────────────────────────────────────────────────────────────────

struct Reader<'d, 'a> {
    doc: &'d uppsala::Document<'a>,
    tns: String,
    /// Namespace bindings of the schema root.
    prefixes: Vec<(String, String)>,
    /// The global element declarations, by name (for `ref`).
    globals: Vec<(String, uppsala::NodeId)>,
}

impl Reader<'_, '_> {
    fn children(&self, node: uppsala::NodeId) -> Vec<(uppsala::NodeId, String)> {
        self.doc
            .children_iter(node)
            .filter_map(|n| {
                let e = self.doc.element(n)?;
                (e.name.namespace_uri.as_deref() == Some(XS))
                    .then(|| (n, e.name.local_name.to_string()))
            })
            .filter(|(_, name)| name != "annotation")
            .collect()
    }

    fn attr(&self, node: uppsala::NodeId, name: &str) -> Option<String> {
        self.doc
            .element(node)
            .and_then(|e| e.get_attribute(name))
            .map(str::to_string)
    }

    fn qname(&self, text: &str) -> QName {
        let (prefix, name) = text.split_once(':').unwrap_or(("", text));
        let ns = self
            .prefixes
            .iter()
            .find(|(p, _)| p == prefix)
            .map(|(_, ns)| ns.clone())
            // imf-core-constraints-20130620.xsd uses `dcml:` without binding
            // it; imferno inlines the dcml types by that prefix.
            .or_else(|| (prefix == "dcml").then(|| DCML.to_string()))
            .unwrap_or_else(|| panic!("unbound prefix in {text}"));
        QName {
            ns,
            name: name.to_string(),
        }
    }

    fn occurs(&self, node: uppsala::NodeId) -> (u32, Option<u32>) {
        let min = self
            .attr(node, "minOccurs")
            .map_or(1, |v| v.parse().expect("minOccurs"));
        let max = match self.attr(node, "maxOccurs").as_deref() {
            None => Some(1),
            Some("unbounded") => None,
            Some(v) => Some(v.parse().expect("maxOccurs")),
        };
        (min, max)
    }

    fn element(&self, node: uppsala::NodeId) -> Particle {
        let (min, max) = self.occurs(node);
        if let Some(r) = self.attr(node, "ref") {
            let q = self.qname(&r);
            if q.ns != self.tns {
                return Particle::Any { other: true, min };
            }
            // A global element of the same schema, with the ref's occurs.
            let (_, global) = self
                .globals
                .iter()
                .find(|(n, _)| *n == q.name)
                .unwrap_or_else(|| panic!("global element {} not found", q.name));
            return match self.element(*global) {
                Particle::Element(e) => Particle::Element(Element { min, max, ..e }),
                Particle::Any { .. } => panic!("a ref to a ref is not modelled"),
            };
        }
        let name = self.attr(node, "name").expect("element name");
        let ty = match self.attr(node, "type") {
            Some(t) => TypeRef::Named(self.qname(&t)),
            None => {
                let kids = self.children(node);
                match kids.first().map(|(_, k)| k.as_str()) {
                    Some("complexType") => {
                        TypeRef::Complex(Box::new(self.complex(kids[0].0, None)))
                    }
                    Some("simpleType") => TypeRef::Simple(Box::new(self.simple(kids[0].0, None))),
                    other => panic!("element {name} with {other:?} is not modelled"),
                }
            }
        };
        Particle::Element(Element {
            name,
            ns: self.tns.clone(),
            ty,
            min,
            max,
        })
    }

    fn complex(&self, node: uppsala::NodeId, name: Option<String>) -> Complex {
        let is_abstract = matches!(self.attr(node, "abstract").as_deref(), Some("true" | "1"));
        let mut out = Complex {
            name,
            ns: self.tns.clone(),
            is_abstract,
            base: None,
            restricts: None,
            open: false,
            content: Content::Elements(Vec::new()),
            attributes: Vec::new(),
        };
        for (child, kind) in self.children(node) {
            match kind.as_str() {
                "sequence" => out.content = Content::Elements(self.sequence(child)),
                "attribute" => out.attributes.push(self.attribute(child)),
                "complexContent" | "simpleContent" => {
                    let (ext, ext_kind) =
                        self.children(child).into_iter().next().expect("derivation");
                    let base = self.qname(&self.attr(ext, "base").expect("base"));
                    if ext_kind == "restriction" {
                        // A simple-content restriction whose own simple type
                        // gives the text (ST 2067-102 color encodings).
                        assert_eq!(
                            kind, "simpleContent",
                            "only simple-content restriction is modelled"
                        );
                        let kids = self.children(ext);
                        assert!(
                            matches!(kids.as_slice(), [(_, k)] if k == "simpleType"),
                            "a simple-content restriction other than by a simple type is not modelled"
                        );
                        out.restricts = Some(base);
                        out.content = Content::Simple(TypeRef::Simple(Box::new(
                            self.simple(kids[0].0, None),
                        )));
                        continue;
                    }
                    assert_eq!(ext_kind, "extension", "only extension is modelled");
                    if kind == "simpleContent" {
                        out.content = Content::Simple(TypeRef::Named(base));
                    } else if base.ns == XS {
                        assert_eq!(
                            base.name, "anyType",
                            "extension of xs:{} is not modelled",
                            base.name
                        );
                        out.open = true;
                    } else {
                        out.base = Some(base);
                    }
                    for (c, k) in self.children(ext) {
                        match k.as_str() {
                            "sequence" => out.content = Content::Elements(self.sequence(c)),
                            "attribute" => out.attributes.push(self.attribute(c)),
                            other => panic!("{other} in an extension is not modelled"),
                        }
                    }
                }
                other => panic!("{other} in a complex type is not modelled"),
            }
        }
        out
    }

    fn sequence(&self, node: uppsala::NodeId) -> Vec<Particle> {
        assert_eq!(
            self.occurs(node),
            (1, Some(1)),
            "a repeated sequence is not modelled"
        );
        self.children(node)
            .into_iter()
            .map(|(c, kind)| match kind.as_str() {
                "element" => self.element(c),
                "any" => {
                    let ns = self.attr(c, "namespace").unwrap_or_else(|| "##any".into());
                    Particle::Any {
                        other: ns == "##other",
                        min: self.occurs(c).0,
                    }
                }
                other => panic!("{other} in a sequence is not modelled"),
            })
            .collect()
    }

    fn attribute(&self, node: uppsala::NodeId) -> Attribute {
        let name = self.attr(node, "name").expect("attribute name");
        let ty = match self.attr(node, "type") {
            Some(t) => TypeRef::Named(self.qname(&t)),
            None => {
                let (c, _) = self
                    .children(node)
                    .into_iter()
                    .next()
                    .expect("attribute type");
                TypeRef::Simple(Box::new(self.simple(c, None)))
            }
        };
        Attribute {
            name,
            ty,
            required: self.attr(node, "use").as_deref() == Some("required"),
        }
    }

    fn simple(&self, node: uppsala::NodeId, name: Option<String>) -> Simple {
        let (child, kind) = self
            .children(node)
            .into_iter()
            .next()
            .expect("simple type body");
        let mut out = Simple {
            name,
            base: SimpleBase::Restriction(TypeRef::Named(QName {
                ns: XS.into(),
                name: "anySimpleType".into(),
            })),
            patterns: Vec::new(),
            enumerations: Vec::new(),
            min_length: None,
            length: None,
        };
        match kind.as_str() {
            "list" => {
                let item = match self.attr(child, "itemType") {
                    Some(t) => TypeRef::Named(self.qname(&t)),
                    None => {
                        let (c, _) = self.children(child).into_iter().next().expect("item type");
                        TypeRef::Simple(Box::new(self.simple(c, None)))
                    }
                };
                out.base = SimpleBase::List(item);
            }
            "restriction" => {
                if let Some(b) = self.attr(child, "base") {
                    out.base = SimpleBase::Restriction(TypeRef::Named(self.qname(&b)));
                }
                for (f, fk) in self.children(child) {
                    let value = || self.attr(f, "value").expect("facet value");
                    match fk.as_str() {
                        "simpleType" => {
                            out.base = SimpleBase::Restriction(TypeRef::Simple(Box::new(
                                self.simple(f, None),
                            )))
                        }
                        "pattern" => out.patterns.push(value()),
                        "enumeration" => out.enumerations.push(value()),
                        "minLength" => out.min_length = Some(value().parse().expect("minLength")),
                        "length" => out.length = Some(value().parse().expect("length")),
                        // Bounds of a number: the base type already rejects
                        // a text that is not a number, and the values the
                        // model makes (0, 1) are within every bound used.
                        "minInclusive" | "maxInclusive" | "fractionDigits" => {
                            let _ = value();
                        }
                        other => panic!("facet {other} is not modelled"),
                    }
                }
            }
            other => panic!("simple type {other} is not modelled"),
        }
        out
    }
}

/// Parse a schema document.
pub fn parse(text: &str) -> Schema {
    // The W3C schemas carry a DOCTYPE; the SMPTE ones do not.
    let doc = uppsala::parse(text).expect("schema parses");
    let root = doc.document_element().expect("schema root");
    let elem = doc.element(root).expect("schema root element");
    // The ST 2067-101:2014 pixel-decoder element declares its namespace
    // with a space in front (as Table 2 of the standard prints it);
    // documents, and imferno, use it without.
    let prefixes = elem
        .namespace_declarations
        .iter()
        .map(|(p, ns)| (p.to_string(), ns.trim().to_string()))
        .collect();
    let tns = elem
        .get_attribute("targetNamespace")
        .unwrap_or("")
        .trim()
        .to_string();
    let globals = doc
        .children_iter(root)
        .filter_map(|n| {
            let e = doc.element(n)?;
            (e.name.namespace_uri.as_deref() == Some(XS) && e.name.local_name == "element")
                .then(|| Some((e.get_attribute("name")?.to_string(), n)))
                .flatten()
        })
        .collect();
    let r = Reader {
        doc: &doc,
        tns: tns.clone(),
        prefixes,
        globals,
    };
    let mut schema = Schema {
        tns,
        elements: Vec::new(),
        complex: Vec::new(),
        simple: BTreeMap::new(),
    };
    for (child, kind) in r.children(root) {
        // Of the ST 433 schema only the types the IMF schemas use.
        if schema.tns == DCML
            && !r
                .attr(child, "name")
                .is_some_and(|n| DCML_TYPES.contains(&n.as_str()))
        {
            continue;
        }
        match kind.as_str() {
            "import" => {}
            "element" => match r.element(child) {
                Particle::Element(e) => schema.elements.push(e),
                Particle::Any { .. } => panic!("a global element ref is not modelled"),
            },
            "complexType" => {
                let name = r.attr(child, "name").expect("named complex type");
                schema.complex.push(r.complex(child, Some(name)));
            }
            "simpleType" => {
                let name = r.attr(child, "name").expect("named simple type");
                schema
                    .simple
                    .insert(name.clone(), r.simple(child, Some(name)));
            }
            other => panic!("top-level {other} is not modelled"),
        }
    }
    schema
}

/// Read and parse a vendored schema (`file` in [`SPECS_DIR`]).
pub fn load(root: &std::path::Path, file: &str) -> Schema {
    let path = root.join(SPECS_DIR).join(file);
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    parse(&text)
}

// ─────────────────────────────────────────────────────────────────────────────
// Sources: which schema belongs to which standard
// ─────────────────────────────────────────────────────────────────────────────

/// A vendored schema as imferno validates with it, and the standard and
/// edition that own it.
#[derive(Debug, Clone, Copy)]
pub struct Source {
    /// Variant of `XsdSource` in the generated catalogue.
    pub id: &'static str,
    /// The schema whose types this source owns.
    pub file: &'static str,
    /// Schemas it builds on (their types are owned by their own source).
    pub imports: &'static [&'static str],
    /// Spec id (`ST2067-3`).
    pub spec: &'static str,
    /// Catalogue module of the spec's editions (`st2067_3`) and the
    /// edition type's path from the crate root.
    pub edition_type: &'static str,
    /// Edition variant.
    pub edition: &'static str,
    /// Edition label (as in codes).
    pub label: &'static str,
    /// Clause of the edition that makes the document conform to the schema.
    pub clause: &'static str,
    /// What the document is called in a message.
    pub document: &'static str,
    /// What the schema is called in a rule description.
    pub schema: &'static str,
    /// Later editions of the same standard whose own schema element
    /// declares the same as `file` (same namespace, same declarations), with
    /// the clause that makes the document conform to it and the vendored
    /// file of that element: `(edition label, clause, file)`. The rules get
    /// a row for each; `tests/xsd_editions.rs` holds each file to `file`.
    pub also: &'static [(&'static str, &'static str, &'static str)],
    /// Put before the name of an anonymous type in its rule's name, where
    /// schemas of one standard and edition declare anonymous types of the
    /// same element name (each ST 2067-101 macro has an
    /// `InputImageSequence`): `ImageCrop` gives
    /// `ImageCropInputImageSequenceElementMissing`.
    pub anonymous: &'static str,
}

/// The name of the rule of `kind` errors of context `ctx` of `source`.
pub fn rule_name(source: &Source, ctx: &Context, kind: Kind) -> String {
    let anonymous = matches!(&ctx.ty, ContextType::Complex(c) if c.name.is_none());
    let prefix = if anonymous { source.anonymous } else { "" };
    // A rule name is a plain identifier: the ST 2067-102 type names have
    // hyphens (`REC709-RGB-8-ColorEncodingType`), which are left out.
    let name: String = ctx
        .name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    format!("{prefix}{name}{}", kind.name())
}

const ST2067_3: &str = "crate::catalogue::st2067_3::St2067_3Edition";
const ST2067_2: &str = "crate::catalogue::st2067_2::St2067_2Edition";
const ST2067_101: &str = "crate::catalogue::st2067_101::St2067_101Edition";
const ST2067_102: &str = "crate::catalogue::st2067_102::St2067_102Edition";
const ST2067_103: &str = "crate::catalogue::st2067_103::St2067_103Edition";

/// Every source, in catalogue order.
pub const SOURCES: &[Source] = &[
    Source {
        id: "Cpl2013",
        file: "st2067-3a-2013.xsd",
        imports: &["st433b-2008-am1-2011.xsd"],
        spec: "ST2067-3",
        edition_type: ST2067_3,
        edition: "V2013",
        label: "2013",
        clause: "5.1",
        schema: "the CPL schema",
        document: "CPL",
        also: &[],
        anonymous: "",
    },
    Source {
        id: "Cpl2016",
        file: "st2067-3a-2016.xsd",
        imports: &["st433b-2008-am1-2011.xsd"],
        spec: "ST2067-3",
        edition_type: ST2067_3,
        edition: "V2016",
        label: "2016",
        clause: "5.1",
        schema: "the CPL schema",
        document: "CPL",
        also: &[],
        anonymous: "",
    },
    Source {
        id: "Cpl2020",
        file: "st2067-3a-2020.xsd",
        imports: &["st433b-2008-am1-2011.xsd"],
        spec: "ST2067-3",
        edition_type: ST2067_3,
        edition: "V2020",
        label: "2020",
        clause: "5.1",
        schema: "the CPL schema",
        document: "CPL",
        also: &[],
        anonymous: "",
    },
    Source {
        id: "Cc2013",
        file: "imf-core-constraints-20130620.xsd",
        imports: &["st2067-3a-2013.xsd", "st433b-2008-am1-2011.xsd"],
        spec: "ST2067-2",
        edition_type: ST2067_2,
        edition: "V2013",
        label: "2013",
        clause: "4.1",
        schema: "the Core Constraints schema",
        document: "CPL",
        also: &[],
        anonymous: "",
    },
    Source {
        id: "Cc2016",
        file: "st2067-2a-2016.xsd",
        imports: &["st2067-3a-2016.xsd", "st433b-2008-am1-2011.xsd"],
        spec: "ST2067-2",
        edition_type: ST2067_2,
        edition: "V2016",
        label: "2016",
        clause: "4.1",
        schema: "the Core Constraints schema",
        document: "CPL",
        also: &[],
        anonymous: "",
    },
    Source {
        id: "Cc2020",
        file: "st2067-2a-2020.xsd",
        imports: &["st2067-3a-2020.xsd", "st433b-2008-am1-2011.xsd"],
        spec: "ST2067-2",
        edition_type: ST2067_2,
        edition: "V2020",
        label: "2020",
        clause: "4.1",
        schema: "the Core Constraints schema",
        document: "CPL",
        also: &[],
        anonymous: "",
    },
    Source {
        id: "App2e2016",
        file: "st2067-21a-2016.xsd",
        imports: &[],
        spec: "ST2067-21",
        edition_type: "crate::validation::App2EEdition",
        edition: "V2016",
        label: "2016",
        clause: "4.3",
        schema: "the Application #2E schema",
        document: "CPL",
        // ST 2067-21:2026 publishes the 2023 element (st2067-21a-2023.xsd)
        // as its own.
        also: &[
            ("2020", "4.4", "st2067-21a-2020.xsd"),
            ("2023", "4.4", "st2067-21a-2023.xsd"),
            ("2026", "5.4", "st2067-21a-2023.xsd"),
        ],
        anonymous: "",
    },
    Source {
        id: "Pkl2016",
        file: "st2067-2b-2016.xsd",
        imports: &[],
        spec: "ST2067-2",
        edition_type: ST2067_2,
        edition: "V2016",
        label: "2016",
        clause: "K",
        schema: "the Packing List schema",
        document: "Packing List",
        also: &[("2020", "J", "st2067-2b-2020.xsd")],
        anonymous: "",
    },
    Source {
        id: "DciPkl2007",
        file: "SMPTE-429-8-PKL-2007.xsd",
        imports: &[],
        spec: "ST429-8",
        edition_type: "crate::catalogue::st429_8::St429_8Edition",
        edition: "V2007",
        label: "2007",
        clause: "7",
        schema: "the Packing List schema",
        document: "Packing List",
        also: &[],
        anonymous: "",
    },
    Source {
        id: "Scm2018",
        file: "st2067-9a-2018.xsd",
        imports: &["st433b-2008-am1-2011.xsd"],
        spec: "ST2067-9",
        edition_type: "crate::catalogue::st2067_9::St2067_9Edition",
        edition: "V2018",
        label: "2018",
        clause: "6.2",
        schema: "the Sidecar Composition Map schema",
        document: "Sidecar Composition Map",
        also: &[],
        anonymous: "",
    },
    Source {
        id: "Opl2014",
        file: "st2067-100a-2014.xsd",
        imports: &["st433b-2008-am1-2011.xsd"],
        spec: "ST2067-100",
        edition_type: "crate::catalogue::st2067_100::St2067_100Edition",
        edition: "V2014",
        label: "2014",
        clause: "4.2",
        schema: "the OPL schema",
        document: "OPL",
        also: &[],
        anonymous: "",
    },
    Source {
        id: "Am2014",
        file: "st429-9-2014.xsd",
        imports: &[],
        spec: "ST429-9",
        edition_type: "crate::catalogue::st429_9::St429_9Edition",
        edition: "V2014",
        label: "2014",
        clause: "11",
        schema: "the Asset Map schema",
        document: "Asset Map",
        also: &[],
        anonymous: "",
    },
    Source {
        id: "Isxd2023",
        file: "st2067-202a-2023.xsd",
        imports: &["st2067-3a-2016.xsd", "st433b-2008-am1-2011.xsd"],
        spec: "ST2067-202",
        edition_type: "crate::catalogue::st2067_202::St2067_202Edition",
        edition: "V2023",
        label: "2023",
        clause: "6",
        schema: "the ISXD schema",
        document: "CPL",
        also: &[],
        anonymous: "",
    },
    Source {
        id: "Sadm2023",
        file: "st2067-203a-2023.xsd",
        imports: &["st2067-3a-2016.xsd", "st433b-2008-am1-2011.xsd"],
        spec: "ST2067-203",
        edition_type: "crate::catalogue::st2067_203::St2067_203Edition",
        edition: "V2023",
        label: "2023",
        clause: "6.3.1",
        schema: "the MGA S-ADM schema",
        document: "CPL",
        also: &[],
        anonymous: "",
    },
    Source {
        id: "Adm2026",
        file: "st2067-204a-2026-05.xsd",
        imports: &["st2067-3a-2016.xsd", "st433b-2008-am1-2011.xsd"],
        spec: "ST2067-204",
        edition_type: "crate::catalogue::st2067_204::St2067_204Edition",
        edition: "V2026_05",
        label: "2026-05",
        clause: "6.3.1",
        schema: "the ADM Audio schema",
        document: "CPL",
        also: &[],
        anonymous: "",
    },
    Source {
        id: "PixelDecoder2014",
        file: "st2067-101b-2014.xsd",
        imports: &["st2067-100a-2014.xsd"],
        spec: "ST2067-101",
        edition_type: ST2067_101,
        edition: "V2014",
        label: "2014",
        clause: "7.1",
        schema: "the Pixel Decoder schema",
        document: "OPL",
        also: &[],
        anonymous: "PixelDecoder",
    },
    Source {
        id: "PixelEncoder2014",
        file: "st2067-101c-2014.xsd",
        imports: &["st2067-100a-2014.xsd"],
        spec: "ST2067-101",
        edition_type: ST2067_101,
        edition: "V2014",
        label: "2014",
        clause: "8.1",
        schema: "the Pixel Encoder schema",
        document: "OPL",
        also: &[],
        anonymous: "PixelEncoder",
    },
    Source {
        id: "Crop2014",
        file: "st2067-101f-2014.xsd",
        imports: &["st2067-100a-2014.xsd", "st2067-101e-2014.xsd"],
        spec: "ST2067-101",
        edition_type: ST2067_101,
        edition: "V2014",
        label: "2014",
        clause: "9.1",
        schema: "the Image Crop schema",
        document: "OPL",
        also: &[],
        anonymous: "ImageCrop",
    },
    Source {
        id: "Scale2014",
        file: "st2067-101d-2014.xsd",
        imports: &["st2067-100a-2014.xsd"],
        spec: "ST2067-101",
        edition_type: ST2067_101,
        edition: "V2014",
        label: "2014",
        clause: "10.1",
        schema: "the Image Scale schema",
        document: "OPL",
        also: &[],
        anonymous: "ImageScale",
    },
    Source {
        id: "Lanczos2014",
        file: "st2067-101a-2014.xsd",
        imports: &["st2067-101d-2014.xsd", "st2067-100a-2014.xsd"],
        spec: "ST2067-101",
        edition_type: ST2067_101,
        edition: "V2014",
        label: "2014",
        clause: "A",
        schema: "the Lanczos schema",
        document: "OPL",
        also: &[],
        anonymous: "",
    },
    Source {
        id: "PixelDecoder2018",
        file: "st2067-101b-2018.xsd",
        imports: &["st2067-100a-2014.xsd"],
        spec: "ST2067-101",
        edition_type: ST2067_101,
        edition: "V2018",
        label: "2018",
        clause: "7.1",
        schema: "the Pixel Decoder schema",
        document: "OPL",
        also: &[],
        anonymous: "PixelDecoder",
    },
    Source {
        id: "PixelEncoder2018",
        file: "st2067-101c-2018.xsd",
        imports: &["st2067-100a-2014.xsd"],
        spec: "ST2067-101",
        edition_type: ST2067_101,
        edition: "V2018",
        label: "2018",
        clause: "8.1",
        schema: "the Pixel Encoder schema",
        document: "OPL",
        also: &[],
        anonymous: "PixelEncoder",
    },
    Source {
        id: "Crop2018",
        file: "st2067-101f-2018.xsd",
        imports: &["st2067-100a-2014.xsd", "st2067-101e-2018.xsd"],
        spec: "ST2067-101",
        edition_type: ST2067_101,
        edition: "V2018",
        label: "2018",
        clause: "9.1",
        schema: "the Image Crop schema",
        document: "OPL",
        also: &[],
        anonymous: "ImageCrop",
    },
    Source {
        id: "Scale2018",
        file: "st2067-101d-2018.xsd",
        imports: &["st2067-100a-2014.xsd"],
        spec: "ST2067-101",
        edition_type: ST2067_101,
        edition: "V2018",
        label: "2018",
        clause: "10.1",
        schema: "the Image Scale schema",
        document: "OPL",
        also: &[],
        anonymous: "ImageScale",
    },
    Source {
        id: "Lanczos2018",
        file: "st2067-101a-2018.xsd",
        imports: &["st2067-101d-2018.xsd", "st2067-100a-2014.xsd"],
        spec: "ST2067-101",
        edition_type: ST2067_101,
        edition: "V2018",
        label: "2018",
        clause: "A",
        schema: "the Lanczos schema",
        document: "OPL",
        also: &[],
        anonymous: "",
    },
    Source {
        id: "Colors2014",
        file: "st2067-102a-2014.xsd",
        imports: &["st2067-101e-2014.xsd"],
        spec: "ST2067-102",
        edition_type: ST2067_102,
        edition: "V2014",
        label: "2014",
        clause: "4.1",
        schema: "the Pixel Color Scheme schema",
        document: "OPL",
        also: &[],
        anonymous: "",
    },
    Source {
        id: "Colors2017",
        file: "st2067-102a-2017.xsd",
        imports: &["st2067-101e-2014.xsd"],
        spec: "ST2067-102",
        edition_type: ST2067_102,
        edition: "V2017",
        label: "2017",
        clause: "4.1",
        schema: "the Pixel Color Scheme schema",
        document: "OPL",
        also: &[],
        anonymous: "",
    },
    Source {
        id: "Colors2022",
        file: "st2067-102a-2022.xsd",
        imports: &["st2067-101e-2018.xsd"],
        spec: "ST2067-102",
        edition_type: ST2067_102,
        edition: "V2022",
        label: "2022",
        clause: "4.1",
        schema: "the Pixel Color Scheme schema",
        document: "OPL",
        also: &[],
        anonymous: "",
    },
    Source {
        id: "AudioRouting2014",
        file: "st2067-103b-2014.xsd",
        imports: &["st2067-100a-2014.xsd"],
        spec: "ST2067-103",
        edition_type: ST2067_103,
        edition: "V2014",
        label: "2014",
        clause: "6.2",
        schema: "the Audio Routing and Mixing schema",
        document: "OPL",
        also: &[("2021", "6.2", "st2067-103b-2021.xsd")],
        anonymous: "",
    },
];

/// A source's schemas: its own first, then those it builds on.
pub struct Set {
    pub own: Schema,
    pub imports: Vec<Schema>,
}

impl Set {
    pub fn load(root: &std::path::Path, source: &Source) -> Set {
        Set {
            own: load(root, source.file),
            imports: source.imports.iter().map(|f| load(root, f)).collect(),
        }
    }

    fn schemas(&self) -> impl Iterator<Item = &Schema> {
        std::iter::once(&self.own).chain(&self.imports)
    }

    pub fn complex(&self, q: &QName) -> Option<&Complex> {
        self.schemas()
            .filter(|s| s.tns == q.ns)
            .flat_map(|s| &s.complex)
            .find(|c| c.name.as_deref() == Some(q.name.as_str()))
    }

    /// The named complex types of the set that extend `q`, directly or
    /// not, with their names.
    pub fn derived(&self, q: &QName) -> Vec<(QName, &Complex)> {
        fn extends(set: &Set, c: &Complex, q: &QName) -> bool {
            match c.base.as_ref().or(c.restricts.as_ref()) {
                Some(b) if b == q => true,
                Some(b) => set.complex(b).is_some_and(|base| extends(set, base, q)),
                None => false,
            }
        }
        self.schemas()
            .flat_map(|s| s.complex.iter().map(move |c| (s, c)))
            .filter(|(_, c)| extends(self, c, q))
            .map(|(s, c)| {
                (
                    QName {
                        ns: s.tns.clone(),
                        name: c.name.clone().expect("named"),
                    },
                    c,
                )
            })
            .collect()
    }

    pub fn simple(&self, q: &QName) -> Option<&Simple> {
        self.schemas()
            .filter(|s| s.tns == q.ns)
            .find_map(|s| s.simple.get(&q.name))
    }

    /// The complex types this source owns, with their context name (the
    /// type name, or the declaring element's name for an anonymous type),
    /// in schema order.
    pub fn contexts(&self) -> Vec<Context> {
        let mut out: Vec<Context> = Vec::new();
        for e in &self.own.elements {
            collect_element(e, &mut |c| add_unique(&mut out, c));
        }
        for c in &self.own.complex {
            add_unique(
                &mut out,
                Context {
                    name: c.name.clone().expect("named"),
                    ns: self.own.tns.clone(),
                    holders: Vec::new(),
                    ty: ContextType::Complex(c.clone()),
                },
            );
            collect_complex(c, &mut |c| add_unique(&mut out, c));
        }
        // The dcml complex types the schema itself uses are part of it:
        // imferno inlines them into the schema it validates with.
        let mut used = Vec::new();
        let mut visit = |e: &Element| {
            if let TypeRef::Named(q) = &e.ty {
                if q.ns == DCML && !used.contains(&q.name) {
                    used.push(q.name.clone());
                }
            }
        };
        for e in &self.own.elements {
            walk_element(e, &mut visit);
        }
        for c in &self.own.complex {
            walk_complex(c, &mut visit);
        }
        for schema in self.imports.iter().filter(|s| s.tns == DCML) {
            for c in &schema.complex {
                let name = c.name.clone().expect("named");
                if used.contains(&name) {
                    add_unique(
                        &mut out,
                        Context {
                            name,
                            ns: DCML.to_string(),
                            holders: Vec::new(),
                            ty: ContextType::Complex(c.clone()),
                        },
                    );
                }
            }
        }
        // Holders: the elements declared with each named type.
        let mut holders: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for schema in self.schemas() {
            let mut visit = |e: &Element| {
                if let TypeRef::Named(q) = &e.ty {
                    holders
                        .entry(q.name.clone())
                        .or_default()
                        .push(e.name.clone());
                }
            };
            for e in &schema.elements {
                walk_element(e, &mut visit);
            }
            for c in &schema.complex {
                walk_complex(c, &mut visit);
            }
        }
        for c in &mut out {
            if let ContextType::Complex(t) = &c.ty {
                if t.name.is_some() {
                    let mut h = holders.remove(&c.name).unwrap_or_default();
                    h.sort();
                    h.dedup();
                    c.holders = h;
                }
            }
        }
        // Global elements of a simple type: validated on their own when they
        // sit in another schema's wildcard (an island), with no type around
        // them. One the schema's own types refer to (`ref`, the ImageScale
        // BoundaryCondition) is a child of such a type, whose rule a bad
        // value of it is.
        let mut referenced = Vec::new();
        for c in &self.own.complex {
            walk_complex(c, &mut |e: &Element| referenced.push(e.name.clone()));
        }
        for e in &self.own.elements {
            walk_element(e, &mut |e: &Element| referenced.push(e.name.clone()));
        }
        for e in &self.own.elements {
            let refs = referenced.iter().filter(|n| **n == e.name).count();
            // The global declaration itself is walked once.
            if is_simple(self, &e.ty) && refs <= 1 {
                add_unique(
                    &mut out,
                    Context {
                        name: e.name.clone(),
                        ns: self.own.tns.clone(),
                        holders: vec![e.name.clone()],
                        ty: ContextType::SimpleElement(e.clone()),
                    },
                );
            }
        }
        out
    }

    /// The particles of `c` with those of the types it extends, base first.
    pub fn particles(&self, c: &Complex) -> Vec<Particle> {
        let mut out = match &c.base {
            Some(b) => {
                let base = self
                    .complex(b)
                    .unwrap_or_else(|| panic!("base type {} not found", b.name));
                self.particles(base)
            }
            None => Vec::new(),
        };
        if let Content::Elements(p) = &c.content {
            out.extend(p.iter().cloned());
        }
        out
    }

    /// The attributes of `c` with those of the types it extends.
    pub fn attributes(&self, c: &Complex) -> Vec<Attribute> {
        let mut out = match &c.base {
            Some(b) => self.attributes(self.complex(b).expect("base type")),
            None => Vec::new(),
        };
        out.extend(c.attributes.iter().cloned());
        out
    }

    /// The simple type of `c`'s text, if it has simple content.
    pub fn simple_content<'s>(&'s self, c: &'s Complex) -> Option<&'s TypeRef> {
        match &c.content {
            Content::Simple(t) => Some(t),
            Content::Elements(_) => c
                .base
                .as_ref()
                .and_then(|b| self.complex(b))
                .and_then(|b| self.simple_content(b)),
        }
    }

    /// The kinds of error a context can have.
    pub fn kinds(&self, ctx: &Context) -> Vec<Kind> {
        let c = match &ctx.ty {
            ContextType::SimpleElement(e) => {
                return if can_be_invalid(self, &e.ty) {
                    vec![Kind::ValueInvalid]
                } else {
                    Vec::new()
                };
            }
            ContextType::Complex(c) => c,
        };
        // Any content is allowed: no error belongs to it.
        if c.open {
            return Vec::new();
        }
        let particles = self.particles(c);
        let attributes = self.attributes(c);
        let mut kinds = Vec::new();
        let required = |p: &Particle| match p {
            Particle::Element(e) => e.min > 0,
            Particle::Any { min, .. } => *min > 0,
        };
        if particles.iter().any(required) {
            kinds.push(Kind::ElementMissing);
        }
        kinds.push(Kind::UnexpectedElement);
        let value = particles.iter().any(|p| match p {
            Particle::Element(e) => is_simple(self, &e.ty) && can_be_invalid(self, &e.ty),
            Particle::Any { .. } => false,
        }) || attributes.iter().any(|a| can_be_invalid(self, &a.ty))
            || self
                .simple_content(c)
                .is_some_and(|t| can_be_invalid(self, t));
        if value {
            kinds.push(Kind::ValueInvalid);
        }
        if attributes.iter().any(|a| a.required) {
            kinds.push(Kind::AttributeMissing);
        }
        kinds.push(Kind::UnexpectedAttribute);
        kinds
    }
}

/// A type a schema error can belong to.
#[derive(Debug, Clone)]
pub struct Context {
    /// The type's name, or for an anonymous type (and a simple-typed global
    /// element) the element's name.
    pub name: String,
    pub ns: String,
    /// The elements declared with a named type (empty for an anonymous
    /// one, whose element is `name`).
    pub holders: Vec<String>,
    pub ty: ContextType,
}

#[derive(Debug, Clone)]
pub enum ContextType {
    Complex(Complex),
    SimpleElement(Element),
}

impl Context {
    /// The element names a message or description can use.
    pub fn elements(&self) -> Vec<String> {
        if self.holders.is_empty() {
            vec![self.name.clone()]
        } else {
            self.holders.clone()
        }
    }
}

fn add_unique(out: &mut Vec<Context>, c: Context) {
    if let Some(prev) = out.iter().find(|p| p.name == c.name) {
        panic!("two types named {} in {}", c.name, prev.ns);
    }
    out.push(c);
}

fn collect_element(e: &Element, add: &mut impl FnMut(Context)) {
    if let TypeRef::Complex(c) = &e.ty {
        add(Context {
            name: e.name.clone(),
            ns: e.ns.clone(),
            holders: Vec::new(),
            ty: ContextType::Complex((**c).clone()),
        });
        collect_complex(c, add);
    }
}

fn collect_complex(c: &Complex, add: &mut impl FnMut(Context)) {
    if let Content::Elements(ps) = &c.content {
        for p in ps {
            if let Particle::Element(e) = p {
                collect_element(e, add);
            }
        }
    }
}

fn walk_element(e: &Element, visit: &mut impl FnMut(&Element)) {
    visit(e);
    if let TypeRef::Complex(c) = &e.ty {
        walk_complex(c, visit);
    }
}

fn walk_complex(c: &Complex, visit: &mut impl FnMut(&Element)) {
    if let Content::Elements(ps) = &c.content {
        for p in ps {
            if let Particle::Element(e) = p {
                walk_element(e, visit);
            }
        }
    }
}

/// Whether `t` is a simple type.
pub fn is_simple(set: &Set, t: &TypeRef) -> bool {
    match t {
        TypeRef::Simple(_) => true,
        TypeRef::Complex(_) => false,
        TypeRef::Named(q) if q.ns == XS => true,
        TypeRef::Named(q) => set.simple(q).is_some(),
    }
}

/// Built-in types every text is a value of (the validator accepts any
/// `xs:anyURI` text, see `configure` in `src/xsd/mod.rs`).
const ANY_TEXT: &[&str] = &[
    "string",
    "normalizedString",
    "token",
    "anyURI",
    "anySimpleType",
];

/// Whether some text is not a value of simple type `t`.
pub fn can_be_invalid(set: &Set, t: &TypeRef) -> bool {
    match t {
        TypeRef::Complex(_) => false,
        TypeRef::Named(q) if q.ns == XS => !ANY_TEXT.contains(&q.name.as_str()),
        TypeRef::Named(q) if q.ns == XMLDSIG => false,
        TypeRef::Named(q) => match set.simple(q) {
            Some(s) => simple_can_be_invalid(set, s),
            None => false,
        },
        TypeRef::Simple(s) => simple_can_be_invalid(set, s),
    }
}

fn simple_can_be_invalid(set: &Set, s: &Simple) -> bool {
    if !s.patterns.is_empty() || !s.enumerations.is_empty() || s.length.is_some() {
        return true;
    }
    if s.min_length.is_some_and(|n| n > 0) {
        return true;
    }
    match &s.base {
        SimpleBase::Restriction(b) | SimpleBase::List(b) => can_be_invalid(set, b),
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Values
// ─────────────────────────────────────────────────────────────────────────────

/// A value of each pattern the vendored schemas use.
const PATTERN_VALUES: &[(&str, &str)] = &[
    (
        "urn:uuid:[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}",
        "urn:uuid:3f1c0b0e-5d6a-4c1e-9a1b-2c3d4e5f6a7b",
    ),
    ("[-+]?[0-9]+ 0*[1-9][0-9]*", "24 1"),
    ("[0-9][0-9]:[0-5][0-9]:[0-5][0-9]", "01:00:00"),
    (
        "[0-2][0-9](:|/|;|,|\\.|\\+|\\-)[0-5][0-9](:|/|;|,|\\.|\\+|\\-)[0-5][0-9](:|/|;|,|\\.|\\+|\\-)[0-5][0-9]",
        "00:00:00:00",
    ),
    ("[a-zA-Z][a-zA-Z0-9-]*", "Macro1"),
];

/// A valid value of simple type `t`.
pub fn valid_value(set: &Set, t: &TypeRef) -> String {
    match t {
        TypeRef::Named(q) if q.ns == XS => builtin_value(&q.name).to_string(),
        TypeRef::Named(q) => valid_simple(
            set,
            set.simple(q)
                .unwrap_or_else(|| panic!("simple type {} not found", q.name)),
        ),
        TypeRef::Simple(s) => valid_simple(set, s),
        TypeRef::Complex(_) => panic!("not a simple type"),
    }
}

fn valid_simple(set: &Set, s: &Simple) -> String {
    if let Some(p) = s.patterns.first() {
        return PATTERN_VALUES
            .iter()
            .find(|(pattern, _)| pattern == p)
            .map(|(_, v)| v.to_string())
            .unwrap_or_else(|| {
                panic!("no value known for pattern {p} (add one to PATTERN_VALUES)")
            });
    }
    if let Some(e) = s.enumerations.first() {
        return e.clone();
    }
    match &s.base {
        SimpleBase::Restriction(TypeRef::Simple(inner))
            if matches!(inner.base, SimpleBase::List(_)) =>
        {
            let SimpleBase::List(item) = &inner.base else {
                unreachable!()
            };
            let n = s.length.or(s.min_length).unwrap_or(1).max(1);
            vec![valid_value(set, item); n as usize].join(" ")
        }
        SimpleBase::Restriction(b) => valid_value(set, b),
        SimpleBase::List(item) => {
            let n = s.length.or(s.min_length).unwrap_or(1).max(1);
            vec![valid_value(set, item); n as usize].join(" ")
        }
    }
}

fn builtin_value(name: &str) -> &'static str {
    match name {
        "string" | "normalizedString" | "token" | "anySimpleType" => "text",
        "anyURI" => "urn:example:x",
        "boolean" => "true",
        "dateTime" => "2020-01-01T00:00:00Z",
        "positiveInteger" | "unsignedShort" | "unsignedInt" | "long" | "int" | "integer" => "1",
        "decimal" => "0",
        "nonNegativeInteger" => "0",
        "language" => "en",
        "base64Binary" => "AAAA",
        other => panic!("no value known for xs:{other}"),
    }
}

/// A text that is not a value of simple type `t` (which
/// [`can_be_invalid`]).
pub fn invalid_value(set: &Set, t: &TypeRef) -> String {
    // An empty list is too short for a list with a minimum length whose
    // items take any text; any other type rejects this text.
    let list_of_any = |s: &Simple| {
        s.min_length.is_some_and(|n| n > 0)
            && match &s.base {
                SimpleBase::Restriction(TypeRef::Simple(inner)) => match &inner.base {
                    SimpleBase::List(item) => !can_be_invalid(set, item),
                    _ => false,
                },
                SimpleBase::List(item) => !can_be_invalid(set, item),
                _ => false,
            }
    };
    let simple = match t {
        TypeRef::Named(q) if q.ns != XS => set.simple(q),
        TypeRef::Simple(s) => Some(&**s),
        _ => None,
    };
    if simple.is_some_and(list_of_any) {
        String::new()
    } else {
        "?!".to_string()
    }
}
