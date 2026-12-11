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
//!    of that name. Without the `/` it only counts as an argument of an
//!    assertion or filter call (`has(&issues, "ChannelCountZero")`,
//!    `.any(..)`, `mentions(..)`), and not in a file that also uses the
//!    name as an XML element. Or a clause and a name
//!    (`"5.10/SignatureMethod"`, the end of a code built with `format!` or
//!    matched with `ends_with`, with or without the colon before it), when
//!    exactly one rule of that name has that clause in some edition.
//!    Anything else is not counted.
//! 3. A path to a rule of the catalogue: `st2067_2::TrackFileMediaType`,
//!    or a rule imported with `use ...::catalogue::<spec>::{Name, ...}`
//!    and then named in a test.
//! 4. A comment `covers: <rule id or display code>, ...` (any case) in a
//!    test or in its doc comment, the list possibly wrapped onto the next
//!    comment lines, for a test that exercises a rule without naming it in
//!    one of the ways above. It counts only when the test (or the helper
//!    it documents) contains an assertion.
//!
//! Each reference gets a [`Polarity`] from the statement around it:
//!
//! - negative (the test asserts the rule does not fire): a `!` before the
//!   call or expression holding it (`assert!(!has(..))`), `.is_empty()`
//!   without a `!`, `== 0`, `assert_eq!` with an empty value in either
//!   argument (`0`, `None`, `Vec::new()`, `Vec::<T>::new()`, `vec![]`,
//!   `[]`, `&[]`), `!=`, `.all(`, `assert_ne!` (but `assert_ne!` with an
//!   empty value is positive), `.is_none()`, or a call whose name says
//!   absence (`assert_not_imf`);
//! - neutral (says nothing): `from_rule(` (building an issue), `set_raw(`,
//!   `::Off` or `=off` (switching the rule off), a `use` line, and every
//!   reference of a `#[should_panic]` test;
//! - positive otherwise.
//!
//! A list a `for` loop goes through takes what the loop body asserts on
//! the loop variable; a value bound with `let` takes what the assertions
//! on the name in the same block say (the strongest when they differ).
//! A reference in the message of an assertion says nothing. A rule counts
//! as tested only with a positive reference.
//!
//! A reference in a helper function or a constant counts for a test of
//! the same file that calls the helper (`name(`) or names the constant,
//! directly or through other helpers, resolved to the helper of that name
//! in the innermost enclosing module. What the call site says combines
//! with what the helper says: a helper called inside `assert!(!..)` is
//! negative, and a rule the helper switches off stays neutral.
//!
//! Tests marked `#[ignore]` are not counted, nor are the tests of the rule
//! catalogue and the requirement lists themselves ([`EXCLUDED`]): they
//! check the tables, not a check. A rule id or display code in a test that
//! is not in the catalogue is reported as unknown (a typo), as is a bare
//! name that no rule has where a test asserts a rule fires
//! (`has(&issues, "ChanelCountZero")`).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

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

/// What one test says about one rule.
#[derive(Debug, Default, Clone)]
pub struct Refs {
    /// The editions in which the test asserts that the rule fires
    /// (`None`: a reference without an edition). Empty: it never does.
    pub positive: BTreeSet<Option<String>>,
    /// The test asserts somewhere that the rule does not fire.
    pub negative: bool,
}

/// The result of a scan.
#[derive(Debug, Default)]
pub struct Scan {
    /// Rule id → test → what the test says about the rule.
    pub by_rule: BTreeMap<String, BTreeMap<TestId, Refs>>,
    /// Rule ids or display codes in tests that are not in the catalogue,
    /// as `file:line: text`.
    pub unknown: Vec<String>,
    /// Test functions found (not ignored, not excluded).
    pub tests: usize,
}

impl Scan {
    fn tests_where(&self, rule: &str, keep: impl Fn(&Refs) -> bool) -> Vec<&TestId> {
        self.by_rule
            .get(rule)
            .map(|tests| {
                tests
                    .iter()
                    .filter(|(_, r)| keep(r))
                    .map(|(t, _)| t)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The tests that assert `rule` fires, in `edition` or without naming
    /// an edition (`edition` `None`: in any edition).
    pub fn tests_of(&self, rule: &str, edition: Option<&str>) -> Vec<&TestId> {
        self.tests_where(rule, |r| {
            !r.positive.is_empty()
                && (edition.is_none()
                    || r.positive.contains(&None)
                    || r.positive.iter().any(|e| e.as_deref() == edition))
        })
    }

    /// The tests that assert `rule` fires and name the edition: its code
    /// in `edition` (`None`: in any edition), or its id when the rule
    /// exists in one edition only (`single`).
    pub fn explicit_tests_of(
        &self,
        rule: &str,
        edition: Option<&str>,
        single: bool,
    ) -> Vec<&TestId> {
        self.tests_where(rule, |r| {
            (single && r.positive.contains(&None))
                || r.positive
                    .iter()
                    .any(|e| e.is_some() && (edition.is_none() || e.as_deref() == edition))
        })
    }

    /// The tests that assert `rule` does not fire.
    pub fn negative_tests_of(&self, rule: &str) -> Vec<&TestId> {
        self.tests_where(rule, |r| r.negative)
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

/// What a reference to a rule says about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Polarity {
    /// Says nothing about the rule firing: the rule is switched off or
    /// filtered out, an issue is built from it, or the test expects a
    /// panic.
    Neutral,
    /// Asserts that the rule does not fire.
    Negative,
    /// Asserts that the rule fires.
    Positive,
}

/// A function or a constant in test code.
struct Item {
    name: String,
    /// Where its name is written.
    name_at: usize,
    /// Where its doc comment and attributes start.
    head: usize,
    start: usize,
    end: usize,
    test: bool,
    ignored: bool,
    should_panic: bool,
    function: bool,
    /// The module block it is declared in (`None`: the file).
    module: Option<(usize, usize)>,
}

/// A name shaped like a rule name: several capitalised words.
fn looks_like_rule(name: &str) -> bool {
    name.len() >= 8
        && name.chars().filter(char::is_ascii_uppercase).count() >= 2
        && name.chars().any(|c| c.is_ascii_lowercase())
}

fn is_ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80
}

/// The last character before `k` that is not white space.
fn prev_char(code: &[u8], k: usize) -> Option<u8> {
    code[..k]
        .iter()
        .rev()
        .find(|c| !c.is_ascii_whitespace())
        .copied()
}

/// The statement around `p`: its start, its end and the brackets that
/// enclose `p` inside it, innermost first. A closure body (`|i| { .. }`)
/// is a bracket, not a statement.
fn statement(code: &[u8], p: usize) -> (usize, usize, Vec<usize>) {
    let mut depth = 0i32;
    let mut enclosing = Vec::new();
    let mut start = 0;
    let mut k = p;
    while k > 0 {
        k -= 1;
        match code[k] {
            b')' | b']' => depth += 1,
            b'}' if depth > 0 => depth += 1,
            b'(' | b'[' | b'{' if depth > 0 => depth -= 1,
            b'(' | b'[' => enclosing.push(k),
            b'{' if prev_char(code, k) == Some(b'|') => enclosing.push(k),
            b'{' | b'}' => {
                start = k + 1;
                break;
            }
            b';' if depth == 0 => {
                start = k + 1;
                break;
            }
            _ => {}
        }
    }
    let levels = enclosing.len() as i32;
    let mut d = 0i32;
    let mut end = code.len();
    for (k, &c) in code.iter().enumerate().skip(p) {
        match c {
            b'{' | b';' if d <= -levels => {
                end = k;
                break;
            }
            b'(' | b'[' | b'{' => d += 1,
            b')' | b']' | b'}' => {
                d -= 1;
                if d < -levels {
                    end = k;
                    break;
                }
            }
            _ => {}
        }
    }
    (start, end, enclosing)
}

/// The call whose argument list opens at `o`: where its expression starts
/// (`a.b().c` of `a.b().c(`, `assert` of `assert!(`) and its name (`c`,
/// `assert`; empty for a list or a tuple).
fn callee(code: &[u8], o: usize) -> (usize, String) {
    let mut k = o;
    let mut name: Option<String> = None;
    let mut want_sep = false;
    loop {
        while k > 0 && code[k - 1].is_ascii_whitespace() {
            k -= 1;
        }
        if k == 0 {
            break;
        }
        let c = code[k - 1];
        if want_sep {
            if c == b'.' || c == b':' {
                k -= 1;
                if c == b':' && k > 0 && code[k - 1] == b':' {
                    k -= 1;
                }
                want_sep = false;
            } else if c == b'?' {
                k -= 1;
            } else {
                break;
            }
        } else if is_ident(c) {
            let e = k;
            while k > 0 && is_ident(code[k - 1]) {
                k -= 1;
            }
            name.get_or_insert_with(|| String::from_utf8_lossy(&code[k..e]).into_owned());
            want_sep = true;
        } else if c == b'!' && k == o && k >= 2 && is_ident(code[k - 2]) {
            k -= 1;
        } else if matches!(c, b')' | b']')
            || (c == b'>' && k >= 2 && !matches!(code[k - 2], b'-' | b'='))
        {
            let (open, close) = match c {
                b')' => (b'(', b')'),
                b']' => (b'[', b']'),
                _ => (b'<', b'>'),
            };
            let mut depth = 0;
            while k > 0 {
                k -= 1;
                if code[k] == close {
                    depth += 1;
                } else if code[k] == open {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
        } else {
            break;
        }
    }
    (k, name.unwrap_or_default())
}

/// The arguments of the call whose list opens at `o`, trimmed, as written
/// in `raw` (the source with its literals; `code` has them blanked).
fn arguments(code: &[u8], raw: &str, o: usize) -> Vec<String> {
    let close = {
        let mut depth = 0i32;
        let mut end = code.len();
        for (k, &c) in code.iter().enumerate().skip(o) {
            match c {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = k;
                        break;
                    }
                }
                _ => {}
            }
        }
        end
    };
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut from = o + 1;
    for k in o + 1..close {
        match code[k] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => {
                out.push(raw[from..k].trim().to_string());
                from = k + 1;
            }
            _ => {}
        }
    }
    out.push(raw[from..close].trim().to_string());
    out
}

/// Which argument of the call whose list opens at `o` holds `p`.
fn argument_index(code: &[u8], o: usize, p: usize) -> usize {
    let mut depth = 0i32;
    let mut n = 0;
    for &c in &code[o + 1..p.min(code.len())] {
        match c {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => n += 1,
            _ => {}
        }
    }
    n
}

/// Calls whose arguments are rules a test asserts on or filters by: a
/// bare rule name only counts as an argument of one of these.
fn assertion_call(name: &str) -> bool {
    ["assert", "debug_assert", "has", "count"]
        .iter()
        .any(|p| name.starts_with(p))
        || ["code", "rule", "mention", "report", "finding", "issue"]
            .iter()
            .any(|p| name.contains(p))
        || matches!(
            name,
            "contains"
                | "any"
                | "all"
                | "filter"
                | "find"
                | "position"
                | "ends_with"
                | "eq"
                | "is"
                | "matches"
        )
}

/// A call whose name says it checks for absence (`assert_not_imf`,
/// `has_no_errors`).
fn negating_name(name: &str) -> bool {
    name.split('_').any(|w| {
        matches!(
            w,
            "not" | "no" | "none" | "absent" | "without" | "never" | "lacks" | "gone" | "clean"
        )
    })
}

static SWITCHED_OFF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)=\s*(?:off|none|ignore)\b").unwrap());

/// An empty value an assertion compares with: `0`, `None`,
/// `Vec::new()`, `Vec::<T>::new()`, `vec![]`, `[]`, `&[]`, an empty set,
/// map or string.
static EMPTY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^&?\s*(?:0|None|vec!\s*\[\s*\]|\[\s*\]|(?:Vec|VecDeque|BTreeSet|HashSet|BTreeMap|HashMap|String)\s*(?:::\s*<.*>)?\s*::\s*(?:new|default)\s*\(\s*\))$",
    )
    .unwrap()
});

/// An assertion: `assert!`, `assert_eq!`, a helper `assert_valid(`.
static ASSERTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:debug_)?assert(?:_\w+)?\s*[!(]").unwrap());

static IDENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[A-Za-z_]\w*\b").unwrap());

/// What the statement around `p` says about the rule at `p`.
struct Context {
    polarity: Polarity,
    /// The innermost call around `p` that is not a list (empty: none).
    call: String,
    /// Some call around `p` is an assertion.
    asserted: bool,
}

impl Context {
    fn neutral() -> Self {
        Context {
            polarity: Polarity::Neutral,
            call: String::new(),
            asserted: false,
        }
    }
}

/// What the statement around `p` says about the rule at `p`. `code` is the
/// source with literals blanked, `raw` the source itself.
fn classify(code: &[u8], raw: &str, p: usize, depth: u8) -> Context {
    let (start, end, enclosing) = statement(code, p);
    let text = String::from_utf8_lossy(&code[start..end.min(code.len())]);
    let head = text.trim_start();
    let lists_only = !enclosing.is_empty()
        && enclosing
            .iter()
            .all(|&o| code[o] != b'{' && matches!(callee(code, o).1.as_str(), "" | "vec"));
    if head.starts_with("use ") {
        return Context::neutral();
    }
    // A list a `for` loop goes through: what the loop body says where it
    // asserts on the loop variable (the strongest, when it asserts both). A list bound with `let`: what the next
    // use of the name says.
    if depth < 3 {
        let ident = &*IDENT;
        let names = |pattern: &str| -> Vec<String> {
            ident
                .find_iter(pattern)
                .map(|m| m.as_str().to_string())
                .filter(|w| !matches!(w.as_str(), "mut" | "ref" | "_"))
                .collect()
        };
        if let Some(pattern) = head
            .strip_prefix("for ")
            .and_then(|r| r.split(" in ").next())
        {
            let names = names(pattern);
            if code.get(end) != Some(&b'{') {
                return Context::neutral();
            }
            // In the source itself: a variable used only in a format
            // string (`"{rule}"`) counts.
            let body = &raw[end..matching(code, end)];
            return ident
                .find_iter(body)
                .filter(|m| names.iter().any(|n| n == m.as_str()))
                .map(|m| classify(code, raw, end + m.start(), depth + 1))
                .filter(|c| c.asserted)
                .max_by_key(|c| c.polarity)
                .unwrap_or_else(Context::neutral);
        }
        // A value bound with `let`: what the assertions on the name say
        // (the strongest). Without one, a list takes what its next use
        // says, and a computed value what its own statement says.
        if let Some(pattern) = head
            .strip_prefix("let ")
            .and_then(|r| r.split(['=', ':']).next())
        {
            let names = names(pattern);
            // Up to the end of the block the binding is in.
            let mut d = 0i32;
            let block_end = code[end..]
                .iter()
                .position(|&c| {
                    match c {
                        b'{' => d += 1,
                        b'}' => d -= 1,
                        _ => {}
                    }
                    d < 0
                })
                .map_or(code.len(), |k| end + k);
            let rest = String::from_utf8_lossy(&code[end..block_end]).into_owned();
            let uses: Vec<Context> = ident
                .find_iter(&rest)
                .filter(|m| names.iter().any(|n| n == m.as_str()))
                .take(4)
                .map(|m| classify(code, raw, end + m.start(), depth + 1))
                .collect();
            // The strongest of the assertions on it (a closure called in
            // `assert!(!f(a))` and `assert!(f(b))` asserts both).
            let asserted = uses
                .iter()
                .filter(|c| c.asserted)
                .max_by_key(|c| c.polarity);
            if let Some(c) = asserted {
                // The call is the one around `p` itself, unless `p` is an
                // item of a list bound here.
                let call = if lists_only {
                    c.call.clone()
                } else {
                    enclosing
                        .iter()
                        .filter(|&&o| code[o] == b'(')
                        .map(|&o| callee(code, o).1)
                        .find(|n| !n.is_empty())
                        .unwrap_or_default()
                };
                return Context {
                    polarity: c.polarity,
                    call,
                    asserted: true,
                };
            }
            if lists_only {
                return uses.into_iter().next().unwrap_or_else(Context::neutral);
            }
        }
    }
    if ["from_rule(", "set_raw(", "::Off"]
        .iter()
        .any(|m| text.contains(m))
    {
        return Context::neutral();
    }
    // `!x` where the reference starts the expression.
    let mut negated = prev_char(code, p) == Some(b'!');
    let mut call = String::new();
    let mut asserted = false;
    let mut compared_to_empty = false;
    for &o in &enclosing {
        if code[o] == b'{' {
            continue;
        }
        let (s, name) = callee(code, o);
        if code[o] == b'(' && !name.is_empty() {
            if call.is_empty() {
                call = name.clone();
            }
            // In the message of an assertion, not its condition: says
            // nothing.
            if code.get(o.saturating_sub(1)) == Some(&b'!') && name.contains("assert") {
                let limit = if name.contains("assert_eq") || name.contains("assert_ne") {
                    2
                } else {
                    1
                };
                if argument_index(code, o, p) >= limit {
                    return Context::neutral();
                }
            }
            asserted |= assertion_call(&name);
            // `assert_eq!(count, 0)`, `assert_eq!(codes, Vec::new())`: the
            // rule does not fire. `assert_ne!` with an empty value: it does.
            if name.starts_with("assert_eq") || name.starts_with("assert_ne") {
                let empty = arguments(code, raw, o)
                    .iter()
                    .take(2)
                    .any(|a| EMPTY.is_match(a));
                if empty && name.starts_with("assert_eq") {
                    negated = true;
                }
                if empty && name.starts_with("assert_ne") {
                    compared_to_empty = true;
                }
            }
            if prev_char(code, s) == Some(b'!') {
                negated = !negated;
            }
            if negating_name(&name) {
                negated = !negated;
            }
        }
    }
    if text.contains(".is_empty()") {
        negated = !negated;
    }
    static ZERO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"==\s*0\b").unwrap());
    if negated
        || (!compared_to_empty
            && [".all(", "!=", "assert_ne!", ".is_none()"]
                .iter()
                .any(|m| text.contains(m)))
        || ZERO.is_match(&text)
    {
        return Context {
            polarity: Polarity::Negative,
            call,
            asserted,
        };
    }
    Context {
        polarity: Polarity::Positive,
        call,
        asserted,
    }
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
    // Module blocks, for which helper a name means.
    let mods: Vec<(usize, usize)> = Regex::new(r"\bmod\s+\w+\s*\{")
        .unwrap()
        .find_iter(&lexed.code)
        .map(|m| (m.end() - 1, matching(code, m.end() - 1)))
        .collect();
    let module_of = |p: usize| {
        mods.iter()
            .filter(|(a, b)| p > *a && p < *b)
            .min_by_key(|(a, b)| b - a)
            .copied()
    };

    // Items: functions with a body, constants and statics.
    let fn_re = Regex::new(r"\bfn\s+(\w+)").unwrap();
    let const_re = Regex::new(r"\b(?:const|static)\s+([A-Z_][A-Z0-9_]*)\s*:").unwrap();
    let test_attr = Regex::new(r"#\s*\[\s*(?:\w+\s*::\s*)*(?:test|rstest|test_case)\b").unwrap();
    let ignore_attr = Regex::new(r"#\s*\[\s*ignore\b").unwrap();
    let panic_attr = Regex::new(r"#\s*\[\s*should_panic\b").unwrap();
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
            name_at: m.get(1).unwrap().start(),
            head: head_start,
            start,
            end: matching(code, open),
            test: test_attr.is_match(head),
            ignored: ignore_attr.is_match(head),
            should_panic: panic_attr.is_match(head),
            function: true,
            module: module_of(start),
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
            name_at: m.get(1).unwrap().start(),
            head: start,
            start,
            end,
            test: false,
            ignored: false,
            should_panic: false,
            function: false,
            module: module_of(start),
        });
    }
    scan.tests += items.iter().filter(|i| i.test && !i.ignored).count();

    // The innermost item holding an offset.
    let item_at = |p: usize| {
        items
            .iter()
            .enumerate()
            .filter(|(_, it)| p >= it.start && p <= it.end)
            .min_by_key(|(_, it)| it.end - it.start)
            .map(|(i, _)| i)
    };

    // Which helpers each item uses: a function where it is called
    // (`name(`), a constant where it is named, resolved to the helper of
    // that name in the innermost module that holds the use. With what the
    // use says (a helper called inside `assert!(!..)` is negated).
    let ident = &*IDENT;
    let mut helpers: HashMap<&str, Vec<usize>> = HashMap::new();
    for (j, it) in items.iter().enumerate() {
        if !it.test {
            helpers.entry(it.name.as_str()).or_default().push(j);
        }
    }
    let mut uses: Vec<Vec<(usize, Polarity)>> = vec![Vec::new(); items.len()];
    for m in ident.find_iter(&lexed.code) {
        let Some(candidates) = helpers.get(m.as_str()) else {
            continue;
        };
        let Some(from) = item_at(m.start()) else {
            continue;
        };
        let called = code[m.end()..]
            .iter()
            .find(|c| !c.is_ascii_whitespace())
            .is_some_and(|&c| c == b'(' || c == b':');
        let method = prev_char(code, m.start()) == Some(b'.');
        let Some(&j) = candidates
            .iter()
            .filter(|&&j| {
                let it = &items[j];
                it.name_at != m.start()
                    && j != from
                    && (!it.function || (called && !method))
                    && it
                        .module
                        .is_none_or(|(a, b)| m.start() > a && m.start() < b)
            })
            .max_by_key(|&&j| items[j].module.map_or(0, |(a, _)| a))
        else {
            continue;
        };
        uses[from].push((j, classify(code, src, m.start(), 0).polarity));
    }

    let mut refs: Vec<(usize, String, Option<String>, Polarity)> = Vec::new();
    let full =
        Regex::new(r"\b(ST\d+(?:-\d+)?|IMSC1|XSD|IMFERNO)((?::[A-Za-z0-9.\-]*)*)/([A-Za-z]\w*)")
            .unwrap();
    let bare = Regex::new(r"^(/?)([A-Z][A-Za-z0-9]+)$").unwrap();
    let suffix = Regex::new(r"^:?([0-9A-Z][0-9A-Za-z.]*)/([A-Z][A-Za-z0-9]+)$").unwrap();
    let full_refs =
        |text: &str, pos: usize, item: usize, pol: Polarity, refs: &mut Vec<_>, scan: &mut Scan| {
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
                refs.push((item, id, edition, pol));
            }
        };
    let mut elements: HashMap<String, bool> = HashMap::new();
    for (pos, s) in &lexed.strings {
        let Some(item) = item_at(*pos) else { continue };
        let Context {
            polarity: pol,
            call,
            ..
        } = classify(code, src, *pos, 0);
        // A rule switched off on a command line (`--rule X=off`).
        let pol = if SWITCHED_OFF.is_match(s) {
            Polarity::Neutral
        } else {
            pol
        };
        full_refs(s, *pos, item, pol, &mut refs, scan);
        if let Some(m) = bare.captures(s.trim()) {
            let slash = !m[1].is_empty();
            let in_assertion = assertion_call(&call);
            let Some(ids) = cat.by_name.get(&m[2]) else {
                // A name no rule has where a test asserts a rule fires: a
                // typo.
                let rule_helper = matches!(call.as_str(), "has" | "count" | "findings");
                if pol == Polarity::Positive
                    && looks_like_rule(&m[2])
                    && (rule_helper || (slash && in_assertion))
                {
                    scan.unknown
                        .push(format!("{rel}:{}: {}", line_of(*pos), s.trim()));
                }
                continue;
            };
            let [id] = ids.as_slice() else { continue };
            if !slash && !in_assertion {
                continue;
            }
            // A name the file also uses as an XML element (`<Name`,
            // `</ns:Name`) is not counted: the literal may be the element.
            let element = elements.entry(m[2].to_string()).or_insert_with(|| {
                let re = Regex::new(&format!(r"</?(?:\w+:)?{}\b", regex::escape(&m[2]))).unwrap();
                lexed.strings.iter().any(|(_, t)| re.is_match(t))
            });
            if *element {
                continue;
            }
            refs.push((item, id.clone(), None, pol));
        } else if let Some(m) = suffix.captures(s.trim()) {
            let ids: Vec<&String> = cat
                .by_name
                .get(&m[2])
                .into_iter()
                .flatten()
                .filter(|id| cat.clauses[*id].contains(&m[1]))
                .collect();
            if let [id] = ids.as_slice() {
                refs.push((item, (*id).clone(), None, pol));
            }
        }
    }
    // `covers:` in a comment in a test or in its doc comment: counts as
    // asserting the rule fires when the item asserts anything.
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
        let it = &items[item];
        let pol = if ASSERTION.is_match(&lexed.code[it.start..it.end]) {
            Polarity::Positive
        } else {
            Polarity::Neutral
        };
        let text = c.trim_start_matches('/').trim_start_matches('!').trim();
        let continues = continuing == Some(line_of(*pos).saturating_sub(1))
            && (text.starts_with('`') || full.is_match(text.split(' ').next().unwrap_or("")));
        if let Some(at) = c.to_lowercase().find("covers:") {
            full_refs(&c[at..], *pos, item, pol, &mut refs, scan);
            continuing = Some(line_of(*pos));
        } else if continues {
            // A list wrapped onto the next comment line.
            full_refs(c, *pos, item, pol, &mut refs, scan);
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
        refs.push((item, id, None, classify(code, src, pos, 0).polarity));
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
            refs.push((
                item,
                id.clone(),
                None,
                classify(code, src, m.start(), 0).polarity,
            ));
        }
    }

    let mut refs_of: Vec<Vec<(String, Option<String>, Polarity)>> = vec![Vec::new(); items.len()];
    for (item, id, edition, pol) in refs {
        refs_of[item].push((id, edition, pol));
    }
    for (t, it) in items.iter().enumerate() {
        if !it.test || it.ignored || it.should_panic {
            continue;
        }
        // The best polarity with which the test reaches each item.
        let mut reach: HashMap<usize, Polarity> = HashMap::new();
        let mut stack = vec![(t, Polarity::Positive)];
        while let Some((i, pol)) = stack.pop() {
            if reach.get(&i).is_some_and(|&p| p >= pol) {
                continue;
            }
            reach.insert(i, pol);
            for &(j, at) in &uses[i] {
                stack.push((j, pol.min(at)));
            }
        }
        let test = TestId {
            file: rel.to_string(),
            func: it.name.clone(),
        };
        for (i, path) in reach {
            for (id, edition, pol) in &refs_of[i] {
                let pol = path.min(*pol);
                if pol == Polarity::Neutral {
                    continue;
                }
                let refs = scan
                    .by_rule
                    .entry(id.clone())
                    .or_default()
                    .entry(test.clone())
                    .or_default();
                if pol == Polarity::Positive {
                    refs.positive.insert(edition.clone());
                } else {
                    refs.negative = true;
                }
            }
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

    fn negative_of(scan: &Scan, rule: &str) -> Vec<String> {
        scan.negative_tests_of(rule)
            .into_iter()
            .map(|t| t.func.clone())
            .collect()
    }

    #[test]
    fn references_are_positive_negative_or_neutral() {
        let src = r##"
fn has(issues: &[Issue], code: &str) -> bool { issues.iter().any(|i| i.code == code) }

fn options() -> Options {
    let mut rules = RulesConfig::default();
    rules.set_raw("ST2067-2/ChannelCountZero".to_string(), RuleSeverity::Off);
    Options { rules }
}

fn other_than_io(issues: &[Issue]) -> Vec<&Issue> {
    issues.iter().filter(|i| !i.is(&imferno::IoError)).collect()
}

fn fires(issues: &[Issue]) -> bool { has(issues, "ST2067-2/TrackFileMediaType") }

#[test]
fn positive() {
    assert!(has(&run(), "ST2067-2/PackageUidForm"));
    assert_eq!(count(&run(), "ST2067-3/SegmentDuration"), 1);
}

#[test]
fn negative() {
    assert!(!has(&run(), "ST2067-2/BodyPartitionSpacing"));
    assert!(codes(&run(), "ST2067-2/IndexPartitionNotFollowing").is_empty());
    assert_eq!(
        count(&run(), "ST2067-2/UuidNotVersion4"),
        0,
        "message"
    );
    for code in ["ST2067-2/TopLevelFilePackageFiller"] {
        assert!(!has(&run(), code));
    }
}

#[test]
fn neutral() {
    let report = run_with(options());
    assert!(other_than_io(&report).is_empty());
    let _ = ValidationIssue::from_rule(&st2067_2::MCATagSymbol, ed, "built");
}

#[test]
fn helper_fires() {
    assert!(fires(&run()));
}

#[test]
fn helper_does_not_fire() {
    assert!(!fires(&run()));
}

#[test]
fn bare_names() {
    let xml = mca("MCATagSymbol", "chL");
    assert!(has(&run(&xml), "ChannelCountZero"));
}

#[test]
#[should_panic]
fn panics() {
    assert!(has(&run(), "ST2067-2/ActiveAreaOutsideDisplay"));
}

#[test]
fn covers_without_an_assertion() {
    // covers: ST2067-2/ChannelAssignmentMissing
    run();
}
"##;
        let scan = scan_src(src, true);
        assert_eq!(tests_of(&scan, "ST2067-2/PackageUidForm"), ["positive"]);
        assert_eq!(tests_of(&scan, "ST2067-3/SegmentDuration"), ["positive"]);
        for rule in [
            "ST2067-2/BodyPartitionSpacing",
            "ST2067-2/IndexPartitionNotFollowing",
            "ST2067-2/UuidNotVersion4",
            "ST2067-2/TopLevelFilePackageFiller",
        ] {
            assert!(tests_of(&scan, rule).is_empty(), "{rule}");
            assert_eq!(negative_of(&scan, rule), ["negative"], "{rule}");
        }
        // Switched off or built: nothing either way. Filtered out: not
        // positive.
        for rule in ["ST2067-2/ChannelCountZero", "ST2067-2/MCATagSymbol"] {
            assert!(negative_of(&scan, rule).is_empty(), "{rule}");
        }
        assert!(tests_of(&scan, "ST2067-2/MCATagSymbol").is_empty());
        assert!(tests_of(&scan, "IMFERNO/IoError").is_empty());
        assert_eq!(tests_of(&scan, "ST2067-2/ChannelCountZero"), ["bare_names"]);
        assert_eq!(
            tests_of(&scan, "ST2067-2/TrackFileMediaType"),
            ["helper_fires"]
        );
        assert_eq!(
            negative_of(&scan, "ST2067-2/TrackFileMediaType"),
            ["helper_does_not_fire"]
        );
        assert!(tests_of(&scan, "ST2067-2/ActiveAreaOutsideDisplay").is_empty());
        assert!(tests_of(&scan, "ST2067-2/ChannelAssignmentMissing").is_empty());
    }

    #[test]
    fn clean_fixture_assertions_are_negative() {
        let src = r##"
fn reported(rule: &Rule) -> Vec<String> { run().filter(|i| i.is(rule)).collect() }

#[test]
fn fixture_is_clean() {
    for rule in [&st2067_2::PackageUidForm, &st2067_2::TrackFileMediaType] {
        assert_eq!(reported(rule), Vec::<String>::new(), "{}", rule.name);
    }
    assert_eq!(codes(&run(), "ST2067-2/BodyPartitionSpacing"), vec![]);
    assert_eq!(Vec::new(), codes(&run(), "ST2067-2/IndexPartitionNotFollowing"));
    assert_eq!(codes(&run(), "ST2067-2/UuidNotVersion4"), []);
    assert_eq!(codes(&run(), "ST2067-2/ChannelCountZero").len(), 0);
    assert_eq!(find(&run(), "ST2067-2/MCATagSymbol"), None);
    let found = codes(&run(), "ST2067-2/TopLevelFilePackageFiller");
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn fixture_fires() {
    assert_ne!(codes(&run(), "ST2067-3/SegmentDuration"), Vec::<String>::new());
    assert_eq!(codes(&run(), "ST2067-2/ActiveAreaOutsideDisplay"), ["ST2067-2/ActiveAreaOutsideDisplay"]);
    let found = codes(&run(), "ST2067-2/ChannelAssignmentMissing");
    assert!(found.is_empty() == false || found.len() == 1, "{found:?}");
}
"##;
        let scan = scan_src(src, true);
        for rule in [
            "ST2067-2/PackageUidForm",
            "ST2067-2/TrackFileMediaType",
            "ST2067-2/BodyPartitionSpacing",
            "ST2067-2/IndexPartitionNotFollowing",
            "ST2067-2/UuidNotVersion4",
            "ST2067-2/ChannelCountZero",
            "ST2067-2/MCATagSymbol",
            "ST2067-2/TopLevelFilePackageFiller",
        ] {
            assert!(tests_of(&scan, rule).is_empty(), "{rule}");
            assert_eq!(negative_of(&scan, rule), ["fixture_is_clean"], "{rule}");
        }
        for rule in [
            "ST2067-3/SegmentDuration",
            "ST2067-2/ActiveAreaOutsideDisplay",
        ] {
            assert_eq!(tests_of(&scan, rule), ["fixture_fires"], "{rule}");
        }
    }

    #[test]
    fn helpers_resolve_in_their_module() {
        let src = r#"
mod a {
    fn check(i: &[Issue]) -> bool { has(i, "ST2067-2/PackageUidForm") }
    #[test]
    fn in_a() { assert!(check(&run())); }
}
mod b {
    fn check(i: &[Issue]) -> bool { has(i, "ST2067-2/TrackFileMediaType") }
    fn unused() { let _ = "ST2067-3/SegmentDuration"; }
    #[test]
    fn in_b() { assert!(check(&run())); let unused = 1; }
}
"#;
        let scan = scan_src(src, true);
        assert_eq!(tests_of(&scan, "ST2067-2/PackageUidForm"), ["in_a"]);
        assert_eq!(tests_of(&scan, "ST2067-2/TrackFileMediaType"), ["in_b"]);
        // Named, not called.
        assert!(tests_of(&scan, "ST2067-3/SegmentDuration").is_empty());
    }

    #[test]
    fn bare_names_no_rule_has_are_reported_in_assertions() {
        let src = r#"
#[test]
fn t() {
    assert!(has(&run(), "ChanelCountZero"));
    assert_eq!(h.top.name, "MultipleDescriptor");
}
"#;
        let scan = scan_src(src, true);
        assert_eq!(scan.unknown, ["t.rs:4: ChanelCountZero"]);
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
