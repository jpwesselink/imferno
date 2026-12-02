//! Which tests exercise which rule: a scan of the test sources.
//!
//! Tests name the rules they assert on in a few fixed ways. The scan reads
//! every `.rs` file under `crates/*/src` and `crates/*/tests`, keeps the
//! test code (files under `tests/`, `#[cfg(test)]` modules inline or in
//! their own file) and records, per test function, the rules it names:
//!
//! 1. A string literal holding a rule id or a display code:
//!    `"ST2067-2/IndexPartitionNotFollowing"`,
//!    `"ST2067-2:2020:5.1.4/IndexPartitionNotFollowing"`. A display code
//!    ties the test to that edition; an id to every edition.
//! 2. A string literal that is only a rule name (`"ChannelCountZero"`, or
//!    `"/ChannelCountZero"` as a suffix), when exactly one spec has a rule
//!    of that name; or a clause and a name (`"5.10/SignatureMethod"`, the
//!    end of a code built with `format!` or matched with `ends_with`, with
//!    or without the colon before it), when exactly one rule of that
//!    name has that clause in some edition. Anything else is not counted.
//! 3. A path to a rule of the catalogue: `st2067_2::TrackFileMediaType`,
//!    or a rule imported with `use ...::catalogue::<spec>::{Name, ...}`
//!    and then named in a test.
//! 4. A comment `covers: <rule id or display code>, ...` (any case) in a
//!    test or in its doc comment, the list possibly wrapped onto the next
//!    comment lines, for a test that exercises a rule without naming it in
//!    one of the ways above.
//!
//! A reference in a helper function or a constant counts for every test
//! of the same file that uses it (directly or through other helpers).
//! Tests marked `#[ignore]` are not counted, nor are the tests of the rule
//! catalogue and the requirement lists themselves ([`EXCLUDED`]): they
//! check the tables, not a check. A rule id or display code in a test that
//! is not in the catalogue is reported as unknown (a typo).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use imferno_core::catalogue;
use regex::Regex;

/// Test sources that check the rule tables, not a check: their references
/// to rules do not count. Paths relative to the workspace root; a path
/// ending in `/` excludes the directory.
pub const EXCLUDED: &[&str] = &[
    "crates/imferno-core/src/catalogue/",
    "crates/imferno-core/src/requirements/",
    "crates/imferno-core/src/diagnostics/rule.rs",
    "crates/imferno-core/tests/rule_catalogue.rs",
];

/// One test function: `file:function`, the file relative to the workspace
/// root.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TestId {
    pub file: String,
    pub func: String,
}

impl fmt::Display for TestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.file, self.func)
    }
}

/// The result of a scan.
#[derive(Debug, Default)]
pub struct Scan {
    /// Rule id → test → editions the test names it in (`None`: any
    /// edition).
    pub by_rule: BTreeMap<String, BTreeMap<TestId, BTreeSet<Option<String>>>>,
    /// Rule ids or display codes in tests that are not in the catalogue,
    /// as `file:line: text`.
    pub unknown: Vec<String>,
    /// Test functions found (not ignored, not excluded).
    pub tests: usize,
}

impl Scan {
    /// The tests of `rule` that apply to `edition` (`None`: any edition):
    /// those that name it without an edition or in that edition.
    pub fn tests_of(&self, rule: &str, edition: Option<&str>) -> Vec<&TestId> {
        self.by_rule
            .get(rule)
            .map(|tests| {
                tests
                    .iter()
                    .filter(|(_, eds)| {
                        edition.is_none()
                            || eds.contains(&None)
                            || eds.iter().any(|e| e.as_deref() == edition)
                    })
                    .map(|(t, _)| t)
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// The workspace root.
pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask has a parent directory")
        .to_path_buf()
}

/// Scan the workspace.
pub fn scan() -> Scan {
    scan_dir(&workspace_root())
}

/// What the scan knows of the catalogue.
struct Catalogue {
    /// Rule ids.
    ids: HashSet<String>,
    /// Rule name → ids.
    by_name: HashMap<String, Vec<String>>,
    /// Rule id → edition labels.
    editions: HashMap<String, Vec<&'static str>>,
    /// Rule id → its clauses in any edition.
    clauses: HashMap<String, HashSet<String>>,
}

impl Catalogue {
    fn load() -> Self {
        let mut c = Catalogue {
            ids: HashSet::new(),
            by_name: HashMap::new(),
            editions: HashMap::new(),
            clauses: HashMap::new(),
        };
        for r in catalogue::all() {
            let id = r.id().0;
            c.by_name
                .entry(r.name().to_string())
                .or_default()
                .push(id.clone());
            c.editions.insert(id.clone(), r.edition_labels());
            c.clauses.insert(
                id.clone(),
                r.edition_rows()
                    .into_iter()
                    .filter_map(|e| e.clause)
                    .collect(),
            );
            c.ids.insert(id);
        }
        c
    }
}

/// Catalogue module name of a spec id (`ST2067-2` → `st2067_2`).
fn module_of(spec_id: &str) -> String {
    spec_id.to_lowercase().replace('-', "_")
}

pub fn scan_dir(root: &Path) -> Scan {
    let cat = Catalogue::load();
    let module_spec: HashMap<String, String> = catalogue::tables()
        .iter()
        .map(|(s, _)| (module_of(s.id()), s.id().to_string()))
        .collect();
    let mut files: Vec<(PathBuf, bool)> = Vec::new();
    let crates = root.join("crates");
    let mut dirs: Vec<PathBuf> = fs::read_dir(&crates)
        .expect("read crates/")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for dir in dirs {
        rs_files(&dir.join("src"), &mut files, false);
        rs_files(&dir.join("tests"), &mut files, true);
    }
    let mut scan = Scan::default();
    // Out-of-line test modules found while scanning are scanned whole.
    let mut test_files: HashSet<PathBuf> = HashSet::new();
    let mut queue: Vec<(PathBuf, bool)> = files;
    queue.reverse();
    let mut done: HashSet<PathBuf> = HashSet::new();
    let mut pending_src: Vec<(PathBuf, bool)> = Vec::new();
    // First pass over src files finds the test modules; process those
    // files as whole test files.
    for (path, whole) in &queue {
        if *whole {
            continue;
        }
        let Ok(src) = fs::read_to_string(path) else {
            continue;
        };
        for m in out_of_line_test_mods(path, &src) {
            test_files.insert(m);
        }
    }
    while let Some((path, whole)) = queue.pop() {
        if !done.insert(path.clone()) {
            continue;
        }
        pending_src.push((path.clone(), whole || test_files.contains(&path)));
    }
    for (path, whole) in pending_src {
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if EXCLUDED
            .iter()
            .any(|e| rel == *e || (e.ends_with('/') && rel.starts_with(e)))
        {
            continue;
        }
        let Ok(src) = fs::read_to_string(&path) else {
            continue;
        };
        scan_file(&rel, &src, whole, &cat, &module_spec, &mut scan);
    }
    scan
}

fn rs_files(dir: &Path, out: &mut Vec<(PathBuf, bool)>, whole: bool) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            rs_files(&p, out, whole);
        } else if p.extension().is_some_and(|e| e == "rs") {
            out.push((p, whole));
        }
    }
}

/// Source with comments and literals blanked out (same byte offsets), and
/// the string literals and comments with their offsets.
struct Lexed {
    code: String,
    strings: Vec<(usize, String)>,
    comments: Vec<(usize, String)>,
}

fn lex(src: &str) -> Lexed {
    let s = src.as_bytes();
    let n = s.len();
    let mut code = s.to_vec();
    let mut strings = Vec::new();
    let mut comments = Vec::new();
    let is_ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80;
    let blank = |code: &mut Vec<u8>, a: usize, b: usize| {
        for c in code.iter_mut().take(b.min(n)).skip(a) {
            if *c != b'\n' {
                *c = b' ';
            }
        }
    };
    let text = |a: usize, b: usize| String::from_utf8_lossy(&s[a.min(n)..b.min(n)]).into_owned();
    let mut i = 0;
    while i < n {
        let c = s[i];
        let prev_ident = i > 0 && is_ident(s[i - 1]);
        let next = s.get(i + 1).copied();
        if c == b'/' && next == Some(b'/') {
            let start = i;
            while i < n && s[i] != b'\n' {
                i += 1;
            }
            comments.push((start, text(start, i)));
            blank(&mut code, start, i);
            continue;
        }
        if c == b'/' && next == Some(b'*') {
            let start = i;
            let mut depth = 0;
            while i < n {
                if s[i] == b'/' && s.get(i + 1) == Some(&b'*') {
                    depth += 1;
                    i += 2;
                } else if s[i] == b'*' && s.get(i + 1) == Some(&b'/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            comments.push((start, text(start, i)));
            blank(&mut code, start, i);
            continue;
        }
        if !prev_ident && (c == b'r' || (c == b'b' && next == Some(b'r'))) {
            let mut j = i + if c == b'b' { 2 } else { 1 };
            let mut hashes = 0;
            while s.get(j) == Some(&b'#') {
                hashes += 1;
                j += 1;
            }
            if s.get(j) == Some(&b'"') {
                let start = j + 1;
                let mut k = start;
                while k < n
                    && !(s[k] == b'"' && (0..hashes).all(|h| s.get(k + 1 + h) == Some(&b'#')))
                {
                    k += 1;
                }
                strings.push((i, text(start, k)));
                let end = k + 1 + hashes;
                blank(&mut code, i, end);
                i = end;
                continue;
            }
        }
        if c == b'"' || (!prev_ident && (c == b'b' || c == b'c') && next == Some(b'"')) {
            let q = if c == b'"' { i } else { i + 1 };
            let mut k = q + 1;
            while k < n && s[k] != b'"' {
                if s[k] == b'\\' {
                    k += 1;
                }
                k += 1;
            }
            strings.push((i, text(q + 1, k)));
            blank(&mut code, i, k + 1);
            i = k + 1;
            continue;
        }
        if c == b'\'' {
            if next == Some(b'\\') {
                let mut k = i + 3;
                while k < n && s[k] != b'\'' {
                    k += 1;
                }
                blank(&mut code, i, k + 1);
                i = k + 1;
                continue;
            }
            // One character, possibly several bytes long.
            let len = match next {
                Some(b) if b < 0x80 => 1,
                Some(b) if b >= 0xF0 => 4,
                Some(b) if b >= 0xE0 => 3,
                Some(_) => 2,
                None => 1,
            };
            if s.get(i + 1 + len) == Some(&b'\'') {
                blank(&mut code, i, i + 2 + len);
                i += 2 + len;
                continue;
            }
        }
        i += 1;
    }
    Lexed {
        code: String::from_utf8(code).expect("blanking keeps UTF-8"),
        strings,
        comments,
    }
}

/// The offset of the brace that closes the one at `open`.
fn matching(code: &[u8], open: usize) -> usize {
    let mut depth = 0usize;
    for (k, &c) in code.iter().enumerate().skip(open) {
        match c {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return k;
                }
            }
            _ => {}
        }
    }
    code.len()
}

/// The files of the `#[cfg(test)] mod name;` declarations in `path`.
fn out_of_line_test_mods(path: &Path, src: &str) -> Vec<PathBuf> {
    let lexed = lex(src);
    let re = Regex::new(
        r"#\s*\[\s*cfg\s*\([^\]]*\btest\b[^\]]*\]\s*(?:#\s*\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;",
    )
    .unwrap();
    let dir = path.parent().unwrap_or(Path::new(""));
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let mod_dir = if matches!(stem, "mod" | "lib" | "main") {
        dir.to_path_buf()
    } else {
        dir.join(stem)
    };
    let mut out = Vec::new();
    for m in re.captures_iter(&lexed.code) {
        let whole = m.get(0).unwrap();
        let name = &m[1];
        let explicit = lexed
            .strings
            .iter()
            .find(|(p, _)| *p >= whole.start() && *p < whole.end())
            .map(|(_, s)| dir.join(s));
        match explicit {
            Some(p) => out.push(p),
            None => {
                out.push(mod_dir.join(format!("{name}.rs")));
                out.push(mod_dir.join(name).join("mod.rs"));
            }
        }
    }
    out
}

/// A function or a constant in test code.
struct Item {
    name: String,
    /// Where its doc comment and attributes start.
    head: usize,
    start: usize,
    end: usize,
    test: bool,
    ignored: bool,
}

fn scan_file(
    rel: &str,
    src: &str,
    whole: bool,
    cat: &Catalogue,
    module_spec: &HashMap<String, String>,
    scan: &mut Scan,
) {
    let lexed = lex(src);
    let code = lexed.code.as_bytes();
    let line_of = |pos: usize| src[..pos].bytes().filter(|&b| b == b'\n').count() + 1;

    // Test regions.
    let mut regions: Vec<(usize, usize)> = Vec::new();
    if whole {
        regions.push((0, code.len()));
    } else {
        let re = Regex::new(
            r"#\s*\[\s*cfg\s*\([^\]]*\btest\b[^\]]*\]\s*(?:#\s*\[[^\]]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{",
        )
        .unwrap();
        for m in re.find_iter(&lexed.code) {
            let open = m.end() - 1;
            regions.push((open, matching(code, open)));
        }
    }
    if regions.is_empty() {
        return;
    }
    let in_tests = |p: usize| regions.iter().any(|(a, b)| p >= *a && p <= *b);

    // Items: functions with a body, constants and statics.
    let fn_re = Regex::new(r"\bfn\s+(\w+)").unwrap();
    let const_re = Regex::new(r"\b(?:const|static)\s+([A-Z_][A-Z0-9_]*)\s*:").unwrap();
    let test_attr = Regex::new(r"#\s*\[\s*(?:\w+\s*::\s*)*(?:test|rstest|test_case)\b").unwrap();
    let ignore_attr = Regex::new(r"#\s*\[\s*ignore\b").unwrap();
    let mut items: Vec<Item> = Vec::new();
    for m in fn_re.captures_iter(&lexed.code) {
        let start = m.get(0).unwrap().start();
        if !in_tests(start) {
            continue;
        }
        // The body: the first `{` outside parentheses and brackets, unless a
        // `;` comes first (a declaration without a body).
        let mut depth = 0i32;
        let mut open = None;
        for (k, &c) in code.iter().enumerate().skip(m.get(0).unwrap().end()) {
            match c {
                b'(' | b'[' | b'<' => depth += 1,
                b')' | b']' | b'>' => depth -= 1,
                b'{' if depth <= 0 => {
                    open = Some(k);
                    break;
                }
                b';' if depth <= 0 => break,
                _ => {}
            }
        }
        let Some(open) = open else { continue };
        // The attributes: back to the end of the previous item.
        let head_start = code[..start]
            .iter()
            .rposition(|&c| matches!(c, b'}' | b';' | b'{'))
            .map_or(0, |p| p + 1);
        let head = &lexed.code[head_start..start];
        items.push(Item {
            name: m[1].to_string(),
            head: head_start,
            start,
            end: matching(code, open),
            test: test_attr.is_match(head),
            ignored: ignore_attr.is_match(head),
        });
    }
    for m in const_re.captures_iter(&lexed.code) {
        let start = m.get(0).unwrap().start();
        if !in_tests(start) {
            continue;
        }
        let mut depth = 0i32;
        let mut end = code.len();
        for (k, &c) in code.iter().enumerate().skip(start) {
            match c {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth -= 1,
                b';' if depth <= 0 => {
                    end = k;
                    break;
                }
                _ => {}
            }
        }
        items.push(Item {
            name: m[1].to_string(),
            head: start,
            start,
            end,
            test: false,
            ignored: false,
        });
    }
    scan.tests += items.iter().filter(|i| i.test && !i.ignored).count();

    // Which tests reach each item: a test reaches itself and every item
    // whose name its body (or that of an item it reaches) mentions.
    let ident = Regex::new(r"\b[A-Za-z_]\w*\b").unwrap();
    let mentions: Vec<HashSet<&str>> = items
        .iter()
        .map(|it| {
            ident
                .find_iter(&lexed.code[it.start..it.end])
                .map(|m| m.as_str())
                .collect()
        })
        .collect();
    let mut reached_by: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); items.len()];
    for (t, it) in items.iter().enumerate() {
        if !it.test || it.ignored {
            continue;
        }
        let mut stack = vec![t];
        let mut seen = HashSet::new();
        while let Some(i) = stack.pop() {
            if !seen.insert(i) {
                continue;
            }
            reached_by[i].insert(t);
            for (j, other) in items.iter().enumerate() {
                if j != i && !other.test && mentions[i].contains(other.name.as_str()) {
                    stack.push(j);
                }
            }
        }
    }
    // The innermost item holding an offset.
    let item_at = |p: usize| {
        items
            .iter()
            .enumerate()
            .filter(|(_, it)| p >= it.start && p <= it.end)
            .min_by_key(|(_, it)| it.end - it.start)
            .map(|(i, _)| i)
    };

    let mut refs: Vec<(usize, String, Option<String>)> = Vec::new(); // (item, rule id, edition)
    let full =
        Regex::new(r"\b(ST\d+-\d+|XSD|IMFERNO)((?::[A-Za-z0-9.\-]*)*)/([A-Za-z]\w*)").unwrap();
    let bare = Regex::new(r"^/?([A-Z][A-Za-z0-9]+)$").unwrap();
    let suffix = Regex::new(r"^:?([0-9A-Z][0-9A-Za-z.]*)/([A-Z][A-Za-z0-9]+)$").unwrap();
    let full_refs = |text: &str, pos: usize, item: usize, refs: &mut Vec<_>, scan: &mut Scan| {
        for m in full.captures_iter(text) {
            let id = format!("{}/{}", &m[1], &m[3]);
            if !cat.ids.contains(&id) {
                scan.unknown
                    .push(format!("{rel}:{}: {}", line_of(pos), &m[0]));
                continue;
            }
            let first = m[2].trim_start_matches(':').split(':').next().unwrap_or("");
            let edition = cat.editions[&id]
                .iter()
                .any(|e| !e.is_empty() && *e == first)
                .then(|| first.to_string());
            refs.push((item, id, edition));
        }
    };
    for (pos, s) in &lexed.strings {
        let Some(item) = item_at(*pos) else { continue };
        full_refs(s, *pos, item, &mut refs, scan);
        if let Some(m) = bare.captures(s.trim()) {
            let Some([id]) = cat.by_name.get(&m[1]).map(Vec::as_slice) else {
                continue;
            };
            // A name the file also uses as an XML element (`<Name`,
            // `</ns:Name`) is not counted: the literal may be the element.
            let element = Regex::new(&format!(r"</?(?:\w+:)?{}\b", regex::escape(&m[1]))).unwrap();
            if lexed.strings.iter().any(|(_, t)| element.is_match(t)) {
                continue;
            }
            refs.push((item, id.clone(), None));
        } else if let Some(m) = suffix.captures(s.trim()) {
            let ids: Vec<&String> = cat
                .by_name
                .get(&m[2])
                .into_iter()
                .flatten()
                .filter(|id| cat.clauses[*id].contains(&m[1]))
                .collect();
            if let [id] = ids.as_slice() {
                refs.push((item, (*id).clone(), None));
            }
        }
    }
    // `covers:` in a comment in a test or in its doc comment.
    let mut continuing: Option<usize> = None; // line of the last `covers:` line
    for (pos, c) in &lexed.comments {
        let Some(item) = items
            .iter()
            .enumerate()
            .filter(|(_, it)| *pos >= it.head && *pos <= it.end)
            .min_by_key(|(_, it)| it.end - it.head)
            .map(|(i, _)| i)
        else {
            continue;
        };
        let text = c.trim_start_matches('/').trim_start_matches('!').trim();
        let continues = continuing == Some(line_of(*pos).saturating_sub(1))
            && (text.starts_with('`') || full.is_match(text.split(' ').next().unwrap_or("")));
        if let Some(at) = c.to_lowercase().find("covers:") {
            full_refs(&c[at..], *pos, item, &mut refs, scan);
            continuing = Some(line_of(*pos));
        } else if continues {
            // A list wrapped onto the next comment line.
            full_refs(c, *pos, item, &mut refs, scan);
            continuing = Some(line_of(*pos));
        } else {
            continuing = None;
        }
    }
    // Paths to rules, and rules imported by name.
    let path_re = Regex::new(r"\b(\w+)\s*::\s*([A-Z]\w*)\b").unwrap();
    let rule_of = |module: &str, name: &str| {
        let id = format!("{}/{name}", module_spec.get(module)?);
        cat.ids.contains(&id).then_some(id)
    };
    for m in path_re.captures_iter(&lexed.code) {
        let pos = m.get(0).unwrap().start();
        let (Some(item), Some(id)) = (item_at(pos), rule_of(&m[1], &m[2])) else {
            continue;
        };
        refs.push((item, id, None));
    }
    let use_group = Regex::new(r"\bcatalogue\s*::\s*(\w+)\s*::\s*\{([^}]*)\}").unwrap();
    let mut imported: HashMap<String, String> = HashMap::new();
    for m in use_group.captures_iter(&lexed.code) {
        for name in m[2].split(',').map(str::trim) {
            if let Some(id) = rule_of(&m[1], name) {
                imported.insert(name.to_string(), id);
            }
        }
    }
    for m in path_re.captures_iter(&lexed.code) {
        if let Some(id) = rule_of(&m[1], &m[2]) {
            let before = lexed.code[..m.get(0).unwrap().start()].trim_end();
            let after_catalogue = before
                .strip_suffix("::")
                .is_some_and(|b| b.trim_end().ends_with("catalogue"));
            if after_catalogue {
                imported.insert(m[2].to_string(), id);
            }
        }
    }
    if !imported.is_empty() {
        for m in ident.find_iter(&lexed.code) {
            let (Some(id), Some(item)) = (imported.get(m.as_str()), item_at(m.start())) else {
                continue;
            };
            refs.push((item, id.clone(), None));
        }
    }

    for (item, id, edition) in refs {
        for &t in &reached_by[item] {
            let test = TestId {
                file: rel.to_string(),
                func: items[t].name.clone(),
            };
            scan.by_rule
                .entry(id.clone())
                .or_default()
                .entry(test)
                .or_default()
                .insert(edition.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan_src(src: &str, whole: bool) -> Scan {
        let cat = Catalogue::load();
        let module_spec: HashMap<String, String> = catalogue::tables()
            .iter()
            .map(|(s, _)| (module_of(s.id()), s.id().to_string()))
            .collect();
        let mut scan = Scan::default();
        scan_file("t.rs", src, whole, &cat, &module_spec, &mut scan);
        scan
    }

    fn tests_of(scan: &Scan, rule: &str) -> Vec<String> {
        scan.tests_of(rule, None)
            .into_iter()
            .map(|t| t.func.clone())
            .collect()
    }

    #[test]
    fn finds_ids_codes_names_paths_and_comments() {
        let src = r##"
use imferno_core::catalogue::st429_9::{ChunkCountNotOne, ChunkOffsetNotZero};

fn has(issues: &[Issue], code: &str) -> bool { issues.iter().any(|i| i.code == code) }

const CODE: &str = "ST2067-3/SegmentDuration";

#[test]
fn by_code() {
    assert!(has(&run(), "ST2067-2:2020:5.1.4/IndexPartitionNotFollowing"));
    let s = r#"not a {brace"#; let c = '{';
}

#[test]
fn by_id_and_const() {
    assert!(has(&run(), "ST2067-2/TrackFileMediaType"));
    check(CODE);
}

#[tokio::test]
async fn by_path_and_import() {
    let _ = st2067_2::PackageUidForm.id();
    let _ = ChunkCountNotOne.id();
}

/// Covers: `ST2067-2:2016:5.1.5/PackageUidForm`,
/// `ST2067-2:2016:5.1.6/TrackFileMediaType`
#[test]
fn by_unique_name() {
    assert!(codes.contains("/TopLevelFilePackageFiller"));
    assert!(codes.contains("5.10/SignatureMethod"));
    // covers: ST2067-2/BodyPartitionSpacing
}

#[test]
#[ignore]
fn ignored() {
    assert!(has(&run(), "ST2067-2/UuidNotVersion4"));
}
"##;
        let scan = scan_src(src, true);
        assert_eq!(scan.tests, 4);
        assert_eq!(
            tests_of(&scan, "ST2067-2/IndexPartitionNotFollowing"),
            ["by_code"]
        );
        assert_eq!(
            scan.tests_of("ST2067-2/IndexPartitionNotFollowing", Some("2016")),
            Vec::<&TestId>::new()
        );
        assert_eq!(
            tests_of(&scan, "ST2067-2/TrackFileMediaType"),
            ["by_id_and_const", "by_unique_name"]
        );
        assert_eq!(
            tests_of(&scan, "ST2067-3/SegmentDuration"),
            ["by_id_and_const"]
        );
        assert_eq!(
            tests_of(&scan, "ST2067-2/PackageUidForm"),
            ["by_path_and_import", "by_unique_name"]
        );
        // The doc comment names the 2016 code: that edition only.
        let in_2013: Vec<&str> = scan
            .tests_of("ST2067-2/PackageUidForm", Some("2013"))
            .iter()
            .map(|t| t.func.as_str())
            .collect();
        assert_eq!(in_2013, ["by_path_and_import"]);
        assert_eq!(
            tests_of(&scan, "ST429-9/ChunkCountNotOne"),
            ["by_path_and_import"]
        );
        assert!(tests_of(&scan, "ST429-9/ChunkOffsetNotZero").is_empty());
        assert_eq!(
            tests_of(&scan, "ST2067-2/TopLevelFilePackageFiller"),
            ["by_unique_name"]
        );
        assert_eq!(
            tests_of(&scan, "ST2067-2/BodyPartitionSpacing"),
            ["by_unique_name"]
        );
        assert_eq!(
            tests_of(&scan, "ST429-8/SignatureMethod"),
            ["by_unique_name"]
        );
        assert!(tests_of(&scan, "ST2067-2/UuidNotVersion4").is_empty());
        assert!(scan.unknown.is_empty(), "{:?}", scan.unknown);
    }

    #[test]
    fn only_test_modules_of_source_files_count() {
        let src = r#"
fn validate() { emit("ST2067-2/TrackFileMediaType"); }

#[cfg(test)]
mod tests {
    #[test]
    fn t() { assert!(has("ST2067-2/PackageUidForm")); }
}
"#;
        let scan = scan_src(src, false);
        assert!(tests_of(&scan, "ST2067-2/TrackFileMediaType").is_empty());
        assert_eq!(tests_of(&scan, "ST2067-2/PackageUidForm"), ["t"]);
    }

    #[test]
    fn unknown_codes_are_reported() {
        let src = r#"
#[test]
fn t() { assert!(has("ST2067-2:2020:5.1.4/IndexPartitionNotFolowing")); }
"#;
        let scan = scan_src(src, true);
        assert_eq!(
            scan.unknown,
            ["t.rs:3: ST2067-2:2020:5.1.4/IndexPartitionNotFolowing"]
        );
    }
}
