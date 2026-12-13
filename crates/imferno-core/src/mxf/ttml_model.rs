//! A timed text document read once into a typed model, which the checks of
//! the document read instead of reading the text again.
//!
//! [`Model`] holds every element and every run of text of the document in
//! document order, in one arena: each element with its namespace, local
//! name, kind ([`ElementKind`]), attributes (namespace, local name, value
//! as written and normalized) and byte offset; each run of text (the text,
//! CDATA sections and references between two tags) with whether it shows
//! anything and its characters. Parents, children and siblings are indices
//! into the arena, so nothing walks the document by recursion. The parts
//! of the head the checks look for (the styles of `styling`, the regions
//! of `layout` with their nested styles, the TTML2 `initial` elements,
//! `metadata` and `ittm:altText`) and the body are found from the root.
//!
//! Derived from it, each worked out once when first asked for: the timing
//! of the body and the regions ([`Model::timing`], and the tree the
//! intermediate synchronic documents are made from), read by the same
//! [`ttml_timing::Builder`] that reads a document straight from its text.
//! The computed styles and the geometry of the regions are worked out by
//! [`crate::mxf::ttml_style::Layout`] as the document is read into the
//! model (one reading feeds both), and the intermediate synchronic
//! documents from those and the timing ([`crate::mxf::ttml_isd`]).
//!
//! The model is bounded: it keeps at most [`MAX_ELEMENTS`] elements (one
//! past what the timing model reads, so that a document too large for it
//! is found to be so from the model) and [`MAX_ATTRIBUTES`] attributes, and
//! of the text at most [`MAX_TEXT_BYTES`] bytes. Past either of the first
//! two the rest of the document is left out ([`Model::truncated`]); what is
//! derived from the model then reads the document's text where the part
//! kept does not settle it.
//!
//! [`summary`] gives a small, serialisable picture of a document: its
//! profile, its regions and the timeline of its intermediate synchronic
//! documents.

use std::borrow::Cow;
use std::cell::OnceCell;
use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::catalogue::imsc1::{self, Imsc1Edition};
use crate::catalogue::st2067_2::St2067_2Edition;
use crate::mxf::ttml_imsc::{self, Profile, TT_NS, XML_NS};
use crate::mxf::ttml_style::Show;
use crate::mxf::ttml_timing::{self, Builder, NotEvaluated, Parsed, TAttr, Tag, Timing, Tree};

/// The IMSC metadata namespace, of ittm:altText.
const ITTM_NS: &str = "http://www.w3.org/ns/ttml/profile/imsc1#metadata";

/// Most elements kept: one past those the timing model reads.
pub const MAX_ELEMENTS: usize = ttml_timing::MAX_ELEMENTS + 1;
/// Most attributes kept, of all elements.
pub const MAX_ATTRIBUTES: usize = 1 << 20;
/// Most bytes of text kept, of all runs of text.
pub const MAX_TEXT_BYTES: usize = 1 << 22;

/// The index of a node in [`Model::nodes`].
pub type NodeId = usize;

/// What an element is: the elements of the TTML namespace the checks tell
/// apart, ittm:altText, and the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementKind {
    Tt,
    Head,
    Styling,
    Style,
    /// The TTML2 `initial` element.
    Initial,
    Layout,
    Region,
    Metadata,
    Body,
    Div,
    P,
    Span,
    Br,
    /// The TTML2 `image` element.
    Image,
    Set,
    Animate,
    Audio,
    /// Another element of the TTML namespace.
    OtherTtml,
    /// ittm:altText.
    AltText,
    /// An element of another namespace, or of none.
    Foreign,
}

impl ElementKind {
    fn of(ns: &str, local: &str) -> ElementKind {
        if ns == ITTM_NS && local == "altText" {
            return ElementKind::AltText;
        }
        if ns != TT_NS {
            return ElementKind::Foreign;
        }
        match local {
            "tt" => ElementKind::Tt,
            "head" => ElementKind::Head,
            "styling" => ElementKind::Styling,
            "style" => ElementKind::Style,
            "initial" => ElementKind::Initial,
            "layout" => ElementKind::Layout,
            "region" => ElementKind::Region,
            "metadata" => ElementKind::Metadata,
            "body" => ElementKind::Body,
            "div" => ElementKind::Div,
            "p" => ElementKind::P,
            "span" => ElementKind::Span,
            "br" => ElementKind::Br,
            "image" => ElementKind::Image,
            "set" => ElementKind::Set,
            "animate" => ElementKind::Animate,
            "audio" => ElementKind::Audio,
            _ => ElementKind::OtherTtml,
        }
    }
}

/// An attribute of an element.
#[derive(Debug, Clone)]
pub struct Attribute<'a> {
    ns: u32,
    prefixed: bool,
    local: Cow<'a, str>,
    raw: Cow<'a, str>,
    value: Option<Cow<'a, str>>,
}

impl Attribute<'_> {
    /// The local name.
    pub fn local(&self) -> &str {
        &self.local
    }

    /// Whether the name has a prefix (`xml:lang`, `tts:extent`, ...).
    pub fn prefixed(&self) -> bool {
        self.prefixed
    }

    /// The value as written, references not resolved.
    pub fn raw(&self) -> &str {
        &self.raw
    }

    /// The normalized value (XML 1.0 §3.3.3); `None` when it could not be
    /// worked out.
    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }
}

/// An element.
#[derive(Debug, Clone)]
pub struct Element<'a> {
    ns: u32,
    local: Cow<'a, str>,
    kind: ElementKind,
    /// Its attributes: a range of [`Model`]'s attributes.
    attrs: (u32, u32),
    empty: bool,
}

impl Element<'_> {
    pub fn local(&self) -> &str {
        &self.local
    }

    pub fn kind(&self) -> ElementKind {
        self.kind
    }

    /// Written as an empty-element tag (`<x/>`).
    pub fn empty(&self) -> bool {
        self.empty
    }
}

/// A run of text: the text, CDATA sections and references between two
/// tags (comments and processing instructions between them do not end
/// it).
#[derive(Debug, Clone)]
pub struct TextRun {
    /// Some character is not XML white space (a character reference to
    /// white space is white space; a reference to an entity shows).
    shows: bool,
    /// Its characters, references resolved (an entity of the document's
    /// own is left out): a range of [`Model`]'s text.
    text: (u32, u32),
    /// Characters were left out past [`MAX_TEXT_BYTES`].
    cut: bool,
}

impl TextRun {
    pub fn shows(&self) -> bool {
        self.shows
    }

    /// Characters were left out past [`MAX_TEXT_BYTES`].
    pub fn cut(&self) -> bool {
        self.cut
    }
}

#[derive(Debug, Clone)]
pub enum NodeData<'a> {
    Element(Element<'a>),
    Text(TextRun),
}

/// A link to no node.
const NO_NODE: u32 = u32::MAX;

fn link(id: Option<NodeId>) -> u32 {
    id.and_then(|i| u32::try_from(i).ok())
        .filter(|i| *i != NO_NODE)
        .unwrap_or(NO_NODE)
}

fn linked(l: u32) -> Option<NodeId> {
    (l != NO_NODE).then_some(l as usize)
}

/// A node of the arena. The links are kept as 32 bits, so that a node is
/// small: the arena holds far fewer nodes than that.
#[derive(Debug, Clone)]
pub struct Node<'a> {
    at: usize,
    parent: u32,
    first_child: u32,
    next_sibling: u32,
    data: NodeData<'a>,
}

impl<'a> Node<'a> {
    /// Byte offset in the document: of the start tag of an element, of
    /// the first character of a run of text.
    pub fn at(&self) -> usize {
        self.at
    }

    pub fn parent(&self) -> Option<NodeId> {
        linked(self.parent)
    }

    pub fn first_child(&self) -> Option<NodeId> {
        linked(self.first_child)
    }

    pub fn next_sibling(&self) -> Option<NodeId> {
        linked(self.next_sibling)
    }

    pub fn data(&self) -> &NodeData<'a> {
        &self.data
    }
}

/// A timed text document as a typed model (see the module documentation).
#[derive(Debug, Default)]
pub struct Model<'a> {
    doc: &'a str,
    namespaces: Vec<Box<str>>,
    nodes: Vec<Node<'a>>,
    attrs: Vec<Attribute<'a>>,
    text: String,
    /// Where the model was cut short, when it was: the first node left out,
    /// one past the last of [`Model::nodes`]. An element that would go past
    /// [`MAX_ATTRIBUTES`] is left out whole, with all that follows it.
    truncated_at: Option<NodeId>,
    timing: OnceCell<Result<Parsed, NotEvaluated>>,
}

/// The children of a node.
pub struct Children<'m, 'a> {
    model: &'m Model<'a>,
    next: Option<NodeId>,
}

impl Iterator for Children<'_, '_> {
    type Item = NodeId;

    fn next(&mut self) -> Option<NodeId> {
        let id = self.next?;
        self.next = self.model.nodes.get(id).and_then(Node::next_sibling);
        Some(id)
    }
}

impl<'a> Model<'a> {
    /// The document the model was read from.
    pub fn doc(&self) -> &'a str {
        self.doc
    }

    pub fn nodes(&self) -> &[Node<'a>] {
        &self.nodes
    }

    /// The node `id`; `None` when the model has no such node.
    pub fn node(&self, id: NodeId) -> Option<&Node<'a>> {
        self.nodes.get(id)
    }

    /// The model was cut short (see the module documentation).
    pub fn truncated(&self) -> bool {
        self.truncated_at.is_some()
    }

    pub fn element(&self, id: NodeId) -> Option<&Element<'a>> {
        match &self.nodes.get(id)?.data {
            NodeData::Element(e) => Some(e),
            NodeData::Text(_) => None,
        }
    }

    pub fn kind(&self, id: NodeId) -> Option<ElementKind> {
        self.element(id).map(|e| e.kind)
    }

    /// The namespace of an element of this model (empty for none);
    /// `None` for an element of another model whose namespace this one
    /// does not have.
    pub fn element_ns(&self, e: &Element) -> Option<&str> {
        self.namespaces.get(e.ns as usize).map(|n| &**n)
    }

    /// The namespace of an attribute of this model (empty for none); `None`
    /// as for [`Model::element_ns`].
    pub fn attr_ns(&self, a: &Attribute) -> Option<&str> {
        self.namespaces.get(a.ns as usize).map(|n| &**n)
    }

    /// The attributes of an element (none for text).
    pub fn attrs(&self, id: NodeId) -> &[Attribute<'a>] {
        match self.element(id) {
            Some(e) => &self.attrs[e.attrs.0 as usize..e.attrs.1 as usize],
            None => &[],
        }
    }

    /// The normalized value of the attribute `ns` `local` of an element.
    pub fn attr(&self, id: NodeId, ns: &str, local: &str) -> Option<&str> {
        self.attrs(id)
            .iter()
            .find(|a| a.local == local && self.attr_ns(a) == Some(ns))
            .and_then(Attribute::value)
    }

    /// The characters of a run of text, as far as they are kept.
    pub fn text(&self, id: NodeId) -> Option<&str> {
        match &self.nodes.get(id)?.data {
            NodeData::Text(t) => self.text.get(t.text.0 as usize..t.text.1 as usize),
            NodeData::Element(_) => None,
        }
    }

    pub fn children(&self, id: NodeId) -> Children<'_, 'a> {
        Children {
            model: self,
            next: self.nodes.get(id).and_then(Node::first_child),
        }
    }

    /// The first child element of `id` of a kind.
    pub fn child(&self, id: NodeId, kind: ElementKind) -> Option<NodeId> {
        self.children(id).find(|c| self.kind(*c) == Some(kind))
    }

    /// The child elements of `id` of a kind.
    pub fn children_of_kind(
        &self,
        id: Option<NodeId>,
        kind: ElementKind,
    ) -> impl Iterator<Item = NodeId> + '_ {
        let next = id
            .and_then(|id| self.nodes.get(id))
            .and_then(Node::first_child);
        Children { model: self, next }.filter(move |c| self.kind(*c) == Some(kind))
    }

    /// The root element.
    pub fn root(&self) -> Option<NodeId> {
        self.nodes
            .first()
            .filter(|n| matches!(n.data, NodeData::Element(_)))
            .map(|_| 0)
    }

    /// The `tt` root element.
    pub fn tt(&self) -> Option<NodeId> {
        self.root()
            .filter(|r| self.kind(*r) == Some(ElementKind::Tt))
    }

    pub fn head(&self) -> Option<NodeId> {
        self.child(self.tt()?, ElementKind::Head)
    }

    pub fn body(&self) -> Option<NodeId> {
        self.child(self.tt()?, ElementKind::Body)
    }

    /// The style elements of head/styling.
    pub fn styles(&self) -> impl Iterator<Item = NodeId> + '_ {
        let styling = self
            .head()
            .and_then(|h| self.child(h, ElementKind::Styling));
        self.children_of_kind(styling, ElementKind::Style)
    }

    /// The TTML2 initial elements of head/styling.
    pub fn initials(&self) -> impl Iterator<Item = NodeId> + '_ {
        let styling = self
            .head()
            .and_then(|h| self.child(h, ElementKind::Styling));
        self.children_of_kind(styling, ElementKind::Initial)
    }

    /// The region elements of head/layout, in document order: of every
    /// head of the root and every layout of it, as the styles and the
    /// timing of the regions number them.
    pub fn regions(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.children_of_kind(self.root(), ElementKind::Head)
            .flat_map(move |h| self.children_of_kind(Some(h), ElementKind::Layout))
            .flat_map(move |l| self.children_of_kind(Some(l), ElementKind::Region))
    }

    /// The style elements nested in a region.
    pub fn region_styles(&self, region: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.children_of_kind(Some(region), ElementKind::Style)
    }

    /// The metadata elements of head.
    pub fn metadata(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.children_of_kind(self.head(), ElementKind::Metadata)
    }

    /// Every ittm:altText element, in document order.
    pub fn alt_texts(&self) -> impl Iterator<Item = NodeId> + '_ {
        (0..self.nodes.len()).filter(|i| self.kind(*i) == Some(ElementKind::AltText))
    }

    /// The xml:lang of an element itself.
    pub fn lang(&self, id: NodeId) -> Option<&str> {
        self.attr(id, XML_NS, "lang")
    }

    /// The xml:space of an element itself.
    pub fn space(&self, id: NodeId) -> Option<&str> {
        self.attr(id, XML_NS, "space")
    }

    /// The nearest xml:lang of a node or its ancestors.
    pub fn effective_lang(&self, id: NodeId) -> Option<&str> {
        let mut at = Some(id);
        while let Some(i) = at {
            if let Some(l) = self.lang(i) {
                return Some(l);
            }
            at = self.nodes.get(i).and_then(Node::parent);
        }
        None
    }

    /// The xml:id of an element.
    pub fn id(&self, id: NodeId) -> Option<&str> {
        self.attr(id, XML_NS, "id")
    }

    /// The timing of the body (see [`ttml_timing`]).
    pub fn timing(&self) -> Result<Timing, NotEvaluated> {
        self.parsed()
            .as_ref()
            .map(ttml_timing::timing_of)
            .map_err(Clone::clone)
    }

    /// The timed body and the timing of the regions, for the intermediate
    /// synchronic documents.
    pub(crate) fn tree(&self) -> Result<Tree, NotEvaluated> {
        self.parsed()
            .as_ref()
            .map(ttml_timing::tree_of)
            .map_err(Clone::clone)
    }

    /// The timing model of the document, read as the later TTML editions
    /// read it ([`ttml_timing::Reading::Later`]): the model is used only
    /// for IMSC (ST 2067-2:2016 and 2020). A use under ST 2067-2:2013 has
    /// to pass the edition through to read it as TTML 1.0 does.
    fn parsed(&self) -> &Result<Parsed, NotEvaluated> {
        self.timing.get_or_init(|| {
            self.replay()
                .unwrap_or_else(|| ttml_timing::parse(self.doc))
        })
    }

    /// The elements and text of the model handed to the timing model in
    /// document order, as the XML reader would hand them; `None` when the
    /// part of the document the model keeps does not settle it.
    fn replay(&self) -> Option<Result<Parsed, NotEvaluated>> {
        // The later reading; see [`Self::parsed`].
        let mut b = Builder::new();
        let mut open: Vec<NodeId> = Vec::new();
        for (id, n) in self.nodes.iter().enumerate() {
            while open.last().copied() != n.parent() && open.pop().is_some() {
                b.end();
            }
            let step = match &n.data {
                NodeData::Element(e) => {
                    let attrs: Vec<TAttr> = self.attrs[e.attrs.0 as usize..e.attrs.1 as usize]
                        .iter()
                        .map(|a| TAttr {
                            ns: self.attr_ns(a).unwrap_or_default(),
                            prefixed: a.prefixed,
                            local: &a.local,
                            raw: &a.raw,
                        })
                        .collect();
                    let in_tt = self.element_ns(e) == Some(TT_NS);
                    let r = b.start(n.at, in_tt, &e.local, e.empty, &attrs, false, id);
                    if !e.empty {
                        open.push(id);
                    }
                    r
                }
                NodeData::Text(t) => b.text(t.shows, id),
            };
            if let Err(e) = step {
                return Some(Err(e));
            }
        }
        if self.truncated_at.is_some() {
            return None;
        }
        while open.pop().is_some() {
            b.end();
        }
        Some(b.finish())
    }
}

/// `s` as a slice of `doc` when it is one, else a copy.
fn keep<'a>(doc: &'a str, s: &str) -> Cow<'a, str> {
    let (d, p) = (doc.as_ptr() as usize, s.as_ptr() as usize);
    if p >= d && p - d + s.len() <= doc.len() {
        if let Some(slice) = doc.get(p - d..p - d + s.len()) {
            return Cow::Borrowed(slice);
        }
    }
    Cow::Owned(s.to_owned())
}

/// Builds a [`Model`] from the events of one reading of a document (the
/// reading of [`crate::mxf::ttml`] that checks it is well-formed).
#[derive(Debug)]
pub(crate) struct ModelBuilder<'a> {
    m: Model<'a>,
    ns_ids: HashMap<Box<str>, u32>,
    /// The open elements, each with its last child so far.
    open: Vec<(NodeId, Option<NodeId>)>,
    /// The run of text the last text went into, while no tag came between.
    run: Option<NodeId>,
    elements: usize,
}

impl<'a> ModelBuilder<'a> {
    pub(crate) fn new(doc: &'a str) -> Self {
        let mut b = ModelBuilder {
            m: Model {
                doc,
                ..Model::default()
            },
            ns_ids: HashMap::new(),
            open: Vec::new(),
            run: None,
            elements: 0,
        };
        b.intern("");
        b
    }

    fn stopped(&self) -> bool {
        self.m.truncated_at.is_some()
    }

    /// The number of a namespace.
    pub(crate) fn intern(&mut self, ns: &str) -> u32 {
        if let Some(i) = self.ns_ids.get(ns) {
            return *i;
        }
        let i = u32::try_from(self.m.namespaces.len()).unwrap_or(u32::MAX);
        self.m.namespaces.push(Box::from(ns));
        self.ns_ids.insert(Box::from(ns), i);
        i
    }

    fn push(&mut self, at: usize, data: NodeData<'a>) -> NodeId {
        let id = self.m.nodes.len();
        let parent = self.open.last().map(|(p, _)| *p);
        self.m.nodes.push(Node {
            at,
            parent: link(parent),
            first_child: NO_NODE,
            next_sibling: NO_NODE,
            data,
        });
        if let Some((p, last)) = self.open.last_mut() {
            match *last {
                Some(l) => self.m.nodes[l].next_sibling = link(Some(id)),
                None => self.m.nodes[*p].first_child = link(Some(id)),
            }
            *last = Some(id);
        }
        id
    }

    /// An element starts at byte offset `at`; its attributes follow
    /// ([`ModelBuilder::attr`]). `ns` is from [`ModelBuilder::intern`].
    pub(crate) fn start(&mut self, at: usize, ns: u32, local: &str, empty: bool) {
        self.run = None;
        if self.stopped() {
            return;
        }
        self.elements += 1;
        if self.elements > MAX_ELEMENTS {
            self.m.truncated_at = Some(self.m.nodes.len());
            return;
        }
        let ns_str = &self.m.namespaces[ns as usize];
        let kind = ElementKind::of(ns_str, local);
        let n = u32::try_from(self.m.attrs.len()).unwrap_or(u32::MAX);
        let id = self.push(
            at,
            NodeData::Element(Element {
                ns,
                local: keep(self.m.doc, local),
                kind,
                attrs: (n, n),
                empty,
            }),
        );
        if !empty {
            self.open.push((id, None));
        }
    }

    /// An attribute of the element just started: its value as written,
    /// and normalized when that could be worked out.
    pub(crate) fn attr(
        &mut self,
        ns: &str,
        prefixed: bool,
        local: &str,
        raw: &str,
        value: Option<&str>,
    ) {
        if self.stopped() {
            return;
        }
        let Some(id) = self.m.nodes.len().checked_sub(1) else {
            return;
        };
        if self.m.attrs.len() >= MAX_ATTRIBUTES {
            // The element is not kept whole: leave it and what follows out.
            self.drop_last();
            return;
        }
        let ns = self.intern(ns);
        let doc = self.m.doc;
        self.m.attrs.push(Attribute {
            ns,
            prefixed,
            local: keep(doc, local),
            raw: keep(doc, raw),
            value: value.map(|v| keep(doc, v)),
        });
        let n = u32::try_from(self.m.attrs.len()).unwrap_or(u32::MAX);
        if let NodeData::Element(e) = &mut self.m.nodes[id].data {
            e.attrs.1 = n;
        }
    }

    /// Leave out the last node, the element being started, with its
    /// attributes, and stop: the model is cut short there.
    fn drop_last(&mut self) {
        let Some(n) = self.m.nodes.pop() else {
            return;
        };
        let id = self.m.nodes.len();
        if let NodeData::Element(e) = &n.data {
            self.m.attrs.truncate(e.attrs.0 as usize);
        }
        if let Some(p) = n.parent() {
            match self.child_before(p, id) {
                Some(b) => self.m.nodes[b].next_sibling = NO_NODE,
                None => self.m.nodes[p].first_child = NO_NODE,
            }
        }
        self.m.truncated_at = Some(id);
    }

    /// The child of `p` just before its last child `id`.
    fn child_before(&self, p: NodeId, id: NodeId) -> Option<NodeId> {
        let mut at = self.m.nodes[p].first_child().filter(|c| *c != id)?;
        while let Some(next) = self.m.nodes[at].next_sibling().filter(|c| *c != id) {
            at = next;
        }
        Some(at)
    }

    /// The open element ends.
    pub(crate) fn end(&mut self) {
        self.run = None;
        if !self.stopped() {
            self.open.pop();
        }
    }

    /// A piece of text in the open element at byte offset `at`: `chars`
    /// its characters (references resolved), `shows` whether it shows
    /// anything. Text outside the root element is not kept.
    pub(crate) fn text(&mut self, at: usize, chars: &str, shows: bool) {
        if self.stopped() || self.open.is_empty() {
            return;
        }
        let id = match self.run {
            Some(id) => id,
            None => {
                let n = u32::try_from(self.m.text.len()).unwrap_or(u32::MAX);
                let id = self.push(
                    at,
                    NodeData::Text(TextRun {
                        shows: false,
                        text: (n, n),
                        cut: false,
                    }),
                );
                self.run = Some(id);
                id
            }
        };
        let room = MAX_TEXT_BYTES.saturating_sub(self.m.text.len());
        let mut take = chars.len().min(room);
        while !chars.is_char_boundary(take) {
            take -= 1;
        }
        self.m.text.push_str(&chars[..take]);
        let end = u32::try_from(self.m.text.len()).unwrap_or(u32::MAX);
        if let NodeData::Text(t) = &mut self.m.nodes[id].data {
            t.shows |= shows;
            t.text.1 = end;
            t.cut |= take < chars.len();
        }
    }

    pub(crate) fn finish(self) -> Model<'a> {
        self.m
    }
}

/// Most intermediate synchronic documents in a [`Summary`].
pub const MAX_SUMMARY_ISDS: usize = 1000;
/// Most regions in a [`Summary`].
pub const MAX_SUMMARY_REGIONS: usize = 64;
/// Most characters of the text of an intermediate synchronic document in a
/// [`Summary`].
pub const MAX_EXCERPT_CHARS: usize = 120;
/// Most characters of an id in a [`Summary`].
const MAX_ID_CHARS: usize = 64;
/// Most pieces of content read of one intermediate synchronic document of
/// a [`Summary`], for its regions and its text.
const MAX_SUMMARY_KEYS: usize = 4096;

/// A small picture of a timed text document, for a report or a viewer.
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    /// The IMSC profile the Timed Text Descriptor names (for a document
    /// on its own: the one it is checked against): `text` or `image`.
    pub profile: Option<String>,
    /// The IMSC edition the ST 2067-2 edition cites (for a document on its
    /// own: the one it is checked against): `1.0` or `1.1`.
    pub edition: Option<String>,
    /// The regions of head/layout, at most [`MAX_SUMMARY_REGIONS`].
    pub regions: Vec<RegionSummary>,
    /// How many regions there are.
    pub regions_total: usize,
    /// The intermediate synchronic documents that present something, in
    /// time order, at most [`MAX_SUMMARY_ISDS`]; empty when they are not
    /// worked out (no IMSC edition applies, the document has more than
    /// [`crate::mxf::ttml_style::MAX_REGIONS`] regions, or the timing of the
    /// document is not evaluated).
    pub isds: Vec<IsdSummary>,
    /// How many there are.
    pub isds_total: usize,
    /// Why the timeline is not given, when it is not.
    pub timeline_not_evaluated: Option<String>,
}

/// A region of a [`Summary`].
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegionSummary {
    /// Its xml:id.
    pub id: Option<String>,
    /// x, y, width and height, in pixels when tts:extent of tt gives the
    /// size of the root container, else in percent of it; `None` when not
    /// known.
    pub rect: Option<[f64; 4]>,
    /// `px` or `%`, the unit of `rect`.
    pub unit: Option<String>,
}

/// An intermediate synchronic document of a [`Summary`].
#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IsdSummary {
    /// Seconds of document time.
    pub begin: f64,
    /// `None` when it lasts.
    pub end: Option<f64>,
    /// The ids of the regions it presents (`default` for the default
    /// region, the index for a region without xml:id).
    pub regions: Vec<String>,
    /// Its text, white space collapsed, at most [`MAX_EXCERPT_CHARS`]
    /// characters.
    pub text: String,
}

fn clip_chars(s: &str, max: usize) -> String {
    let mut out: String = s.chars().take(max).collect();
    if s.chars().nth(max).is_some() {
        out.push('…');
    }
    out
}

/// The words of `text` an excerpt of at most [`MAX_EXCERPT_CHARS`]
/// characters can take, however much comes before them, each with its
/// number of characters: the words up to the one past that many
/// characters, a word cut at one past that many.
fn excerpt(text: &str) -> Vec<(&str, usize)> {
    let mut out = Vec::new();
    let mut chars = 0usize;
    for w in text.split_whitespace() {
        if chars > MAX_EXCERPT_CHARS {
            break;
        }
        let w = match w.char_indices().nth(MAX_EXCERPT_CHARS + 1) {
            Some((i, _)) => &w[..i],
            None => w,
        };
        let n = w.chars().count();
        out.push((w, n));
        chars += n + 1;
    }
    out
}

/// A [`Summary`] of a timed text document `doc` (the essence of a Timed
/// Text Track File whose header metadata is `regxml`), under `spec_ed`;
/// `None` when the document is not UTF-8 or not well-formed XML.
pub fn summary(doc: &[u8], regxml: &str, spec_ed: St2067_2Edition) -> Option<Summary> {
    let text = std::str::from_utf8(doc).ok()?;
    summary_of(
        text,
        spec_ed,
        imsc1::edition_for(spec_ed),
        ttml_imsc::profile(regxml, spec_ed),
    )
}

/// [`summary`] of the document `text` read as under `spec_ed`, with IMSC
/// edition `ed` (`None`: none applies, so no timeline) and `profile`: the
/// form for a document validated on its own, whose edition and profile do
/// not come from a Track File.
pub(crate) fn summary_of(
    text: &str,
    spec_ed: St2067_2Edition,
    ed: Option<Imsc1Edition>,
    profile: Option<Profile>,
) -> Option<Summary> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let scan = ed.map(|ed| ttml_imsc::Scan::new(ed, profile));
    let (scan, model) = crate::mxf::ttml::read_model(text, spec_ed, scan)?;
    Some(summarize(&model, ed, profile, scan))
}

fn summarize(
    model: &Model,
    ed: Option<Imsc1Edition>,
    profile: Option<Profile>,
    scan: Option<ttml_imsc::Scan>,
) -> Summary {
    let layout = scan.and_then(|mut s| s.isd_layout());
    let mut out = Summary {
        profile: profile.map(|p| {
            match p {
                Profile::Text => "text",
                Profile::Image => "image",
            }
            .to_string()
        }),
        edition: ed.map(|e| crate::mxf::ttml_isd::label(e).to_string()),
        regions: Vec::new(),
        regions_total: 0,
        isds: Vec::new(),
        isds_total: 0,
        timeline_not_evaluated: None,
    };
    // The ids of the regions, from the model, as the layout numbers them.
    let ids: Vec<Option<String>> = model
        .regions()
        .map(|r| model.id(r).map(|i| clip_chars(i.trim(), MAX_ID_CHARS)))
        .collect();
    out.regions_total = ids.len();
    for (i, id) in ids.iter().enumerate().take(MAX_SUMMARY_REGIONS) {
        let rect = layout.as_ref().and_then(|l| l.rect_of(i));
        out.regions.push(RegionSummary {
            id: id.clone(),
            rect: rect.map(|(r, _)| r),
            unit: rect.map(|(_, u)| u.to_string()),
        });
    }
    let Some(ed) = ed else {
        out.timeline_not_evaluated = Some("no IMSC edition applies".to_string());
        return out;
    };
    let Some(layout) = layout else {
        out.timeline_not_evaluated = Some(format!(
            "the document has more than {} regions",
            crate::mxf::ttml_style::MAX_REGIONS
        ));
        return out;
    };
    let tree = match model.tree() {
        Ok(t) => t,
        Err(e) => {
            out.timeline_not_evaluated = Some(e.to_string());
            return out;
        }
    };
    let Some(sel) = crate::mxf::ttml_isd::select(&tree, ed, profile, &layout) else {
        out.timeline_not_evaluated =
            Some("the regions of the document could not all be read".to_string());
        return out;
    };
    let name = |key: usize| -> String {
        if key == crate::mxf::ttml_isd::DEFAULT {
            "default".to_string()
        } else {
            ids.get(key)
                .cloned()
                .flatten()
                .unwrap_or_else(|| key.to_string())
        }
    };
    let show = |key: usize| {
        if key == crate::mxf::ttml_isd::DEFAULT {
            layout.default_show
        } else {
            layout.regions[key].show
        }
    };
    // The times at which what is presented changes.
    let n = sel.selected.len();
    let mut ev = Vec::new();
    for (i, (_, key, s)) in sel.selected.iter().enumerate() {
        if show(*key) != Show::Never {
            crate::mxf::ttml_isd::events(&[*s], i, &mut ev);
        }
    }
    for (key, t) in sel.times.iter().enumerate() {
        if let (Show::Always, Some(Some(active))) = (show(key), t) {
            crate::mxf::ttml_isd::events(&[*active], n + key, &mut ev);
        }
    }
    // What is presented from each time on: at most MAX_SUMMARY_KEYS pieces
    // of content and every region presented whatever it holds, for the
    // times of the documents kept (and the end of the last).
    let mut steps: Vec<(f64, Vec<usize>)> = Vec::new();
    // The excerpt of each run of text, by node of the model, worked out
    // once however many documents present it.
    let mut excerpts: HashMap<NodeId, Vec<(&str, usize)>> = HashMap::new();
    let mut on = BTreeMap::new();
    crate::mxf::ttml_isd::sweep(ev, &mut on, |t, on, _| {
        if !on.is_empty() {
            out.isds_total += 1;
        }
        if steps.len() <= 2 * MAX_SUMMARY_ISDS {
            let keys = on
                .range(..n)
                .take(MAX_SUMMARY_KEYS)
                .chain(on.range(n..))
                .map(|(k, _)| *k)
                .collect();
            steps.push((t, keys));
        }
        true
    });
    for (i, (t, keys)) in steps.iter().enumerate() {
        if keys.is_empty() || out.isds.len() >= MAX_SUMMARY_ISDS {
            continue;
        }
        let mut regions: Vec<usize> = keys
            .iter()
            .map(|k| if *k >= n { k - n } else { sel.selected[*k].1 })
            .collect();
        regions.sort_unstable();
        regions.dedup();
        // The text of the content presented, in document order.
        let mut content: Vec<usize> = keys
            .iter()
            .filter(|k| **k < n)
            .map(|k| sel.selected[*k].0)
            .collect();
        content.sort_unstable();
        content.dedup();
        let mut text = String::new();
        let mut chars = 0usize;
        for node in content {
            let node = &tree.nodes[node];
            if node.tag != Tag::Text {
                // Nothing else holds words (a br is white space).
                continue;
            }
            let words = excerpts
                .entry(node.src)
                .or_insert_with(|| excerpt(model.text(node.src).unwrap_or_default()));
            for (w, n) in words.iter() {
                if chars > MAX_EXCERPT_CHARS {
                    break;
                }
                if !text.is_empty() {
                    text.push(' ');
                }
                text.push_str(w);
                chars += n + 1;
            }
        }
        out.isds.push(IsdSummary {
            begin: *t,
            end: steps.get(i + 1).map(|(e, _)| *e),
            regions: regions.into_iter().map(name).collect(),
            text: clip_chars(&text, MAX_EXCERPT_CHARS),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(doc: &str) -> Model<'_> {
        crate::mxf::ttml::read_model(doc, St2067_2Edition::V2020, None)
            .unwrap()
            .1
    }

    const DOC: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<tt xmlns="http://www.w3.org/ns/ttml" xmlns:tts="http://www.w3.org/ns/ttml#styling" xmlns:ttp="http://www.w3.org/ns/ttml#parameter" xmlns:ittm="http://www.w3.org/ns/ttml/profile/imsc1#metadata" xml:lang="en" ttp:frameRate="25" tts:extent="1920px 1080px">
  <head>
    <metadata><ittm:altText>A picture</ittm:altText></metadata>
    <styling><style xml:id="s1" tts:fontSize="80%"/><initial tts:color="yellow"/></styling>
    <layout>
      <region xml:id="top" tts:origin="10% 10%" tts:extent="80% 20%"><style tts:showBackground="whenActive"/></region>
      <region xml:id="bottom" tts:origin="192px 864px" tts:extent="1536px 108px"/>
    </layout>
  </head>
  <body style="s1">
    <div>
      <p region="bottom" begin="00:00:01:00" end="00:00:03:00">Hello &amp; <span xml:lang="fr">bonjour</span><br/>world</p>
      <p region="top" begin="2s" end="4s">Above</p>
    </div>
  </body>
</tt>"#;

    #[test]
    fn the_model_holds_head_and_body() {
        let m = read(DOC);
        let tt = m.tt().unwrap();
        assert_eq!(m.attr(tt, XML_NS, "lang"), Some("en"));
        let regions: Vec<_> = m.regions().map(|r| m.id(r).unwrap()).collect();
        assert_eq!(regions, ["top", "bottom"]);
        let top = m.regions().next().unwrap();
        assert_eq!(m.region_styles(top).count(), 1);
        assert_eq!(m.styles().count(), 1);
        assert_eq!(m.initials().count(), 1);
        assert_eq!(m.metadata().count(), 1);
        let alt: Vec<_> = m.alt_texts().collect();
        assert_eq!(alt.len(), 1);
        let alt_text = m.children(alt[0]).next().unwrap();
        assert_eq!(m.text(alt_text), Some("A picture"));
        let body = m.body().unwrap();
        let div = m.child(body, ElementKind::Div).unwrap();
        let p = m.child(div, ElementKind::P).unwrap();
        assert!(DOC[m.node(p).unwrap().at()..].starts_with("<p region=\"bottom\""));
        let kids: Vec<_> = m.children(p).collect();
        // "Hello & ", span, br, "world".
        assert_eq!(kids.len(), 4);
        assert_eq!(m.text(kids[0]), Some("Hello & "));
        assert_eq!(m.kind(kids[1]), Some(ElementKind::Span));
        assert_eq!(m.effective_lang(kids[1]), Some("fr"));
        assert_eq!(m.effective_lang(kids[3]), Some("en"));
        assert_eq!(m.node(kids[3]).unwrap().parent(), Some(p));
        assert!(!m.truncated());
    }

    #[test]
    fn timing_from_the_model_is_that_of_the_text() {
        for doc in [
            DOC.to_string(),
            DOC.replace("begin=\"2s\"", "begin=\"later\""),
            format!(
                "<tt xmlns=\"http://www.w3.org/ns/ttml\"><body>{}{}</body></tt>",
                "<div>".repeat(70),
                "</div>".repeat(70)
            ),
        ] {
            let m = read(&doc);
            assert_eq!(m.timing(), ttml_timing::timing(&doc), "{doc}");
        }
    }

    #[test]
    fn a_model_past_its_bounds_is_cut_short() {
        let doc = format!(
            "<tt xmlns=\"http://www.w3.org/ns/ttml\"><body><div>{}</div></body></tt>",
            "<br/>".repeat(MAX_ELEMENTS + 10)
        );
        let m = read(&doc);
        assert!(m.truncated());
        assert_eq!(m.nodes().len(), MAX_ELEMENTS);
        assert_eq!(m.timing(), Err(NotEvaluated::TooLarge));
        assert!(m.node(MAX_ELEMENTS).is_none());
    }

    #[test]
    fn an_element_past_the_attribute_bound_is_left_out() {
        let doc = "<tt><body><p a=\"1\"/><br/></body></tt>";
        let (a, v) = (&doc[13..14], &doc[16..17]);
        let mut b = ModelBuilder::new(doc);
        let tt = b.intern(TT_NS);
        let none = b.intern("");
        b.start(0, tt, "tt", false);
        b.start(4, tt, "body", false);
        b.start(10, tt, "p", true);
        for _ in 0..MAX_ATTRIBUTES {
            b.attr("", false, a, v, Some(v));
        }
        b.start(20, tt, "br", true);
        b.attr("", false, a, v, Some(v));
        b.attr("", false, a, v, Some(v));
        b.start(25, none, "x", true);
        let m = b.finish();
        assert!(m.truncated());
        // tt, body and p; br and what follows left out.
        assert_eq!(m.nodes().len(), 3);
        assert!(m.node(3).is_none());
        let body = m.body().unwrap();
        assert_eq!(m.children(body).count(), 1);
        assert_eq!(m.attrs(2).len(), MAX_ATTRIBUTES);
    }

    #[test]
    fn a_summary_of_regions_and_intermediate_synchronic_documents() {
        let regxml = "<r1:DCTimedTextDescriptor><r1:NamespaceURI>http://www.w3.org/ns/ttml/profile/imsc1.1/text</r1:NamespaceURI></r1:DCTimedTextDescriptor>";
        let s = summary(DOC.as_bytes(), regxml, St2067_2Edition::V2020).unwrap();
        assert_eq!(s.profile.as_deref(), Some("text"));
        assert_eq!(s.edition.as_deref(), Some("1.1"));
        assert_eq!(s.regions_total, 2);
        assert_eq!(s.regions[0].id.as_deref(), Some("top"));
        assert_eq!(s.regions[0].rect, Some([192.0, 108.0, 1536.0, 216.0]));
        assert_eq!(s.regions[1].unit.as_deref(), Some("px"));
        let timeline: Vec<(f64, Option<f64>, Vec<&str>, &str)> = s
            .isds
            .iter()
            .map(|i| {
                (
                    i.begin,
                    i.end,
                    i.regions.iter().map(String::as_str).collect(),
                    i.text.as_str(),
                )
            })
            .collect();
        assert_eq!(
            timeline,
            [
                (1.0, Some(2.0), vec!["bottom"], "Hello & bonjour world"),
                (
                    2.0,
                    Some(3.0),
                    vec!["top", "bottom"],
                    "Hello & bonjour world Above"
                ),
                (3.0, Some(4.0), vec!["top"], "Above"),
            ]
        );
        assert_eq!(s.isds_total, 3);
        // It round-trips through JSON.
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Summary>(&json).unwrap(), s);
        // Not well-formed: no summary.
        assert!(summary(b"<tt", regxml, St2067_2Edition::V2020).is_none());
        // The timeline is bounded.
        let many: String = (0..MAX_SUMMARY_ISDS + 500)
            .map(|i| {
                format!(
                    "<p begin=\"{i}s\" end=\"{}s\">{}</p>",
                    i + 1,
                    "x".repeat(300)
                )
            })
            .collect();
        let long = format!("<tt xmlns=\"http://www.w3.org/ns/ttml\"><body>{many}</body></tt>");
        let s = summary(long.as_bytes(), regxml, St2067_2Edition::V2020).unwrap();
        assert_eq!(s.isds.len(), MAX_SUMMARY_ISDS);
        assert_eq!(s.isds_total, MAX_SUMMARY_ISDS + 500);
        assert_eq!(s.isds[1].regions, ["default"]);
        assert_eq!(s.isds[1].end, Some(2.0));
        assert!(s.isds[1].text.chars().count() <= MAX_EXCERPT_CHARS + 1);
        // 2013 cites no IMSC edition: regions without a timeline.
        let s = summary(DOC.as_bytes(), regxml, St2067_2Edition::V2013).unwrap();
        assert!(s.isds.is_empty() && s.timeline_not_evaluated.is_some());
        assert_eq!(s.regions_total, 2);
    }

    #[test]
    fn a_long_text_shown_in_many_documents_is_read_once() {
        // One p lasting the whole document whose text is mostly white
        // space, shown in each of the many documents the short ps make.
        let regxml = "<r1:DCTimedTextDescriptor><r1:NamespaceURI>http://www.w3.org/ns/ttml/profile/imsc1.1/text</r1:NamespaceURI></r1:DCTimedTextDescriptor>";
        let long = format!("x{}y", " ".repeat(2_000_000));
        let many: String = (0..2000)
            .map(|i| format!("<p begin=\"{i}s\" end=\"{}s\">z</p>", i + 1))
            .collect();
        let doc = format!(
            "<tt xmlns=\"http://www.w3.org/ns/ttml\"><body><div><p begin=\"0s\" end=\"3000s\">{long}</p>{many}</div></body></tt>"
        );
        let s = summary(doc.as_bytes(), regxml, St2067_2Edition::V2020).unwrap();
        assert_eq!(s.isds_total, 2001);
        assert_eq!(s.isds.len(), MAX_SUMMARY_ISDS);
        assert!(s.isds.iter().all(|i| i.text == "x y z"));
        // A word longer than an excerpt is cut, as is the excerpt.
        let word = "w".repeat(1_000_000);
        let doc = format!(
            "<tt xmlns=\"http://www.w3.org/ns/ttml\"><body><div><p begin=\"0s\" end=\"3000s\">{word}</p>{many}</div></body></tt>"
        );
        let s = summary(doc.as_bytes(), regxml, St2067_2Edition::V2020).unwrap();
        let want = format!("{}…", "w".repeat(MAX_EXCERPT_CHARS));
        assert!(s.isds.iter().all(|i| i.text == want));
    }
}
