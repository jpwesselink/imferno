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
//! SequenceList / ExtensionProperties, and the ST 2067-21 `MaxCLL` /
//! `MaxFALL`. A lax wildcard validates an element whose global declaration
//! is known, so these are checked when that declaration exists and skipped
//! when it does not, exactly as lax processing prescribes. The ST 2067-2
//! declarations are typed with the CPL's own types (`cpl:SequenceType`);
//! for those islands the 2067-2 declarations are merged into the CPL schema
//! and the island's 2067-2 namespace is mapped onto the CPL namespace.
//!
//! Islands keep their source position: the cut-out text is preceded by as
//! many line breaks and spaces as preceded it in the original document, and
//! the in-scope namespace declarations are added to the island's start tag
//! (same line), so line numbers in the findings are those of the original
//! document.

use std::borrow::Cow;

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
/// schema imferno does not have (e.g. the ST 2067-101 OPL macro types), so
/// the element was not checked, which is not the same as invalid. Returns
/// the remaining errors and the skipped `{ns}T` names. A type in a known
/// namespace that does not exist stays an error.
pub(super) fn split_unknown_xsi_types(
    errors: Vec<uppsala::ValidationError>,
    doc: &Document,
    known: &[&str],
) -> (Vec<uppsala::ValidationError>, Vec<String>) {
    let mut kept = Vec::new();
    let mut skipped = Vec::new();
    for err in errors {
        let foreign = err
            .message
            .strip_prefix("xsi:type '")
            .and_then(|r| r.split_once("' not found"))
            .and_then(|(qname, _)| {
                let (prefix, local) = qname.split_once(':').unwrap_or(("", qname));
                let node = element_at(doc, err.line?, err.column?)?;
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
    (kept, skipped)
}

fn element_at(doc: &Document, line: usize, column: usize) -> Option<NodeId> {
    let root = doc.document_element()?;
    std::iter::once(root)
        .chain(doc.descendants(root))
        .find(|&n| {
            doc.element(n).is_some() && doc.node_line(n) == line && doc.node_column(n) == column
        })
}

fn resolve_prefix(doc: &Document, node: NodeId, prefix: &str) -> Option<String> {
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
}

/// A compiled island validator and the global elements its schema declares.
struct IslandSchema {
    validator: uppsala::XsdValidator,
    globals: Vec<String>,
}

/// Validate the islands of `doc` (see the module docs).
pub(super) fn validate_islands(
    src: &str,
    doc: &Document,
    primary_xsd: &str,
    prepared: &Prepared,
    foreign: &[Foreign],
    cpl_id: Option<crate::assetmap::ImfUuid>,
    schema: XsdSchema,
) -> Vec<ValidationIssue> {
    let has_ds = !(prepared.typed.is_empty() && prepared.refs.is_empty());
    if !has_ds && foreign.is_empty() {
        return Vec::new();
    }
    let Some(root) = doc.document_element() else {
        return Vec::new();
    };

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
                issues.push(position_issue(
                    doc,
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
                        format!("XSD validation aborted: schema for {island_ns}: {e}"),
                    )
                    .with_location(cpl_location(cpl_id)),
                );
                return issues;
            }
        };
        // Lax processing: an element without a global declaration is not
        // assessed. (A renamed root always has one.)
        if rename.is_none() && !island_schema.globals.iter().any(|g| g == local) {
            continue;
        }

        let Some(mut text) = island_text(src, doc, node, rename) else {
            continue;
        };
        if collapse {
            text = collapse_namespace(&text, island_ns, &prepared.tns);
        }
        let island = match uppsala::parse(&text) {
            Ok(d) => d,
            // The island is a well-formed part of a well-formed document;
            // a parse failure here is an engine fault, not a finding.
            Err(e) => {
                issues.push(
                    ValidationIssue::from_rule(
                        &xsd::ValidationAborted,
                        schema,
                        format!("XSD validation aborted: failed to cut out <{local}>: {e:?}"),
                    )
                    .with_location(cpl_location(cpl_id)),
                );
                continue;
            }
        };
        for err in super::drop_redundant(island_schema.validator.validate(&island)) {
            let mut issue = super::translate(err, cpl_id, schema);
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
    issues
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
    let merged = merge_into_primary(primary_xsd, f.xsd, f.ns, &prepared.tns)?;
    let merged = prepare(&super::inline_dcml_types(&merged)).text;
    compile(&merged, globals)
}

fn compile(text: &str, globals: Vec<String>) -> Result<IslandSchema, String> {
    let doc = uppsala::parse(text).map_err(|e| format!("{e:?}"))?;
    let mut validator = uppsala::XsdValidator::from_schema(&doc).map_err(|e| format!("{e:?}"))?;
    super::configure(&mut validator);
    Ok(IslandSchema { validator, globals })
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

/// Append the top-level declarations of `foreign_xsd` (target namespace
/// `foreign_ns`) to `primary_xsd` (target namespace `tns`), re-targeted to
/// `tns`: every child keeps the foreign root's namespace bindings, with the
/// foreign namespace rebound to `tns`. Imports and annotations are dropped.
fn merge_into_primary(
    primary_xsd: &str,
    foreign_xsd: &str,
    foreign_ns: &str,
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
        let uri = if uri.as_ref() == foreign_ns {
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

/// Rebind every `xmlns` / `xmlns:p` declaration of `from` in `text` to `to`.
fn collapse_namespace(text: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("xmlns") {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        // xmlns[:prefix] = "value"
        let name_len = tail
            .find(|c: char| c.is_whitespace() || c == '=')
            .unwrap_or(tail.len());
        let after_name = &tail[name_len..];
        let trimmed = after_name.trim_start();
        let replaced = trimmed.strip_prefix('=').and_then(|v| {
            let v = v.trim_start();
            let quote = v.chars().next().filter(|q| *q == '"' || *q == '\'')?;
            let body = &v[1..];
            let end = body.find(quote)?;
            (&body[..end] == from).then(|| {
                let consumed = tail.len() - body[end + 1..].len();
                (
                    format!("{}={quote}{to}{quote}", &tail[..name_len]),
                    consumed,
                )
            })
        });
        match replaced {
            Some((decl, consumed)) => {
                out.push_str(&decl);
                rest = &tail[consumed..];
            }
            None => {
                out.push_str("xmlns");
                rest = &tail[5..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn cpl_location(cpl_id: Option<crate::assetmap::ImfUuid>) -> Location {
    match cpl_id {
        Some(id) => Location::new().with_cpl(id),
        None => Location::new(),
    }
}

fn position_issue(
    doc: &Document,
    node: NodeId,
    message: String,
    cpl_id: Option<crate::assetmap::ImfUuid>,
    schema: XsdSchema,
) -> ValidationIssue {
    let line = doc.node_line(node);
    let column = doc.node_column(node);
    let mut loc = cpl_location(cpl_id);
    if let Some(e) = doc.element(node) {
        loc = loc.with_path(e.name.local_name.to_string());
    }
    ValidationIssue::from_rule(
        &xsd::UnexpectedElement,
        schema,
        format!("{message} (at line {line}, column {column})"),
    )
    .with_location(loc)
}

/// Cut the element `node` out of `src` as a standalone document that keeps
/// its line/column position. With `rename`, the root becomes the xmldsig
/// element of that name.
fn island_text(src: &str, doc: &Document, node: NodeId, rename: Option<&str>) -> Option<String> {
    let range = doc.node_range(node)?;
    let text = src.get(range)?;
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
            decls.push((p.to_string(), uri.to_string()));
        }
    }

    let name_end = text[1..]
        .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
        .map(|i| i + 1)?;
    let original_name = &text[1..name_end];
    let new_name: Cow<str> = match rename {
        Some(element) => Cow::Owned(format!("{ISLAND_DS_PREFIX}:{element}")),
        None => Cow::Borrowed(original_name),
    };

    let mut out = String::with_capacity(text.len() + 256);
    let line = doc.node_line(node);
    let column = doc.node_column(node);
    out.push_str(&"\n".repeat(line.saturating_sub(1)));
    out.push_str(&" ".repeat(column.saturating_sub(1)));
    out.push('<');
    out.push_str(&new_name);
    if rename.is_some() {
        out.push_str(&format!(
            " xmlns:{ISLAND_DS_PREFIX}=\"{}\"",
            escape_attr(XMLDSIG_NS)
        ));
    }
    for (p, uri) in &decls {
        if p.is_empty() {
            out.push_str(&format!(" xmlns=\"{}\"", escape_attr(uri)));
        } else {
            out.push_str(&format!(" xmlns:{p}=\"{}\"", escape_attr(uri)));
        }
    }
    let body = &text[name_end..];
    if rename.is_some() && !body.trim_end().ends_with("/>") {
        let close = body.rfind("</")?;
        out.push_str(&body[..close]);
        out.push_str(&format!("</{new_name}>"));
    } else {
        out.push_str(body);
    }
    Some(out)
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
    fn merged_core_constraints_do_not_collide_with_the_cpl_schema() {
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
