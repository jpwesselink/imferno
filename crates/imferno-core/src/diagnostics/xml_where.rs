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

use std::collections::HashMap;

use quick_xml::events::Event;

use super::Location;

/// Most elements read from one document. Documents are size-limited when
/// they are loaded; this only bounds the work on a hostile one.
const MAX_NODES: usize = 500_000;
/// Most bytes of an element's own text kept (enough for an `Id`).
const MAX_TEXT: usize = 128;
/// No element: the parent of the root, the end of a list of children.
const NONE: u32 = u32::MAX;
/// The scope of a lookup over the whole document (rather than the children
/// of one element).
const ANYWHERE: u32 = u32::MAX;
/// The name `*`: any element.
const ANY: u32 = u32::MAX;

/// One element. Indexes are `u32`: there are at most [`MAX_NODES`].
#[derive(Debug)]
struct Node {
    /// Local name (an index into `XmlIndex::names`).
    name: u32,
    parent: u32,
    first_child: u32,
    next_sibling: u32,
    /// 1-based position among the children of its parent with its name,
    /// and how many children of that name the parent has.
    nth: u32,
    same: u32,
    /// Byte offset of the `<` of its start tag, and the byte offset just
    /// after its end tag (the end of the text for one left open).
    start: usize,
    end: usize,
}

/// (scope: a parent or [`ANYWHERE`], name or [`ANY`], value) of a lookup
/// by Id or text; the value is interned.
type ValueKey = (u32, u32, u32);

/// The elements of one XML document with their byte offsets, and lookups
/// by name, Id and text, so that finding an element costs about the length
/// of its path however many findings a document has.
#[derive(Debug, Default)]
pub struct XmlIndex {
    nodes: Vec<Node>,
    /// The local names, interned.
    names: Vec<String>,
    name_ids: HashMap<String, u32>,
    /// Normalized Ids and texts (see [`normalize`]), interned.
    values: HashMap<String, u32>,
    /// (parent, name, n) → the n-th child of that name.
    nth_child: HashMap<(u32, u32, u32), u32>,
    /// name → the elements of that name, in document order.
    named: HashMap<u32, Vec<u32>>,
    /// (key, n) → the n-th element, in document order, whose own `Id`
    /// child reads the key's value; and how many there are per key.
    by_id: HashMap<(ValueKey, u32), u32>,
    id_count: HashMap<ValueKey, u32>,
    /// key → the first element whose own text is the key's value.
    by_text: HashMap<ValueKey, u32>,
    /// Byte offsets of the newlines.
    newlines: Vec<usize>,
}

impl XmlIndex {
    /// Read `text`. A document that is not well-formed is read up to the
    /// error: the elements before it can still be found.
    pub fn new(text: &str) -> Self {
        let mut reader = quick_xml::Reader::from_str(text);
        let mut x = XmlIndex::default();
        let mut open: Vec<u32> = Vec::new();
        // The last child of each open element.
        let mut last_child: Vec<u32> = Vec::new();
        // The own text of the elements that have one.
        let mut texts: HashMap<u32, String> = HashMap::new();
        loop {
            if x.nodes.len() >= MAX_NODES {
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
                let name = x.intern(e.local_name().as_ref());
                let parent = open.last().copied().unwrap_or(NONE);
                // Whitespace before the tag is part of this event's span.
                let start = text[from..].find('<').map_or(from, |i| from + i);
                let id = x.nodes.len() as u32;
                x.nodes.push(Node {
                    name,
                    parent,
                    first_child: NONE,
                    next_sibling: NONE,
                    nth: 1,
                    same: 1,
                    start,
                    end: if empty {
                        reader.buffer_position() as usize
                    } else {
                        text.len()
                    },
                });
                if let Some(last) = last_child.last_mut() {
                    match *last {
                        NONE => x.nodes[parent as usize].first_child = id,
                        prev => x.nodes[prev as usize].next_sibling = id,
                    }
                    *last = id;
                }
                if !empty {
                    open.push(id);
                    last_child.push(NONE);
                }
                continue;
            }
            match event {
                Event::Text(t) => {
                    if let Some(&cur) = open.last() {
                        let own = texts.entry(cur).or_default();
                        if own.len() < MAX_TEXT {
                            let s: &str = t.as_ref();
                            own.push_str(s.trim());
                            let mut n = MAX_TEXT.min(own.len());
                            // Keep whole characters.
                            while !own.is_char_boundary(n) {
                                n -= 1;
                            }
                            own.truncate(n);
                        }
                    }
                }
                Event::End(_) => {
                    if let Some(el) = open.pop() {
                        x.nodes[el as usize].end = reader.buffer_position() as usize;
                    }
                    last_child.pop();
                }
                Event::Eof => break,
                _ => {}
            }
        }
        x.build_lookups(texts);
        x.newlines = text
            .bytes()
            .enumerate()
            .filter(|(_, b)| *b == b'\n')
            .map(|(i, _)| i)
            .collect();
        x
    }

    fn intern(&mut self, name: &str) -> u32 {
        if let Some(&id) = self.name_ids.get(name) {
            return id;
        }
        let id = self.names.len() as u32;
        self.names.push(name.to_string());
        self.name_ids.insert(name.to_string(), id);
        id
    }

    fn value(&mut self, v: &str) -> u32 {
        let v = normalize(v);
        let next = self.values.len() as u32;
        *self.values.entry(v).or_insert(next)
    }

    /// Fill in the lookups and the sibling positions.
    fn build_lookups(&mut self, texts: HashMap<u32, String>) {
        // Positions among same-name siblings, in document order.
        let mut count: HashMap<(u32, u32), u32> = HashMap::new();
        for i in 0..self.nodes.len() {
            let (name, parent) = (self.nodes[i].name, self.nodes[i].parent);
            self.named.entry(name).or_default().push(i as u32);
            if parent != NONE {
                let n = count.entry((parent, name)).or_default();
                *n += 1;
                self.nodes[i].nth = *n;
                self.nth_child.insert((parent, name, *n), i as u32);
            }
        }
        for node in &mut self.nodes {
            if node.parent != NONE {
                node.same = count[&(node.parent, node.name)];
            }
        }
        drop(count);
        // Texts in document order, so the first of a value is kept.
        let mut texts: Vec<(u32, String)> =
            texts.into_iter().filter(|(_, t)| !t.is_empty()).collect();
        texts.sort_unstable_by_key(|(n, _)| *n);
        let id_name = self.name_ids.get("Id").copied();
        // (element, its Id) for every element with an own `Id` child.
        let mut ids: Vec<(u32, u32)> = Vec::new();
        for (n, t) in &texts {
            let v = self.value(t);
            let node = &self.nodes[*n as usize];
            for key in lookup_keys(node.parent, node.name) {
                self.by_text.entry((key.0, key.1, v)).or_insert(*n);
            }
            if Some(node.name) == id_name && node.parent != NONE {
                ids.push((node.parent, v));
            }
        }
        ids.sort_unstable();
        ids.dedup();
        for (el, v) in ids {
            let node = &self.nodes[el as usize];
            for key in lookup_keys(node.parent, node.name) {
                let key = (key.0, key.1, v);
                let n = self.id_count.entry(key).or_default();
                *n += 1;
                self.by_id.insert((key, *n), el);
            }
        }
    }

    /// The element at `path` (see the module documentation), if there is
    /// one. The first step names the root element.
    pub fn find(&self, path: &str) -> Option<ElementRef> {
        // `//step`: that element anywhere in the document.
        if let Some(step) = path.strip_prefix("//") {
            return self.pick(ANYWHERE, step).map(ElementRef::of);
        }
        let mut steps = steps(path).into_iter();
        let root = self.nodes.first()?;
        match parse_step(steps.next()?)? {
            Step::Nth(name, 1) if name == "*" || self.names[root.name as usize] == name => {}
            _ => return None,
        }
        let mut cur = 0;
        for step in steps {
            cur = self.pick(cur, step)?;
        }
        Some(ElementRef::of(cur))
    }

    /// The child of `el` that one path step (`Name`, `Name[n]`, `*[n]`) names.
    pub fn child_of(&self, el: ElementRef, step: &str) -> Option<ElementRef> {
        self.pick(el.0 as u32, step).map(ElementRef::of)
    }

    /// The element that `step` names among the children of `scope`, or
    /// anywhere when `scope` is [`ANYWHERE`].
    fn pick(&self, scope: u32, step: &str) -> Option<u32> {
        let name = |name: &str| -> Option<u32> {
            if name == "*" {
                Some(ANY)
            } else {
                self.name_ids.get(name).copied()
            }
        };
        let value = |v: &str| self.values.get(&normalize(v)).copied();
        let n32 = |n: usize| u32::try_from(n).ok();
        match parse_step(step)? {
            Step::Nth(n_, n) => match (name(n_)?, scope) {
                (ANY, ANYWHERE) => (n <= self.nodes.len()).then(|| n as u32 - 1),
                // `*[n]` of one element: by its children (not used by
                // rules, which name a child by its name or Id).
                (ANY, p) => {
                    let mut c = self.nodes.get(p as usize)?.first_child;
                    for _ in 1..n {
                        c = self.nodes.get(c as usize)?.next_sibling;
                    }
                    (c != NONE).then_some(c)
                }
                (id, ANYWHERE) => self.named.get(&id)?.get(n - 1).copied(),
                (id, p) => self.nth_child.get(&(p, id, n32(n)?)).copied(),
            },
            Step::Id(n_, id, n) => self
                .by_id
                .get(&((scope, name(n_)?, value(id)?), n32(n)?))
                .copied(),
            Step::Text(n_, v) => self.by_text.get(&(scope, name(n_)?, value(v)?)).copied(),
        }
    }

    /// The child element of `el` whose own `Id` child reads `id`.
    pub fn child_with_id(&self, el: ElementRef, id: &str) -> Option<ElementRef> {
        let v = *self.values.get(&normalize(id))?;
        self.by_id
            .get(&((el.0 as u32, ANY, v), 1))
            .copied()
            .map(ElementRef::of)
    }

    /// The first element, in document order, whose own `Id` child reads
    /// `id`.
    pub fn find_by_id(&self, id: &str) -> Option<ElementRef> {
        let v = *self.values.get(&normalize(id))?;
        self.by_id
            .get(&((ANYWHERE, ANY, v), 1))
            .copied()
            .map(ElementRef::of)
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
            p = &p[..last_separator(p)?];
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

    /// The byte range of `el`, from the `<` of its start tag to just after
    /// its end tag.
    pub fn span(&self, el: ElementRef) -> std::ops::Range<usize> {
        let n = &self.nodes[el.0];
        n.start..n.end
    }

    /// The innermost element whose byte range holds `range`.
    pub fn innermost(&self, range: std::ops::Range<usize>) -> Option<ElementRef> {
        let mut cur = self
            .nodes
            .first()
            .filter(|n| n.start <= range.start && range.end <= n.end)?;
        let mut at = 0;
        loop {
            let mut c = cur.first_child;
            let mut next = None;
            while c != NONE {
                let n = &self.nodes[c as usize];
                if n.start <= range.start && range.end <= n.end {
                    next = Some(c);
                    break;
                }
                c = n.next_sibling;
            }
            match next {
                Some(c) => {
                    at = c as usize;
                    cur = &self.nodes[at];
                }
                None => return Some(ElementRef(at)),
            }
        }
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
            let name = &self.names[node.name as usize];
            steps.push(if node.parent != NONE && node.same > 1 {
                format!("{name}[{}]", node.nth)
            } else {
                name.clone()
            });
            cur = (node.parent != NONE).then_some(node.parent as usize);
        }
        steps.reverse();
        steps.join("/")
    }
}

/// An element of an [`XmlIndex`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementRef(usize);

impl ElementRef {
    fn of(node: u32) -> Self {
        ElementRef(node as usize)
    }
}

/// One step of an element path.
enum Step<'a> {
    /// The n-th (1-based) element of that name (`*`: any).
    Nth(&'a str, usize),
    /// The n-th element of that name whose own `Id` child has that value.
    Id(&'a str, &'a str, usize),
    /// The element of that name whose own text is that value.
    Text(&'a str, &'a str),
}

/// `Name` → n = 1 (`{namespace}Name` the same); `Name[3]` → n = 3; `Name[Id=x]`, `Name[Id=x#2]` (the
/// second with that Id); `Name[.=x]`. `None` for `[0]` or a malformed step.
fn parse_step(step: &str) -> Option<Step<'_>> {
    // `{namespace}Name`: elements are found by their local name.
    let step = match step.strip_prefix('{') {
        Some(rest) => &rest[rest.find('}')? + 1..],
        None => step,
    };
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

/// An identifier or text as it is compared: a `urn:uuid:` prefix and the
/// case of the hex digits do not count.
fn normalize(s: &str) -> String {
    s.trim_start_matches("urn:uuid:").to_ascii_lowercase()
}

/// The lookup keys of an element of `name` under `scope`: by its name and
/// as any element, among its siblings and anywhere.
fn lookup_keys(scope: u32, name: u32) -> Vec<(u32, u32)> {
    let mut keys = vec![(scope, name), (scope, ANY)];
    if scope != ANYWHERE {
        keys.extend([(ANYWHERE, name), (ANYWHERE, ANY)]);
    }
    keys
}

/// Byte offsets of the `/` that separate the steps of `path`: not those
/// inside `{…}` (a namespace URI) or `[…]` (a value).
fn separators(path: &str) -> Vec<usize> {
    let mut depth = 0i32;
    let mut out = Vec::new();
    for (i, b) in path.bytes().enumerate() {
        match b {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth -= 1,
            b'/' if depth <= 0 => out.push(i),
            _ => {}
        }
    }
    out
}

/// The steps of `path`.
fn steps(path: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    for i in separators(path).into_iter().chain([path.len()]) {
        if i > from {
            out.push(&path[from..i]);
        }
        from = i + 1;
    }
    out
}

/// The offset of the last step separator of `path`.
fn last_separator(path: &str) -> Option<usize> {
    separators(path).pop()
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

    #[test]
    fn a_namespace_uri_is_not_a_step() {
        let x = XmlIndex::new("<A><x:B xmlns:x=\"http://e.org/n/1\"><C/></x:B></A>");
        let c = x.find("A/{http://e.org/n/1}B/C").unwrap();
        assert_eq!(x.path(c), "A/B/C");
        // A kind of element rather than an element: not found, and no
        // `/` of its URI is taken for a step.
        let mut loc = Location::new().with_path("{http://e.org/n/1}B");
        x.locate(&mut loc);
        assert_eq!(loc.line, None);
        assert_eq!(
            steps("A/{http://e.org/n/1}B/C[.=a/b]"),
            ["A", "{http://e.org/n/1}B", "C[.=a/b]"]
        );
    }

    /// Many siblings of one name and one Id (a hostile CPL repeating one
    /// Resource): every one is found by position and by Id, and its path
    /// written, in time that grows with their number, not its square. A
    /// scan of the siblings per finding takes minutes here.
    #[test]
    fn many_duplicate_siblings_are_found_in_linear_time() {
        const N: usize = 60_000;
        let mut doc = String::from("<CompositionPlaylist><ResourceList>");
        for _ in 0..N {
            doc.push_str("<Resource><Id>urn:uuid:0A</Id><D>1</D></Resource>\n");
        }
        doc.push_str("</ResourceList></CompositionPlaylist>");
        let started = std::time::Instant::now();
        let x = XmlIndex::new(&doc);
        for k in (1..=N).step_by(7) {
            let by_id = x.find(&format!("//Resource[Id=0a#{k}]")).unwrap();
            let at = x
                .find(&format!("CompositionPlaylist/ResourceList/Resource[{k}]"))
                .unwrap();
            assert_eq!(by_id, at);
            let mut loc = Location::new().with_path(format!(
                "CompositionPlaylist/ResourceList/*[Id=urn:uuid:0a#{k}]"
            ));
            x.locate(&mut loc);
            assert_eq!(loc.line, Some(k));
            assert_eq!(
                loc.path.as_deref(),
                Some(format!("CompositionPlaylist/ResourceList/Resource[{k}]").as_str())
            );
        }
        assert!(x.find(&format!("//Resource[Id=0a#{}]", N + 1)).is_none());
        // About 0.1 s in a release build, a few seconds unoptimized.
        let took = started.elapsed();
        assert!(took.as_secs() < 30, "took {took:?}");
    }

    #[test]
    fn spans_and_the_innermost_element() {
        let doc = "<A><B><C>xy</C></B><D/></A>";
        let x = XmlIndex::new(doc);
        let c = x.find("A/B/C").unwrap();
        assert_eq!(&doc[x.span(c)], "<C>xy</C>");
        assert_eq!(&doc[x.span(x.find("A/D").unwrap())], "<D/>");
        assert_eq!(x.innermost(10..11), Some(c));
        assert_eq!(x.innermost(5..12), x.find("A/B"));
        assert_eq!(x.innermost(5..22), x.find("A"));
        assert_eq!(x.innermost(0..100), None);
    }
}
