//! In-memory composition of a primary schema with the schemas of the
//! namespaces it imports.
//!
//! SMPTE schemas `xs:import` other namespaces without a `schemaLocation`:
//! the W3C XML Signature namespace (`ds:KeyInfoType`, `ds:Signature`,
//! `ds:DigestMethodType`, `ds:SignatureType`) in every CPL/PKL/SCM/OPL
//! schema. uppsala can only resolve an import from the filesystem, which
//! wasm32 does not have, and since 0.12 an unresolved component is a hard
//! "not found" error on any instance that uses it.
//!
//! A single schema document has a single target namespace, so the imported
//! declarations cannot simply be pasted into the primary schema. Instead
//! the instance is validated in two passes:
//!
//! 1. **Primary pass.** The primary schema is rewritten so that every
//!    reference into the xmldsig namespace becomes a `skip` slot of the same
//!    cardinality: `type="ds:T"` becomes an opaque complex type, and
//!    `<xs:element ref="ds:E"/>` becomes an `xs:any` restricted to the
//!    xmldsig namespace. Everything outside those slots validates exactly as
//!    before.
//! 2. **Island pass.** Each subtree that sat in such a slot (an "island")
//!    is cut out of the instance source and validated on its own against the
//!    vendored W3C schema (`specs/xmldsig-core-schema.xsd`). A `ds:`-namespace
//!    element is validated as itself; an element of the primary namespace
//!    whose declared type was `ds:T` (e.g. `Signer`, type `ds:KeyInfoType`)
//!    is validated as the xmldsig global element of that type (`ds:KeyInfo`).
//!    A `ds:` element in a slot that the primary schema reserves for a
//!    specific element (`ref="ds:Signature"`) must be that element.
//!
//! The same island pass covers elements that sit in a lax `##other`
//! wildcard of the primary schema and belong to a namespace imferno has a
//! schema for (a [`Foreign`]): the ST 2067-2 Core Constraints sequences
//! (`cc:MainImageSequence`, ...) and `ApplicationIdentification` in a CPL's
//! SequenceList / ExtensionProperties, the ST 2067-21 `MaxCLL` /
//! `MaxFALL`, and the plug-in sequences and Virtual Track Parameter Sets of
//! ST 2067-202, 203 and 204. A lax wildcard validates an element whose global declaration
//! is known, so these are checked when that declaration exists and skipped
//! when it does not, exactly as lax processing prescribes. The ST 2067-2
//! and plug-in declarations are typed with the CPL's own types
//! (`cpl:SequenceType`); for those islands the declarations are merged into
//! the CPL schema and the island's namespace is mapped onto the CPL
//! namespace. The macros of an OPL are islands of the same kind, cut out
//! by the `macros` module.
//!
//! Islands are cut out as they are, with the in-scope namespace
//! declarations added to their start tag. The island text records which of
//! its bytes were copied from where in the original document, so a finding
//! in an island is reported at its line and column in the original
//! document. Islands are not padded to their original position: that would
//! make the pass quadratic in the size of the document.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;

use uppsala::{Document, NodeId, NodeKind};

use crate::catalogue::xsd::{self, XsdSchema};
use crate::diagnostics::{Location, ValidationIssue};

/// W3C XML Signature namespace (XMLDSIG Core, 2nd edition).
pub(super) const XMLDSIG_NS: &str = "http://www.w3.org/2000/09/xmldsig#";

/// W3C `xmldsig-core-schema.xsd`, vendored unmodified (it carries a
/// DOCTYPE, which [`strip_doctype`] removes before parsing).
const XMLDSIG_XSD: &str = include_str!("../../specs/xmldsig-core-schema.xsd");

/// Prefix used inside the instance islands for a renamed xmldsig root. Chosen
/// so it cannot clash with a prefix the document itself uses.
const ISLAND_DS_PREFIX: &str = "imfernods";

/// Name of the opaque type that stands in for a `ds:` type in the primary
/// schema.
const OPAQUE_TYPE: &str = "ImfernoXmldsigContent";

/// xmldsig types the SMPTE schemas use for their own elements, and the
/// xmldsig global element declared with that type. An island typed `T` is
/// validated as that element.
const DS_TYPE_ELEMENTS: &[(&str, &str)] = &[
    ("KeyInfoType", "KeyInfo"),
    ("DigestMethodType", "DigestMethod"),
    ("SignatureType", "Signature"),
];

/// A primary schema rewritten for the two-pass validation.
pub(super) struct Prepared {
    /// Schema text for the primary pass.
    pub text: String,
    /// Target namespace of the primary schema.
    tns: String,
    /// Local names of primary-namespace elements declared with a `ds:` type,
    /// with the xmldsig global element they are validated as.
    typed: Vec<(String, &'static str)>,
    /// xmldsig global elements the primary schema references (`ref="ds:E"`).
    refs: Vec<String>,
}

/// Rewrite the xmldsig references of `xsd_src` (see the module docs).
/// Schemas without an xmldsig binding come back with no islands.
pub(super) fn prepare(xsd_src: &str) -> Prepared {
    let tns = root_attr(xsd_src, "targetNamespace").unwrap_or_default();
    let mut prepared = Prepared {
        text: xsd_src.to_string(),
        tns,
        typed: Vec::new(),
        refs: Vec::new(),
    };
    let Some(prefix) = prefix_for(xsd_src, XMLDSIG_NS) else {
        return prepared;
    };

    let mut out = String::with_capacity(xsd_src.len() + 512);
    let mut rest = xsd_src;
    // Walk the `<xs:element` start tags; rewrite those that name a ds type
    // or reference a ds element.
    while let Some(start) = rest.find("<xs:element") {
        let Some(end_rel) = rest[start..].find('>') else {
            break;
        };
        let end = start + end_rel + 1;
        let tag = &rest[start..end];
        out.push_str(&rest[..start]);
        out.push_str(&rewrite_element_tag(tag, &prefix, &mut prepared));
        rest = &rest[end..];
    }
    out.push_str(rest);

    if prepared.typed.is_empty() && prepared.refs.is_empty() {
        return prepared;
    }
    let definition = format!(
        r###"
  <xs:complexType name="{OPAQUE_TYPE}" mixed="true">
    <xs:sequence>
      <xs:any namespace="##any" processContents="skip" minOccurs="0" maxOccurs="unbounded"/>
    </xs:sequence>
    <xs:anyAttribute namespace="##any" processContents="skip"/>
  </xs:complexType>
"###
    );
    prepared.text = add_root_prefix_and_definitions(&out, "imfxmldsig", &prepared.tns, &definition);
    prepared
}

/// Rewrite one `<xs:element ...>` start tag (see [`prepare`]).
fn rewrite_element_tag(tag: &str, ds_prefix: &str, prepared: &mut Prepared) -> String {
    if let Some(ty) = attr(tag, "type") {
        if let Some(local) = ty.strip_prefix(&format!("{ds_prefix}:")) {
            if let (Some(name), Some((_, element))) = (
                attr(tag, "name"),
                DS_TYPE_ELEMENTS.iter().find(|(t, _)| *t == local),
            ) {
                prepared.typed.push((name.to_string(), element));
                return tag.replace(
                    &format!("type=\"{ty}\""),
                    &format!("type=\"imfxmldsig:{OPAQUE_TYPE}\""),
                );
            }
        }
    }
    if let Some(r) = attr(tag, "ref") {
        if let Some(local) = r.strip_prefix(&format!("{ds_prefix}:")) {
            prepared.refs.push(local.to_string());
            let mut any = format!(r#"<xs:any namespace="{XMLDSIG_NS}" processContents="skip""#);
            for occurs in ["minOccurs", "maxOccurs"] {
                if let Some(v) = attr(tag, occurs) {
                    any.push_str(&format!(r#" {occurs}="{v}""#));
                }
            }
            any.push_str(if tag.trim_end().ends_with("/>") {
                "/>"
            } else {
                ">"
            });
            return any;
        }
    }
    tag.to_string()
}

/// Split off uppsala's "xsi:type 'p:T' not found" errors whose prefix
/// resolves to a namespace outside `known`: the instance names a type from a
/// schema imferno does not have (e.g. an OPL macro of another standard), so
/// the element was not checked, which is not the same as invalid. Returns
/// the remaining errors and adds the skipped `{ns}T` names to `skipped`. A
/// type in a known namespace that does not exist stays an error. `src` is
/// the text `doc` was parsed from.
pub(super) fn split_unknown_xsi_types(
    errors: Vec<uppsala::ValidationError>,
    doc: &Document,
    src: &str,
    known: &[&str],
    skipped: &mut Vec<String>,
) -> Vec<uppsala::ValidationError> {
    let mut kept = Vec::new();
    // Built on the first "xsi:type not found" error only.
    let mut elements: Option<HashMap<(usize, usize), NodeId>> = None;
    for err in errors {
        let foreign = err
            .message
            .strip_prefix("xsi:type '")
            .and_then(|r| r.split_once("' not found"))
            .and_then(|(qname, _)| {
                let (prefix, local) = qname.split_once(':').unwrap_or(("", qname));
                let at = elements.get_or_insert_with(|| element_positions(doc, src));
                let node = *at.get(&(err.line?, err.column?))?;
                let ns = resolve_prefix(doc, node, prefix)?;
                (!known.contains(&ns.as_str())).then(|| format!("{{{ns}}}{local}"))
            });
        match foreign {
            Some(name) => {
                if !skipped.contains(&name) {
                    skipped.push(name);
                }
            }
            None => kept.push(err),
        }
    }
    kept
}

/// Every element of `doc` (parsed from `src`) by its line and column.
pub(super) fn element_positions(doc: &Document, src: &str) -> HashMap<(usize, usize), NodeId> {
    let lines = LineIndex::new(src);
    let Some(root) = doc.document_element() else {
        return HashMap::new();
    };
    std::iter::once(root)
        .chain(doc.descendants(root))
        .filter(|&n| doc.element(n).is_some())
        .filter_map(|n| Some((lines.position(doc.node_range(n)?.start), n)))
        .collect()
}

/// Byte offsets of the line breaks of a text, for line/column lookups in
/// O(log n). (uppsala's `node_line` / `node_column` scan the document from
/// its start on every call.) Lines and columns are 1-based; a column counts
/// bytes, as uppsala's do.
pub(crate) struct LineIndex {
    newlines: Vec<usize>,
}

impl LineIndex {
    pub(crate) fn new(text: &str) -> Self {
        LineIndex {
            newlines: text
                .bytes()
                .enumerate()
                .filter(|(_, b)| *b == b'\n')
                .map(|(i, _)| i)
                .collect(),
        }
    }

    pub(super) fn position(&self, byte: usize) -> (usize, usize) {
        let line = self.newlines.partition_point(|&nl| nl < byte);
        let start = match line {
            0 => 0,
            n => self.newlines[n - 1] + 1,
        };
        (line + 1, byte - start + 1)
    }

    /// Byte offset of `(line, column)`, if that line exists.
    pub(crate) fn offset(&self, line: usize, column: usize) -> Option<usize> {
        let start = match line {
            0 => return None,
            1 => 0,
            n => self.newlines.get(n - 2)? + 1,
        };
        Some(start + column.saturating_sub(1))
    }
}

pub(super) fn resolve_prefix(doc: &Document, node: NodeId, prefix: &str) -> Option<String> {
    std::iter::once(node)
        .chain(doc.ancestors(node))
        .filter_map(|n| doc.element(n))
        .find_map(|e| {
            e.namespace_declarations
                .iter()
                .find(|(p, _)| p.as_ref() == prefix)
                .map(|(_, uri)| uri.to_string())
        })
}

/// Namespaces whose components the primary pass can resolve.
pub(super) fn known_namespaces<'a>(prepared: &'a Prepared, foreign: &[Foreign]) -> Vec<&'a str> {
    let mut known = vec![prepared.tns.as_str(), XMLDSIG_NS];
    known.extend(foreign.iter().map(|f| f.ns));
    known
}

/// A namespace the primary schema reaches through a lax wildcard, with the
/// schema that declares it.
pub(super) struct Foreign {
    /// Target namespace of `xsd`.
    pub ns: &'static str,
    /// The schema text.
    pub xsd: &'static str,
    /// `xsd` declares its elements with types of the primary schema (the
    /// ST 2067-2 sequences are `cpl:SequenceType`): validate its islands
    /// against the primary schema with these declarations merged in.
    pub merge: bool,
    /// Owner of the types `xsd` declares (for the named schema rules).
    pub source: Option<crate::catalogue::xsd_named::XsdSource>,
}

/// A compiled island validator and the global elements its schema declares.
struct IslandSchema {
    validator: uppsala::XsdValidator,
    globals: Vec<String>,
}

/// Validate the islands of `doc` (see the module docs). Returns the
/// findings and, as [`split_unknown_xsi_types`] does for the primary pass,
/// the `{ns}T` names of `xsi:type`s from namespaces imferno has no schema
/// for.
pub(super) fn validate_islands(
    src: &str,
    doc: &Document,
    primary_xsd: &str,
    prepared: &Prepared,
    foreign: &[Foreign],
    cpl_id: Option<crate::assetmap::ImfUuid>,
    schema: XsdSchema,
) -> (Vec<ValidationIssue>, Vec<String>) {
    let has_ds = !(prepared.typed.is_empty() && prepared.refs.is_empty());
    let mut unchecked_types = Vec::new();
    if !has_ds && foreign.is_empty() {
        return (Vec::new(), unchecked_types);
    }
    let Some(root) = doc.document_element() else {
        return (Vec::new(), unchecked_types);
    };
    let lines = LineIndex::new(src);
    let known = known_namespaces(prepared, foreign);
    let instance = super::named::Instance::new(doc, src);

    let mut compiled: Vec<(&str, Result<IslandSchema, String>)> = Vec::new();
    let mut issues = Vec::new();
    // (node, namespace of the foreign island it lies in)
    let mut stack: Vec<(NodeId, Option<&str>)> =
        doc.children_iter(root).rev().map(|n| (n, None)).collect();
    while let Some((node, inside)) = stack.pop() {
        let Some(elem) = doc.element(node) else {
            continue;
        };
        let ns = elem.name.namespace_uri.as_deref().unwrap_or("");
        let local = elem.name.local_name.as_ref();
        let push_children = |stack: &mut Vec<(NodeId, Option<&'static str>)>,
                             inside: Option<&'static str>| {
            stack.extend(doc.children_iter(node).rev().map(|n| (n, inside)));
        };

        // What this element is: an xmldsig island (as itself or renamed to
        // the xmldsig element of its declared type), a foreign island, or
        // neither.
        let (island_ns, rename, collapse): (&str, Option<&'static str>, bool) = if has_ds
            && ns == XMLDSIG_NS
        {
            if doc.parent(node) == Some(root) && !prepared.refs.iter().any(|r| r == local) {
                // With no `ref="ds:E"` slot at all (the SCM declares its own
                // `Signature`), the element sits where the primary schema
                // expects another one, and the primary pass reports it.
                if !prepared.refs.is_empty() {
                    issues.push(position_issue(
                        doc,
                        &lines,
                        node,
                        format!(
                            "Unexpected element '{{{XMLDSIG_NS}}}{local}': the schema allows only {} here",
                            prepared
                                .refs
                                .iter()
                                .map(|r| format!("ds:{r}"))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                        cpl_id,
                        schema,
                    ));
                }
                continue;
            }
            (XMLDSIG_NS, None, false)
        } else if has_ds && ns == prepared.tns {
            match prepared.typed.iter().find(|(n, _)| n == local) {
                Some((_, element)) => (XMLDSIG_NS, Some(*element), false),
                None => {
                    push_children(&mut stack, inside_static(inside, foreign));
                    continue;
                }
            }
        } else if let Some(f) = foreign.iter().find(|f| f.ns == ns && inside != Some(f.ns)) {
            // Its content is part of this island; look inside only for
            // islands of other namespaces (e.g. ds-typed HashAlgorithm).
            push_children(&mut stack, Some(f.ns));
            (f.ns, None, f.merge)
        } else {
            push_children(&mut stack, inside_static(inside, foreign));
            continue;
        };

        let entry = match compiled.iter().position(|(n, _)| *n == island_ns) {
            Some(at) => at,
            None => {
                compiled.push((
                    island_ns,
                    island_schema(island_ns, primary_xsd, prepared, foreign),
                ));
                compiled.len() - 1
            }
        };
        let island_schema = match &compiled[entry].1 {
            Ok(s) => s,
            Err(e) => {
                issues.push(
                    ValidationIssue::from_rule(
                        &xsd::ValidationAborted,
                        schema,
                        "Skipped part of the schema check: imferno could not load the schema for it.",
                    )
                    .with_detail(format!("Schema for {island_ns}: {e}"))
                    .with_location(cpl_location(cpl_id)),
                );
                return (issues, unchecked_types);
            }
        };
        // Lax processing: an element without a global declaration is not
        // assessed. (A renamed root always has one.)
        if rename.is_none() && !island_schema.globals.iter().any(|g| g == local) {
            continue;
        }

        let collapse: &[(&str, &str)] = if collapse {
            &[(island_ns, prepared.tns.as_str())]
        } else {
            &[]
        };
        let Some(island) = Island::cut(src, doc, node, rename, collapse) else {
            continue;
        };
        let island_doc = match uppsala::parse(&island.text) {
            Ok(d) => d,
            // The island is a well-formed part of a well-formed document;
            // a parse failure here is an engine fault, not a finding.
            Err(e) => {
                issues.push(
                    ValidationIssue::from_rule(
                        &xsd::ValidationAborted,
                        schema,
                        format!(
                            "Skipped the schema check of element <{local}>: it could not be read."
                        ),
                    )
                    .with_detail(format!("Failed to cut out <{local}>: {e:?}"))
                    .with_location(cpl_location(cpl_id)),
                );
                continue;
            }
        };
        let errors = split_unknown_xsi_types(
            super::drop_redundant(island_schema.validator.validate(&island_doc)),
            &island_doc,
            &island.text,
            &known,
            &mut unchecked_types,
        );
        let island_lines = LineIndex::new(&island.text);
        for mut err in errors {
            if let (Some(line), Some(column)) = (err.line, err.column) {
                if let Some(at) = island_lines.offset(line, column) {
                    let (line, column) = lines.position(island.original_offset(at));
                    err.line = Some(line);
                    err.column = Some(column);
                }
            }
            // The types of an island belong to its own schema, or to the
            // primary one (the ST 2067-2 sequences are `cpl:SequenceType`);
            // xmldsig islands keep the generic rules.
            let sources: Vec<_> = foreign
                .iter()
                .find(|f| f.ns == island_ns)
                .and_then(|f| f.source)
                .into_iter()
                .chain(
                    (island_ns != XMLDSIG_NS)
                        .then(|| super::named::source_of(schema))
                        .flatten(),
                )
                .collect();
            let mut issue = super::translate_in(err, cpl_id, schema, &sources, Some(&instance));
            if let Some(element) = rename {
                issue.message = format!(
                    "{} (in <{local}>, declared as ds:{element}Type)",
                    issue.message
                );
                if issue.location.path.as_deref() == Some(element) {
                    issue.location.path = Some(local.to_string());
                }
            }
            issues.push(issue);
        }
    }
    (issues, unchecked_types)
}

/// `inside` with the lifetime of the foreign table (namespaces are
/// `'static` there).
fn inside_static(inside: Option<&str>, foreign: &[Foreign]) -> Option<&'static str> {
    inside.and_then(|ns| foreign.iter().find(|f| f.ns == ns).map(|f| f.ns))
}

/// Compile the schema islands of namespace `ns` are validated against.
fn island_schema(
    ns: &str,
    primary_xsd: &str,
    prepared: &Prepared,
    foreign: &[Foreign],
) -> Result<IslandSchema, String> {
    if ns == XMLDSIG_NS {
        let text = strip_doctype(XMLDSIG_XSD);
        return compile(&text, global_elements(&text)?);
    }
    let f = foreign
        .iter()
        .find(|f| f.ns == ns)
        .ok_or_else(|| format!("no schema for {ns}"))?;
    let globals = global_elements(f.xsd)?;
    if !f.merge {
        return compile(f.xsd, globals);
    }
    let merged = merge_into_primary(primary_xsd, f.xsd, &[f.ns], &prepared.tns)?;
    let merged = prepare(&super::inline_dcml_types(&merged)).text;
    compile(&merged, globals)
}

fn compile(text: &str, globals: Vec<String>) -> Result<IslandSchema, String> {
    let validator = compile_validator(text)?;
    Ok(IslandSchema { validator, globals })
}

/// The validator of schema `text`, with imferno's settings.
pub(super) fn compile_validator(text: &str) -> Result<uppsala::XsdValidator, String> {
    let doc = uppsala::parse(text).map_err(|e| format!("{e:?}"))?;
    let mut validator = uppsala::XsdValidator::from_schema(&doc).map_err(|e| format!("{e:?}"))?;
    super::configure(&mut validator);
    Ok(validator)
}

/// Names of the top-level `element` declarations of a schema.
fn global_elements(xsd_text: &str) -> Result<Vec<String>, String> {
    let doc = uppsala::parse(xsd_text).map_err(|e| format!("{e:?}"))?;
    let root = doc
        .document_element()
        .ok_or_else(|| "schema has no root".to_string())?;
    Ok(doc
        .children_iter(root)
        .filter_map(|n| doc.element(n))
        .filter(|e| e.name.local_name == "element")
        .filter_map(|e| e.get_attribute("name").map(str::to_string))
        .collect())
}

/// Append the top-level declarations of `foreign_xsd` to `primary_xsd`
/// (target namespace `tns`), re-targeted to `tns`: every child keeps the
/// foreign root's namespace bindings, with each namespace of `rebind` (the
/// foreign target namespace, and those of other schemas merged alongside)
/// rebound to `tns`. Imports and annotations are dropped.
pub(super) fn merge_into_primary(
    primary_xsd: &str,
    foreign_xsd: &str,
    rebind: &[&str],
    tns: &str,
) -> Result<String, String> {
    let doc = uppsala::parse(foreign_xsd).map_err(|e| format!("{e:?}"))?;
    let root = doc
        .document_element()
        .ok_or_else(|| "schema has no root".to_string())?;
    let mut bindings = String::new();
    for (p, uri) in &doc
        .element(root)
        .ok_or("schema has no root")?
        .namespace_declarations
    {
        let uri = if rebind.contains(&uri.as_ref()) {
            tns
        } else {
            uri.as_ref()
        };
        if p.is_empty() {
            bindings.push_str(&format!(" xmlns=\"{}\"", escape_attr(uri)));
        } else {
            bindings.push_str(&format!(" xmlns:{p}=\"{}\"", escape_attr(uri)));
        }
    }
    let mut decls = String::new();
    for child in doc.children_iter(root) {
        let Some(e) = doc.element(child) else {
            continue;
        };
        if matches!(
            e.name.local_name.as_ref(),
            "import" | "include" | "annotation"
        ) {
            continue;
        }
        let text = doc.node_source(child).ok_or("declaration without source")?;
        let name_end = text[1..]
            .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
            .map(|i| i + 1)
            .ok_or("malformed declaration")?;
        decls.push_str("\n  ");
        decls.push_str(&text[..name_end]);
        decls.push_str(&bindings);
        decls.push_str(&text[name_end..]);
    }
    decls.push('\n');
    let close = primary_xsd
        .rfind("</xs:schema>")
        .ok_or("primary schema has no </xs:schema>")?;
    Ok(format!(
        "{}{decls}{}",
        &primary_xsd[..close],
        &primary_xsd[close..]
    ))
}

/// Ranges of the values of the `xmlns` / `xmlns:p` declarations in `text`
/// that bind `ns`.
fn namespace_rebinds(text: &str, ns: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut pos = 0;
    while let Some(rel) = text[pos..].find("xmlns") {
        let at = pos + rel;
        let tail = &text[at..];
        // xmlns[:prefix] = "value"
        let name_len = tail
            .find(|c: char| c.is_whitespace() || c == '=')
            .unwrap_or(tail.len());
        let after_name = &tail[name_len..];
        let value = after_name.trim_start().strip_prefix('=').and_then(|v| {
            let v = v.trim_start();
            let quote = v.chars().next().filter(|q| *q == '"' || *q == '\'')?;
            let body = &v[1..];
            let end = body.find(quote)?;
            let start = text.len() - body.len();
            Some(start..start + end)
        });
        match value {
            Some(range) => {
                pos = range.end + 1;
                if &text[range.clone()] == ns {
                    found.push(range);
                }
            }
            None => pos = at + 5,
        }
    }
    found
}

/// Rebind every `xmlns` / `xmlns:p` declaration of `from` in `text` to `to`.
#[cfg(test)]
fn collapse_namespace(text: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pos = 0;
    for range in namespace_rebinds(text, from) {
        out.push_str(&text[pos..range.start]);
        out.push_str(to);
        pos = range.end;
    }
    out.push_str(&text[pos..]);
    out
}

pub(super) fn cpl_location(cpl_id: Option<crate::assetmap::ImfUuid>) -> Location {
    match cpl_id {
        Some(id) => Location::new().with_cpl(id),
        None => Location::new(),
    }
}

fn position_issue(
    doc: &Document,
    lines: &LineIndex,
    node: NodeId,
    message: String,
    cpl_id: Option<crate::assetmap::ImfUuid>,
    schema: XsdSchema,
) -> ValidationIssue {
    let (line, column) = lines.position(doc.node_range(node).map_or(0, |r| r.start));
    let mut loc = cpl_location(cpl_id).with_line(line, Some(column));
    if let Some(e) = doc.element(node) {
        loc = loc.with_path(e.name.local_name.to_string());
    }
    ValidationIssue::from_rule(
        &xsd::UnexpectedElement,
        schema,
        super::schema_error_message(&xsd::UnexpectedElement, Some(line)),
    )
    .with_detail(format!("{message} (at line {line}, column {column})"))
    .with_location(loc)
}

/// An element cut out of the instance as a standalone document.
pub(super) struct Island {
    pub(super) text: String,
    /// Where each piece of `text` comes from, in order of its start in
    /// `text`.
    pieces: Vec<(usize, Origin)>,
}

enum Origin {
    /// Copied verbatim from this offset of the original document.
    Copied(usize),
    /// Added (namespace declarations, a renamed tag, a rebound namespace);
    /// stands for this offset of the original document.
    Added(usize),
}

impl Island {
    /// Cut the element `node` out of `src`. With `rename`, the root becomes
    /// the xmldsig element of that name. For each `(from, to)` of
    /// `collapse`, every declaration of namespace `from` is rebound to `to`.
    pub(super) fn cut(
        src: &str,
        doc: &Document,
        node: NodeId,
        rename: Option<&str>,
        collapse: &[(&str, &str)],
    ) -> Option<Island> {
        let range = doc.node_range(node)?;
        let text = src.get(range.clone())?;
        let elem = doc.element(node)?;

        // In-scope namespace declarations from the ancestors (nearest wins)
        // that the element does not redeclare itself.
        let mut decls: Vec<(String, String)> = Vec::new();
        let own: Vec<&str> = elem
            .namespace_declarations
            .iter()
            .map(|(p, _)| p.as_ref())
            .collect();
        for anc in doc.ancestors(node) {
            let Some(NodeKind::Element(a)) = doc.node_kind(anc) else {
                continue;
            };
            for (p, uri) in &a.namespace_declarations {
                if own.contains(&p.as_ref()) || decls.iter().any(|(q, _)| q == p.as_ref()) {
                    continue;
                }
                let uri = collapse
                    .iter()
                    .find(|(from, _)| uri.as_ref() == *from)
                    .map_or(uri.as_ref(), |(_, to)| to);
                decls.push((p.to_string(), uri.to_string()));
            }
        }

        let name_end = text[1..]
            .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
            .map(|i| i + 1)?;
        let new_name: Cow<str> = match rename {
            Some(element) => Cow::Owned(format!("{ISLAND_DS_PREFIX}:{element}")),
            None => Cow::Borrowed(&text[1..name_end]),
        };

        let mut head = format!("<{new_name}");
        if rename.is_some() {
            head.push_str(&format!(
                " xmlns:{ISLAND_DS_PREFIX}=\"{}\"",
                escape_attr(XMLDSIG_NS)
            ));
        }
        for (p, uri) in &decls {
            if p.is_empty() {
                head.push_str(&format!(" xmlns=\"{}\"", escape_attr(uri)));
            } else {
                head.push_str(&format!(" xmlns:{p}=\"{}\"", escape_attr(uri)));
            }
        }
        let mut island = Island {
            text: String::with_capacity(text.len() + head.len() + 64),
            pieces: Vec::new(),
        };
        island.add(&head, range.start);

        let body_start = range.start + name_end;
        let body = &text[name_end..];
        let (body_end, close) = if rename.is_some() && !body.trim_end().ends_with("/>") {
            (
                body_start + body.rfind("</")?,
                Some(format!("</{new_name}>")),
            )
        } else {
            (range.end, None)
        };
        let mut at = body_start;
        let mut rebinds: Vec<(Range<usize>, &str)> = collapse
            .iter()
            .flat_map(|(from, to)| {
                namespace_rebinds(&src[body_start..body_end], from)
                    .into_iter()
                    .map(move |r| (r, *to))
            })
            .collect();
        rebinds.sort_by_key(|(r, _)| r.start);
        for (value, to) in rebinds {
            island.copy(src, at..body_start + value.start);
            island.add(to, body_start + value.start);
            at = body_start + value.end;
        }
        island.copy(src, at..body_end);
        if let Some(close) = close {
            island.add(&close, body_end);
        }
        Some(island)
    }

    fn copy(&mut self, src: &str, range: Range<usize>) {
        if !range.is_empty() {
            self.pieces
                .push((self.text.len(), Origin::Copied(range.start)));
            self.text.push_str(&src[range]);
        }
    }

    fn add(&mut self, text: &str, stands_for: usize) {
        if !text.is_empty() {
            self.pieces
                .push((self.text.len(), Origin::Added(stands_for)));
            self.text.push_str(text);
        }
    }

    /// The offset in the original document of byte `at` of the island.
    pub(super) fn original_offset(&self, at: usize) -> usize {
        let i = self
            .pieces
            .partition_point(|(start, _)| *start <= at)
            .saturating_sub(1);
        match self.pieces.get(i) {
            Some((start, Origin::Copied(from))) => from + (at - start),
            Some((_, Origin::Added(from))) => *from,
            None => 0,
        }
    }
}

fn escape_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

/// Drop a `<!DOCTYPE ...>` declaration (with its internal subset). The
/// vendored W3C xmldsig schema carries one that only re-declares the `ds`
/// prefix the root element already binds.
fn strip_doctype(src: &str) -> Cow<'_, str> {
    let Some(start) = src.find("<!DOCTYPE") else {
        return Cow::Borrowed(src);
    };
    let after = &src[start..];
    let end = match (after.find('['), after.find('>')) {
        (Some(open), Some(gt)) if open < gt => after.find("]>").map(|i| i + 2),
        (_, Some(gt)) => Some(gt + 1),
        _ => None,
    };
    match end {
        Some(end) => Cow::Owned(format!("{}{}", &src[..start], &after[end..])),
        None => Cow::Borrowed(src),
    }
}

/// Value of attribute `name` in the root `<xs:schema ...>` start tag.
fn root_attr(xsd_src: &str, name: &str) -> Option<String> {
    let start = xsd_src.find("<xs:schema")?;
    let end = start + xsd_src[start..].find('>')?;
    attr(&xsd_src[start..end], name).map(str::to_string)
}

/// The prefix the root `<xs:schema>` binds to `ns`.
fn prefix_for(xsd_src: &str, ns: &str) -> Option<String> {
    let start = xsd_src.find("<xs:schema")?;
    let end = start + xsd_src[start..].find('>')?;
    let tag = &xsd_src[start..end];
    let needle = format!("=\"{ns}\"");
    let at = tag.find(&needle)?;
    let before = &tag[..at];
    let decl = before.rsplit(char::is_whitespace).next()?;
    decl.strip_prefix("xmlns:").map(str::to_string)
}

/// Value of attribute `name` in a start tag (double-quoted values).
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut search = tag;
    loop {
        let at = search.find(name)?;
        let preceded_ok = search[..at]
            .chars()
            .next_back()
            .is_some_and(char::is_whitespace);
        let after = search[at + name.len()..].trim_start();
        if preceded_ok {
            if let Some(v) = after.strip_prefix('=') {
                let v = v.trim_start().strip_prefix('"')?;
                return v.split_once('"').map(|(v, _)| v);
            }
        }
        search = &search[at + name.len()..];
    }
}

/// Bind `prefix` to `tns` on the root `<xs:schema>` tag and append
/// `definitions` as the last top-level children.
pub(super) fn add_root_prefix_and_definitions(
    xsd_src: &str,
    prefix: &str,
    tns: &str,
    definitions: &str,
) -> String {
    let (Some(root_start), Some(close)) =
        (xsd_src.find("<xs:schema"), xsd_src.rfind("</xs:schema>"))
    else {
        return xsd_src.to_string();
    };
    let Some(root_end_rel) = xsd_src[root_start..].find('>') else {
        return xsd_src.to_string();
    };
    let root_end = root_start + root_end_rel;
    let mut out = String::with_capacity(xsd_src.len() + definitions.len() + 64);
    out.push_str(&xsd_src[..root_end]);
    out.push_str(&format!(" xmlns:{prefix}=\"{tns}\""));
    out.push_str(&xsd_src[root_end..close]);
    out.push_str(definitions);
    out.push_str(&xsd_src[close..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xmldsig_schema_compiles() {
        let p = prepare("");
        let s = island_schema(XMLDSIG_NS, "", &p, &[]).expect("xmldsig schema compiles");
        assert!(s.globals.iter().any(|g| g == "Signature"));
    }

    #[test]
    fn collapse_namespace_rebinds_only_declarations() {
        let t = r#"<a xmlns:cc="urn:x" xmlns='urn:x' b="urn:x">urn:x</a>"#;
        assert_eq!(
            collapse_namespace(t, "urn:x", "urn:y"),
            r#"<a xmlns:cc="urn:y" xmlns='urn:y' b="urn:x">urn:x</a>"#
        );
    }

    #[test]
    fn merged_schemas_do_not_collide_with_the_cpl_schema() {
        for (cpl, cc) in [
            (
                super::super::IMF_CPL_2013_XSD,
                super::super::IMF_CC_2013_XSD,
            ),
            (
                super::super::IMF_CPL_2016_XSD,
                super::super::IMF_CC_2016_XSD,
            ),
            (
                super::super::IMF_CPL_2016_XSD,
                super::super::IMF_CC_2020_XSD,
            ),
            (super::super::IMF_CPL_2016_XSD, super::super::ISXD_2023_XSD),
            (super::super::IMF_CPL_2016_XSD, super::super::SADM_2023_XSD),
            (super::super::IMF_CPL_2016_XSD, super::super::ADM_2026_XSD),
            (super::super::IMF_CPL_2020_XSD, super::super::SADM_2023_XSD),
        ] {
            let cpl_names = global_names(cpl);
            for n in global_names(cc) {
                assert!(!cpl_names.contains(&n), "{n} is declared in both");
            }
        }
    }

    fn global_names(xsd: &str) -> Vec<String> {
        let doc = uppsala::parse(xsd).unwrap();
        let root = doc.document_element().unwrap();
        doc.children_iter(root)
            .filter_map(|n| doc.element(n))
            .filter_map(|e| e.get_attribute("name").map(str::to_string))
            .collect()
    }

    #[test]
    fn every_vendored_ds_reference_is_rewritten() {
        for (name, xsd) in [
            ("cpl-2013", super::super::IMF_CPL_2013_XSD),
            ("cpl-2016", super::super::IMF_CPL_2016_XSD),
            ("pkl-2007", super::super::DCI_PKL_2007_XSD),
            ("pkl-2016", super::super::IMF_PKL_2016_XSD),
            ("scm-2018", super::super::IMF_SCM_2018_XSD),
            ("opl-2014", super::super::IMF_OPL_2014_XSD),
        ] {
            let p = prepare(xsd);
            assert!(
                !p.text.contains("\"ds:"),
                "{name}: a ds: reference survived the rewrite"
            );
            assert!(!p.typed.is_empty(), "{name}: Signer is ds:KeyInfoType");
        }
    }

    #[test]
    fn strip_doctype_removes_internal_subset() {
        let s = "<?xml version=\"1.0\"?>\n<!DOCTYPE schema PUBLIC \"a\" \"b\" [ <!ENTITY x 'y'> ]>\n<schema/>";
        assert_eq!(strip_doctype(s), "<?xml version=\"1.0\"?>\n\n<schema/>");
    }
}
