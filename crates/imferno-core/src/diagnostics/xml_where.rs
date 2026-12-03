//! Where an element is in an XML document: its line and column, found by
//! its element path.
//!
//! The XML models are read with serde and keep no positions, so a rule
//! names the element it reports by a path such as
//! `CompositionPlaylist/LocaleList/Locale[1]/RegionList/Region[1]`
//! (local names; `[n]` is the n-th, 1-based, child of that name; `*[n]` the
//! n-th child element of any name; `[Id=urn:uuid:…]` the child of that name
//! whose own `Id` child has that value, `[Id=…#2]` the second such child;
//! `[.=value]` the child whose own text is that value; a path `//step`
//! names that element anywhere in the document). After validation the package reads the
//! document once into an [`XmlIndex`] and fills in the line and column of
//! every finding that names a path (see `Imferno::enrich_locations`).

use quick_xml::events::Event;

use super::Location;

/// Most elements read from one document. Documents are size-limited when
/// they are loaded; this only bounds the work on a hostile one.
const MAX_NODES: usize = 500_000;
/// Most bytes of an element's own text kept (enough for an `Id`).
const MAX_TEXT: usize = 128;

#[derive(Debug)]
struct Node {
    /// Local name.
    name: String,
    parent: Option<usize>,
    /// Byte offset of the `<` of its start tag.
    start: usize,
    /// Its own text, trimmed, at most [`MAX_TEXT`] bytes.
    text: String,
    children: Vec<usize>,
}

/// The elements of one XML document with their byte offsets.
#[derive(Debug, Default)]
pub struct XmlIndex {
    nodes: Vec<Node>,
    /// Byte offsets of the newlines.
    newlines: Vec<usize>,
}

impl XmlIndex {
    /// Read `text`. A document that is not well-formed is read up to the
    /// error: the elements before it can still be found.
    pub fn new(text: &str) -> Self {
        let mut reader = quick_xml::Reader::from_str(text);
        let mut nodes: Vec<Node> = Vec::new();
        let mut open: Vec<usize> = Vec::new();
        loop {
            if nodes.len() >= MAX_NODES {
                break;
            }
            let from = reader.buffer_position() as usize;
            let event = match reader.read_event() {
                Ok(e) => e,
                Err(_) => break,
            };
            let (start_tag, empty) = match &event {
                Event::Start(e) => (Some(e), false),
                Event::Empty(e) => (Some(e), true),
                _ => (None, false),
            };
            if let Some(e) = start_tag {
                let name = e.local_name().as_ref().to_string();
                let parent = open.last().copied();
                // Whitespace before the tag is part of this event's span.
                let start = text[from..].find('<').map_or(from, |i| from + i);
                let id = nodes.len();
                nodes.push(Node {
                    name,
                    parent,
                    start,
                    text: String::new(),
                    children: Vec::new(),
                });
                if let Some(p) = parent {
                    nodes[p].children.push(id);
                }
                if !empty {
                    open.push(id);
                }
                continue;
            }
            match event {
                Event::Text(t) => {
                    if let Some(&cur) = open.last() {
                        let node = &mut nodes[cur];
                        if node.text.len() < MAX_TEXT {
                            let s: &str = t.as_ref();
                            node.text.push_str(s.trim());
                            node.text.truncate(MAX_TEXT.min(node.text.len()));
                        }
                    }
                }
                Event::End(_) => {
                    open.pop();
                }
                Event::Eof => break,
                _ => {}
            }
        }
        // `truncate` above may cut a character in two: keep whole ones.
        for n in &mut nodes {
            while !n.text.is_char_boundary(n.text.len()) {
                n.text.pop();
            }
        }
        XmlIndex {
            nodes,
            newlines: text
                .bytes()
                .enumerate()
                .filter(|(_, b)| *b == b'\n')
                .map(|(i, _)| i)
                .collect(),
        }
    }

    /// The element at `path` (see the module documentation), if there is
    /// one. The first step names the root element.
    pub fn find(&self, path: &str) -> Option<ElementRef> {
        // `//step`: that element anywhere in the document.
        if let Some(step) = path.strip_prefix("//") {
            return self.pick(0..self.nodes.len(), step).map(ElementRef);
        }
        let mut steps = path.split('/').filter(|s| !s.is_empty());
        let root = self.nodes.first()?;
        match parse_step(steps.next()?)? {
            Step::Nth(name, 1) if name == "*" || root.name == name => {}
            _ => return None,
        }
        let mut cur = 0;
        for step in steps {
            cur = self.child(cur, step)?;
        }
        Some(ElementRef(cur))
    }

    /// The child of `el` that one path step (`Name`, `Name[n]`, `*[n]`) names.
    pub fn child_of(&self, el: ElementRef, step: &str) -> Option<ElementRef> {
        self.child(el.0, step).map(ElementRef)
    }

    fn child(&self, node: usize, step: &str) -> Option<usize> {
        self.pick(self.nodes[node].children.iter().copied(), step)
    }

    /// The element of `candidates` (in order) that `step` names.
    fn pick(&self, candidates: impl Iterator<Item = usize>, step: &str) -> Option<usize> {
        let named = |c: &usize, name: &str| name == "*" || self.nodes[*c].name == name;
        match parse_step(step)? {
            Step::Nth(name, n) => candidates.filter(|c| named(c, name)).nth(n - 1),
            Step::Id(name, id, n) => candidates
                .filter(|c| named(c, name) && self.has_id(*c, id))
                .nth(n - 1),
            Step::Text(name, value) => candidates
                .filter(|c| named(c, name))
                .find(|&c| same_id(&self.nodes[c].text, value)),
        }
    }

    /// Whether the own `Id` child of `node` reads `id`.
    fn has_id(&self, node: usize, id: &str) -> bool {
        self.nodes[node]
            .children
            .iter()
            .any(|&g| self.nodes[g].name == "Id" && same_id(&self.nodes[g].text, id))
    }

    /// The child element of `el` whose own `Id` child reads `id`.
    pub fn child_with_id(&self, el: ElementRef, id: &str) -> Option<ElementRef> {
        self.nodes[el.0]
            .children
            .iter()
            .copied()
            .find(|&c| self.has_id(c, id))
            .map(ElementRef)
    }

    /// The first element, in document order, whose own `Id` child reads
    /// `id`.
    pub fn find_by_id(&self, id: &str) -> Option<ElementRef> {
        (0..self.nodes.len())
            .find(|&n| self.has_id(n, id))
            .map(ElementRef)
    }

    /// Fill in the line and column of the element `loc` names, when it has
    /// no line yet: the element of its `path`, or else (a CPL finding) the
    /// Resource of its `resource_id` or the Segment, Sequence and Resource
    /// of its `segment`, `sequence_id` and `resource_id`. A path to an
    /// element the document does not have points at the nearest ancestor
    /// it has (where the element belongs). The path is then rewritten by
    /// position when it named the element by Id, or set when it was empty.
    pub fn locate(&self, loc: &mut Location) {
        if loc.line.is_some() || loc.offset.is_some() {
            return;
        }
        let found = match loc.path.as_deref() {
            Some(path) if path.starts_with("//") => self.find(path).map(|el| (el, true)),
            Some(path) => self.find_or_ancestor(path),
            None if loc.cpl_id.is_some() => self.in_composition(loc).map(|el| (el, true)),
            None => None,
        };
        let Some((el, rewrite)) = found else { return };
        let (line, column) = self.position(el);
        loc.line = Some(line);
        loc.column = Some(column);
        let by_id = loc
            .path
            .as_deref()
            .is_some_and(|p| p.contains("[Id=") || p.contains("[.="));
        if rewrite || by_id {
            loc.path = Some(self.path(el));
        }
    }

    /// The element of `path`, or the nearest ancestor on it the document
    /// has; `true` when it is an ancestor.
    fn find_or_ancestor(&self, path: &str) -> Option<(ElementRef, bool)> {
        let mut p = path;
        loop {
            if let Some(el) = self.find(p) {
                return Some((el, p.len() < path.len()));
            }
            p = p.rsplit_once('/')?.0;
        }
    }

    /// The element of a CPL that the `resource_id`, or the `segment`,
    /// `sequence_id` and `resource_id`, of `loc` name.
    fn in_composition(&self, loc: &Location) -> Option<ElementRef> {
        // An Id rather than a position.
        let by_id = |id: Option<&str>| {
            id.filter(|id| id.parse::<usize>().is_err())
                .and_then(|id| self.find_by_id(id))
        };
        by_id(loc.resource_id.as_deref())
            .or_else(|| {
                let s = loc.segment?;
                let seg = self.find(&format!(
                    "CompositionPlaylist/SegmentList/Segment[{}]",
                    s + 1
                ))?;
                let seq = loc
                    .sequence_id
                    .as_deref()
                    .and_then(|id| self.child_with_id(self.child_of(seg, "SequenceList")?, id));
                let res = seq.and_then(|seq| {
                    let r: usize = loc.resource_id.as_deref()?.parse().ok()?;
                    self.child_of(
                        self.child_of(seq, "ResourceList")?,
                        &format!("Resource[{}]", r + 1),
                    )
                });
                Some(res.or(seq).unwrap_or(seg))
            })
            .or_else(|| by_id(loc.sequence_id.as_deref()))
    }

    /// Line and column (both 1-based, the column in bytes) of the start
    /// tag of `el`.
    pub fn position(&self, el: ElementRef) -> (usize, usize) {
        let byte = self.nodes[el.0].start;
        let line = self.newlines.partition_point(|&nl| nl < byte);
        let start = match line {
            0 => 0,
            n => self.newlines[n - 1] + 1,
        };
        (line + 1, byte - start + 1)
    }

    /// The path of `el` from the root, with `[n]` on every step that has
    /// siblings of the same name.
    pub fn path(&self, el: ElementRef) -> String {
        let mut steps = Vec::new();
        let mut cur = Some(el.0);
        while let Some(i) = cur {
            let node = &self.nodes[i];
            let step = match node.parent {
                Some(p) => {
                    let same: Vec<usize> = self.nodes[p]
                        .children
                        .iter()
                        .copied()
                        .filter(|&c| self.nodes[c].name == node.name)
                        .collect();
                    if same.len() > 1 {
                        let n = same.iter().position(|&c| c == i).unwrap_or(0) + 1;
                        format!("{}[{n}]", node.name)
                    } else {
                        node.name.clone()
                    }
                }
                None => node.name.clone(),
            };
            steps.push(step);
            cur = node.parent;
        }
        steps.reverse();
        steps.join("/")
    }
}

/// An element of an [`XmlIndex`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementRef(usize);

/// One step of an element path.
enum Step<'a> {
    /// The n-th (1-based) element of that name (`*`: any).
    Nth(&'a str, usize),
    /// The n-th element of that name whose own `Id` child has that value.
    Id(&'a str, &'a str, usize),
    /// The element of that name whose own text is that value.
    Text(&'a str, &'a str),
}

/// `Name` → n = 1; `Name[3]` → n = 3; `Name[Id=x]`, `Name[Id=x#2]` (the
/// second with that Id); `Name[.=x]`. `None` for `[0]` or a malformed step.
fn parse_step(step: &str) -> Option<Step<'_>> {
    match step.split_once('[') {
        None => Some(Step::Nth(step, 1)),
        Some((name, rest)) => {
            let inner = rest.strip_suffix(']')?;
            if let Some(id) = inner.strip_prefix("Id=") {
                return match id.split_once('#') {
                    None => Some(Step::Id(name, id, 1)),
                    Some((id, n)) => {
                        let n: usize = n.parse().ok()?;
                        (n > 0).then_some(Step::Id(name, id, n))
                    }
                };
            }
            if let Some(value) = inner.strip_prefix(".=") {
                return Some(Step::Text(name, value));
            }
            let n: usize = inner.parse().ok()?;
            (n > 0).then_some(Step::Nth(name, n))
        }
    }
}

/// Whether two identifiers are the same: a `urn:uuid:` prefix and the case
/// of the hex digits do not count.
fn same_id(a: &str, b: &str) -> bool {
    a.trim_start_matches("urn:uuid:")
        .eq_ignore_ascii_case(b.trim_start_matches("urn:uuid:"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "<?xml version=\"1.0\"?>\n<cpl:CompositionPlaylist xmlns:cpl=\"x\">\n  <cpl:Id>urn:uuid:1</cpl:Id>\n  <cpl:LocaleList>\n    <cpl:Locale/>\n    <cpl:Locale>\n      <cpl:RegionList><cpl:Region>!!</cpl:Region></cpl:RegionList>\n    </cpl:Locale>\n  </cpl:LocaleList>\n</cpl:CompositionPlaylist>\n";

    #[test]
    fn finds_an_element_by_its_path() {
        let x = XmlIndex::new(DOC);
        let el = x
            .find("CompositionPlaylist/LocaleList/Locale[2]/RegionList/Region[1]")
            .unwrap();
        assert_eq!(x.position(el), (7, 23));
        assert_eq!(
            x.path(el),
            "CompositionPlaylist/LocaleList/Locale[2]/RegionList/Region"
        );
        assert_eq!(x.position(x.find("CompositionPlaylist").unwrap()), (2, 1));
        let first = x.find("CompositionPlaylist/LocaleList/Locale").unwrap();
        assert_eq!(x.position(first), (5, 5));
        assert!(x.find("CompositionPlaylist/LocaleList/Locale[3]").is_none());
        assert!(x.find("Other/LocaleList").is_none());
        assert!(x.find("CompositionPlaylist/LocaleList/Locale[0]").is_none());
    }

    #[test]
    fn finds_a_child_by_its_id() {
        let x = XmlIndex::new(DOC);
        let root = x.find("CompositionPlaylist").unwrap();
        assert!(x.child_with_id(root, "urn:uuid:1").is_none());
        let doc = "<A><B><Id>x</Id></B><B><Id> y </Id></B></A>";
        let x = XmlIndex::new(doc);
        let a = x.find("A").unwrap();
        let b = x.child_with_id(a, "y").unwrap();
        assert_eq!(x.path(b), "A/B[2]");
        assert_eq!(x.find("A/B[Id=y]"), Some(b));
        assert_eq!(x.find("//B[Id=y]"), Some(b));
        assert_eq!(x.find("//Id[.=y]"), x.child_of(b, "Id"));
        assert_eq!(x.find_by_id("urn:uuid:Y"), Some(b));
        let doc = "<A><B><Id>x</Id></B><C><B><Id>x</Id></B></C></A>";
        let x = XmlIndex::new(doc);
        assert_eq!(x.path(x.find("//*[Id=x#2]").unwrap()), "A/C/B");
    }

    #[test]
    fn locates_a_finding() {
        let x = XmlIndex::new(DOC);
        let mut loc = Location::new().with_path("CompositionPlaylist/LocaleList/Locale[2]/Gone");
        x.locate(&mut loc);
        assert_eq!((loc.line, loc.column), (Some(6), Some(5)));
        assert_eq!(
            loc.path.as_deref(),
            Some("CompositionPlaylist/LocaleList/Locale[2]")
        );
        let mut loc = Location::new().with_path("//Region[.=!!]");
        x.locate(&mut loc);
        assert_eq!(loc.line, Some(7));
        assert_eq!(
            loc.path.as_deref(),
            Some("CompositionPlaylist/LocaleList/Locale[2]/RegionList/Region")
        );
    }

    #[test]
    fn reads_a_broken_document_up_to_the_error() {
        let x = XmlIndex::new("<A>\n<B/>\n<C></D>");
        assert_eq!(x.position(x.find("A/B").unwrap()), (2, 1));
    }
}
