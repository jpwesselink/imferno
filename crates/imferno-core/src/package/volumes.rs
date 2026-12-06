//! Packages that span several volumes.
//!
//! ST 429-9:2007 describes a package that spans several volumes (§5.4
//! VolumeCount, §7.2 Chunk VolumeIndex, §8 Volume Index) and an asset split
//! into chunks (§6, §7.3 Offset, §7.4 Length) that may lie on different
//! volumes. That is the general structure; a Map Profile says how it is put
//! on a medium. The Basic Map Profile of Annex A (a file system) tightens
//! it: each volume holds the same Asset Map (A.4) and a VOLINDEX.xml giving
//! its Index (A.5), and assets are not segmented (A.6). Chunked assets
//! therefore belong to another Map Profile. ST 429-9:2014, which ST
//! 2067-2:2016 and 2020 reference, allows one volume and one chunk only; ST
//! 2067-2:2013 references no edition of ST 429-9.
//!
//! imferno reads a volume set when it is given a folder that holds the
//! volumes as sibling folders (`vol1/`, `vol2/`): each folder that holds an
//! Asset Map with a VolumeCount above 1 is a volume, known by the Index of
//! its VOLINDEX.xml, not by its name. Each Chunk is read from the volume its
//! VolumeIndex names, and the chunks of a segmented asset are joined in
//! ChunkList order ([`crate::storage::package_files::PackageFile::joined`])
//! when they fit together ([`join_problem`]). Volumes that were not given
//! are reported once (`IMFERNO:Package/VolumesNotGiven`), not as a missing
//! file per chunk; a folder beside them that is left out (another package,
//! a symbolic link, a contested Index) is reported as
//! `IMFERNO:Package/VolumeSetInconsistent`. All of this is mechanics, for
//! every edition; whether the edition allows several volumes or chunks is up
//! to its own rules.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use crate::assetmap::ImfUuid;
use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::diagnostics::ValidationIssue;
use crate::storage::package_files::JoinPart;

/// The most findings of one code about the volume set: the rest are
/// counted in one more.
pub(crate) const MAX_ISSUES: usize = 10;

/// The most chunks of one asset that are joined: an asset in more is not
/// read (`ChunksNotJoined`).
pub(crate) const MAX_CHUNKS: usize = 1024;

/// The most folders of a folder of volumes that are looked at (see
/// `read_xml_files`); the rest are reported.
pub(crate) const MAX_VOLUME_FOLDERS: usize = 256;

/// The file name, in a file map, of what the scan of a folder of volumes
/// left out (see [`ScanNotes`]). No file on disk has a NUL in its name.
pub(crate) const SCAN_NOTES: &str = "\u{0}imferno-volume-scan";

/// What the scan of a folder of volumes (`read_xml_files`) left out
/// without reading it: folders that are symbolic links, and how many
/// folders were past [`MAX_VOLUME_FOLDERS`]. Carried in the file map under
/// `<folder>/`[`SCAN_NOTES`].
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ScanNotes {
    pub links: Vec<String>,
    pub beyond: usize,
}

impl ScanNotes {
    pub fn to_text(&self) -> String {
        let mut out = format!("beyond\t{}\n", self.beyond);
        for l in &self.links {
            out.push_str(&format!("link\t{l}\n"));
        }
        out
    }

    fn parse(text: &str) -> Self {
        let mut notes = ScanNotes::default();
        for line in text.lines() {
            match line.split_once('\t') {
                Some(("beyond", n)) => notes.beyond = n.parse().unwrap_or(0),
                Some(("link", name)) => notes.links.push(name.to_string()),
                _ => {}
            }
        }
        notes
    }
}

/// Whether `key` of a file map is the scan notes entry.
pub(crate) fn is_scan_notes(key: &str) -> bool {
    Path::new(key).file_name().is_some_and(|n| n == SCAN_NOTES)
}

/// The volume folders found in a file map that holds several (see
/// [`detect`]).
#[derive(Debug)]
pub(crate) struct Layout {
    /// The folder the package documents are read from: the volume of the
    /// lowest Index read, else the first volume folder by path.
    pub root: PathBuf,
    /// The Index of `root` when it is read as a volume; `None` when no
    /// folder could be read as one (no Index, an Index outside the set, or
    /// one another folder also gives).
    pub root_index: Option<u32>,
    /// The other volumes read, by Index.
    pub others: BTreeMap<u32, PathBuf>,
    /// What does not fit or was left out (`VolumeSetInconsistent`).
    pub issues: Vec<ValidationIssue>,
}

/// The volumes of a package as read (see `Imferno::volumes`).
#[derive(Debug, Default, Clone)]
pub(crate) struct VolumeSet {
    /// The VolumeCount of the Asset Map.
    pub count: u32,
    /// The folders of the volumes read, by Index (the root's included).
    pub roots: BTreeMap<u32, PathBuf>,
    /// What does not fit (`VolumeSetInconsistent`, `ChunksNotJoined`), at
    /// most [`MAX_ISSUES`] of each code (see [`Self::push`]).
    issues: Vec<ValidationIssue>,
    /// How many findings of each code were past [`MAX_ISSUES`].
    more: BTreeMap<String, usize>,
    /// Assets with a chunk on a volume that was not given, and those
    /// volumes, in Asset Map order.
    pub unavailable: Vec<(ImfUuid, String, BTreeSet<u32>)>,
    /// Assets whose file is not one chunk inside the package root: the
    /// asset path (that of its first chunk) and its chunks, in order.
    pub parts: HashMap<PathBuf, Vec<JoinPart>>,
    /// How many assets were joined from several chunks.
    pub joined: usize,
    /// Assets not read: a chunk on a volume not given or outside the set,
    /// or chunks that do not join.
    pub not_read: std::collections::HashSet<ImfUuid>,
}

impl VolumeSet {
    /// The volume set of an Asset Map of VolumeCount `count`, nothing read
    /// yet.
    pub fn new(count: u32) -> Self {
        VolumeSet {
            count,
            ..Default::default()
        }
    }

    /// Whether the Asset Map names several volumes.
    pub fn multi(&self) -> bool {
        self.count > 1
    }

    /// The folder of volume `index`, when it was read.
    pub fn root_of(&self, index: u32) -> Option<&Path> {
        self.roots.get(&index).map(PathBuf::as_path)
    }

    /// Add `issue`, unless [`MAX_ISSUES`] of its code are there: then it is
    /// counted in one more finding of that code.
    pub fn push(&mut self, issue: ValidationIssue) {
        let n = self.issues.iter().filter(|i| i.code == issue.code).count();
        if n < MAX_ISSUES {
            self.issues.push(issue);
        } else {
            *self.more.entry(issue.code.clone()).or_insert(0) += 1;
        }
    }

    /// The notices of the volume set: what was read, what does not fit,
    /// and what was not given.
    pub fn notices(&self) -> Vec<ValidationIssue> {
        let mut out = Vec::new();
        if self.roots.len() > 1 {
            let read: Vec<String> = self.roots.keys().map(u32::to_string).collect();
            out.push(
                ValidationIssue::from_rule(
                    &imferno::MultiVolumePackage,
                    ImfernoEdition::Current,
                    format!(
                        "The package spans {} volumes; volumes {} were read as one package.",
                        self.count,
                        join_and(&read)
                    ),
                )
                .with_detail(format!(
                    "Volume folders: {}. {} asset(s) split into chunks were joined.",
                    self.roots
                        .iter()
                        .map(|(i, p)| format!("{i}: {}", folder_name(p)))
                        .collect::<Vec<_>>()
                        .join(", "),
                    self.joined
                )),
            );
        }
        out.extend(self.issues.iter().cloned());
        for (code, n) in &self.more {
            let rule: &'static crate::diagnostics::rule::Rule<ImfernoEdition> =
                if code.ends_with("/ChunksNotJoined") {
                    &imferno::ChunksNotJoined
                } else {
                    &imferno::VolumeSetInconsistent
                };
            let what = if code.ends_with("/ChunksNotJoined") {
                "assets whose chunks do not join"
            } else {
                "problems with the volume set"
            };
            out.push(
                ValidationIssue::from_rule(
                    rule,
                    ImfernoEdition::Current,
                    format!("{n} more {what} were not listed."),
                )
                .with_detail(format!("Only the first {MAX_ISSUES} are reported.")),
            );
        }
        if !self.unavailable.is_empty() {
            let missing: BTreeSet<u32> = self
                .unavailable
                .iter()
                .flat_map(|(_, _, v)| v.iter().copied())
                .collect();
            let given: Vec<String> = self.roots.keys().map(u32::to_string).collect();
            let missing_s: Vec<String> = missing.iter().map(u32::to_string).collect();
            let n = self.unavailable.len();
            let given_s = match given.len() {
                0 => "no volume was read".to_string(),
                1 => format!("only volume {} was given", given[0]),
                _ => format!("only volumes {} were given", join_and(&given)),
            };
            let on = if missing_s.len() == 1 {
                format!("volume {}", missing_s[0])
            } else {
                format!("volumes {}", join_and(&missing_s))
            };
            let (assets, were) = if n == 1 {
                ("asset", "was")
            } else {
                ("assets", "were")
            };
            let mut listed: Vec<String> = self
                .unavailable
                .iter()
                .take(MAX_ISSUES)
                .map(|(id, path, v)| {
                    let v: Vec<String> = v.iter().map(u32::to_string).collect();
                    format!("{path} ({id}, volume {})", v.join(", "))
                })
                .collect();
            if n > MAX_ISSUES {
                listed.push(format!("and {} more", n - MAX_ISSUES));
            }
            out.push(
                ValidationIssue::from_rule(
                    &imferno::VolumesNotGiven,
                    ImfernoEdition::Current,
                    format!(
                        "The package spans {} volumes, but {given_s}: {n} {assets} on {on} \
                         {were} not checked.",
                        self.count,
                    ),
                )
                .with_detail(format!(
                    "Not checked: {}. Give the folder that holds every volume, one folder per \
                     volume with its ASSETMAP.xml and VOLINDEX.xml.",
                    listed.join("; ")
                )),
            );
        }
        out
    }
}

/// `a`, `a and b`, `a, b and c`.
fn join_and(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The name of folder `p`, for a message.
pub(crate) fn folder_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.display().to_string())
}

fn inconsistent(message: String, detail: String) -> ValidationIssue {
    ValidationIssue::from_rule(
        &imferno::VolumeSetInconsistent,
        ImfernoEdition::Current,
        message,
    )
    .with_detail(detail)
}

/// The volume folders of `files` (keys: absolute paths), when it holds
/// folders with an Asset Map at the same depth, the Asset Map of one of
/// them names more than one volume, and either there are several such
/// folders or the file map comes from the scan of a folder of volumes (it
/// has [`ScanNotes`]). `None` otherwise: the file map is one package
/// folder, read as before.
///
/// The volume set is that of the folder whose VOLINDEX.xml gives Index 1
/// (else of the first folder by path with a VolumeCount above 1). A folder
/// of the set is a volume by the Index of its VOLINDEX.xml. Every folder
/// that is not read is reported, naming it: one of another package or
/// volume set, one whose Asset Map cannot be read, one without a readable
/// VOLINDEX.xml or with an Index outside 1 to VolumeCount, the folders that
/// give the same Index (none of them is read: that volume counts as not
/// given), and what the scan left out (symbolic links, folders past
/// [`MAX_VOLUME_FOLDERS`]). Linear in the size of the file map.
pub(crate) fn detect(files: &BTreeMap<String, String>) -> Option<Layout> {
    // Each folder's Asset Map and Volume Index (the exact name first).
    #[derive(Default)]
    struct Folder<'a> {
        asset_map: Option<(bool, &'a str)>,
        volindex: Option<(bool, &'a str)>,
    }
    let mut folders: BTreeMap<&Path, Folder<'_>> = BTreeMap::new();
    let mut notes: Option<ScanNotes> = None;
    for (key, text) in files {
        let path = Path::new(key.as_str());
        if !super::rooted(path) {
            continue;
        }
        let (Some(dir), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str()))
        else {
            continue;
        };
        if name == SCAN_NOTES {
            notes = Some(ScanNotes::parse(text));
            continue;
        }
        let slot = if name.eq_ignore_ascii_case("ASSETMAP.xml") {
            (
                name == "ASSETMAP.xml",
                &mut folders.entry(dir).or_default().asset_map,
            )
        } else if name.eq_ignore_ascii_case("VOLINDEX.xml") {
            (
                name == "VOLINDEX.xml",
                &mut folders.entry(dir).or_default().volindex,
            )
        } else {
            continue;
        };
        let (exact, place) = slot;
        if place.is_none_or(|(was_exact, _)| exact && !was_exact) {
            *place = Some((exact, text.as_str()));
        }
    }
    let depth = folders
        .iter()
        .filter(|(_, f)| f.asset_map.is_some())
        .map(|(d, _)| d.components().count())
        .min()?;
    struct Candidate<'a> {
        dir: &'a Path,
        text: &'a str,
        /// The Asset Map Id and VolumeCount, when the Asset Map parses.
        map: Option<(ImfUuid, u32)>,
        index: Option<u32>,
    }
    let candidates: Vec<Candidate<'_>> = folders
        .iter()
        .filter(|(d, _)| d.components().count() == depth)
        .filter_map(|(dir, f)| {
            let text = f.asset_map?.1;
            Some(Candidate {
                dir,
                text,
                map: crate::assetmap::assetmap_head(text),
                index: f
                    .volindex
                    .and_then(|(_, t)| crate::assetmap::parse_volindex(t).ok())
                    .map(|v| v.index),
            })
        })
        .collect();
    let multi: Vec<&Candidate<'_>> = candidates
        .iter()
        .filter(|c| c.map.is_some_and(|(_, n)| n > 1))
        .collect();
    if multi.is_empty() || (candidates.len() < 2 && notes.is_none()) {
        return None;
    }
    let set = *multi
        .iter()
        .find(|c| c.index == Some(1))
        .or_else(|| multi.first())?;
    let (set_id, count) = set.map?;
    let mut issues = Vec::new();
    let notes = notes.unwrap_or_default();
    if notes.beyond > 0 {
        issues.push(inconsistent(
            format!(
                "The folder holds more than {MAX_VOLUME_FOLDERS} folders: {} were not looked at.",
                notes.beyond
            ),
            format!(
                "At most {MAX_VOLUME_FOLDERS} folders of a folder of volumes are read, by name; \
                 a volume among the others was not read."
            ),
        ));
    }
    for link in &notes.links {
        issues.push(inconsistent(
            format!("Folder '{link}' is a symbolic link, so it was not read."),
            "imferno does not follow a link out of the folder it was given.".into(),
        ));
    }
    // The folders of the set by Index; the others reported.
    let mut by_index: BTreeMap<u32, Vec<&Candidate<'_>>> = BTreeMap::new();
    let mut members: Vec<&Candidate<'_>> = Vec::new();
    for c in &candidates {
        let name = folder_name(c.dir);
        match c.map {
            None => {
                issues.push(inconsistent(
                    format!(
                        "The Asset Map of folder '{name}' could not be read, so it was not read."
                    ),
                    "A folder beside the volumes is read as one only when its Asset Map is \
                     that of the volume set."
                        .into(),
                ));
                continue;
            }
            Some((id, n)) if id != set_id => {
                let what = if n > 1 {
                    format!("a volume of another volume set (Asset Map {id})")
                } else {
                    format!("another package (Asset Map {id}, one volume)")
                };
                issues.push(inconsistent(
                    format!("Folder '{name}' holds {what}, so it was not read."),
                    format!(
                        "The volumes read are those of Asset Map {set_id}; give each package \
                         on its own."
                    ),
                ));
                continue;
            }
            Some(_) => {}
        }
        members.push(c);
        let Some(index) = c.index else {
            issues.push(inconsistent(
                format!("Folder '{name}' has no readable VOLINDEX.xml, so its volume is unknown."),
                "It holds the package's Asset Map but was not read: a volume of a \
                 multi-volume set is known by the Index of its VOLINDEX.xml."
                    .into(),
            ));
            continue;
        };
        if index == 0 || index > count {
            issues.push(inconsistent(
                format!(
                    "The VOLINDEX.xml of '{name}' gives Index {index}, outside the {count} \
                     volumes of the package."
                ),
                format!("'{name}' was not read."),
            ));
            continue;
        }
        by_index.entry(index).or_default().push(c);
    }
    let mut given: BTreeMap<u32, &Candidate<'_>> = BTreeMap::new();
    for (index, folders) in &by_index {
        if let [one] = folders.as_slice() {
            given.insert(*index, one);
            continue;
        }
        let names: Vec<String> = folders
            .iter()
            .map(|c| format!("'{}'", folder_name(c.dir)))
            .collect();
        let (say, read) = if names.len() == 2 {
            ("both say", "neither was read")
        } else {
            ("all say", "none of them was read")
        };
        issues.push(inconsistent(
            format!(
                "Folders {} {say} they are volume {index}, so {read}.",
                join_and(&names)
            ),
            format!(
                "Each volume of a set has its own Index (ST 429-9:2007 A.5); what is on \
                 volume {index} was not checked."
            ),
        ));
    }
    // The documents are read from the volume of the lowest Index read,
    // else from the first folder of the set.
    let (root, root_index) = match given.iter().next() {
        Some((i, c)) => (*c, Some(*i)),
        None => (*members.first()?, None),
    };
    let mut others = BTreeMap::new();
    for (index, c) in &given {
        if Some(*index) == root_index {
            continue;
        }
        if c.text != root.text {
            let name = folder_name(c.dir);
            issues.push(inconsistent(
                format!(
                    "The Asset Map of '{name}' differs from that of '{}'.",
                    folder_name(root.dir)
                ),
                format!(
                    "Each volume holds the same Asset Map (ST 429-9:2007 A.4); that of '{}' \
                     was used.",
                    folder_name(root.dir)
                ),
            ));
        }
        others.insert(*index, c.dir.to_path_buf());
    }
    Some(Layout {
        root: root.dir.to_path_buf(),
        root_index,
        others,
        issues,
    })
}

/// Why the chunks `chunks` of one asset do not join into one file in their
/// order (each starts where the one before ends, from 0, and has a
/// Length), or `None` when they do.
pub(crate) fn join_problem(chunks: &[crate::assetmap::Chunk]) -> Option<String> {
    let mut end: u64 = 0;
    for (k, c) in chunks.iter().enumerate() {
        let n = k + 1;
        let offset = c.offset.unwrap_or(0);
        if offset != end {
            return Some(if k == 0 {
                format!("chunk 1 starts at {offset}, not at 0")
            } else if offset < end {
                format!("chunk {n} starts at {offset}, inside chunk {k}, which ends at {end}")
            } else {
                format!("chunk {n} starts at {offset}, but chunk {k} ends at {end}")
            });
        }
        let Some(length) = c.length else {
            return Some(format!("chunk {n} has no Length"));
        };
        end = match offset.checked_add(length) {
            Some(e) => e,
            None => return Some(format!("chunk {n} ends past the largest possible size")),
        };
    }
    None
}

/// The `ChunksNotJoined` finding of asset `id`, first chunk `path`. With
/// `last`, the path of the last chunk, whose file alone was checked (a
/// package of one volume reads it, as it did before chunks were joined).
pub(crate) fn not_joined(
    id: &ImfUuid,
    path: &str,
    chunks: usize,
    why: &str,
    last: Option<&str>,
) -> ValidationIssue {
    let name = crate::diagnostics::short_name(path);
    let (message, detail) = match last {
        None => (
            format!(
                "The {chunks} chunks of '{name}' do not join into one file, so it was not checked."
            ),
            format!("Asset Id {id}: {why}"),
        ),
        Some(last) => (
            format!(
                "The {chunks} chunks of '{name}' do not join into one file; only the last was \
                 checked."
            ),
            format!("Asset Id {id}: {why}; only the file of the last chunk, '{last}', was checked"),
        ),
    };
    ValidationIssue::from_rule(&imferno::ChunksNotJoined, ImfernoEdition::Current, message)
        .with_detail(detail)
        .with_location(crate::diagnostics::Location::xml_element(
            "ASSETMAP.xml",
            format!("AssetMap/AssetList/Asset[Id={id}]/ChunkList"),
        ))
        .with_context("asset_uuid", id.to_string())
}

/// The `VolumeSetInconsistent` finding of chunks whose VolumeIndex is
/// outside the volume set: (asset Id, path, VolumeIndex), at most a few
/// listed.
pub(crate) fn out_of_set(count: u32, chunks: &[(ImfUuid, String, u32)]) -> ValidationIssue {
    let mut listed: Vec<String> = chunks
        .iter()
        .take(MAX_ISSUES)
        .map(|(id, p, v)| format!("{p} ({id}): VolumeIndex {v}"))
        .collect();
    if chunks.len() > MAX_ISSUES {
        listed.push(format!("and {} more", chunks.len() - MAX_ISSUES));
    }
    inconsistent(
        format!(
            "{} chunk(s) of the Asset Map name a volume outside its {count} volumes.",
            chunks.len()
        ),
        format!("Their assets were not checked: {}.", listed.join("; ")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assetmap::Chunk;

    fn chunk(offset: Option<u64>, length: Option<u64>) -> Chunk {
        Chunk {
            path: "a".into(),
            volume_index: 1,
            offset,
            length,
        }
    }

    #[test]
    fn chunks_join_when_each_starts_where_the_last_ends() {
        assert_eq!(
            join_problem(&[chunk(None, Some(10)), chunk(Some(10), Some(5))]),
            None
        );
        assert!(
            join_problem(&[chunk(Some(0), Some(10)), chunk(Some(11), Some(5))])
                .unwrap()
                .contains("but chunk 1 ends at 10")
        );
        assert!(
            join_problem(&[chunk(Some(0), Some(10)), chunk(Some(4), Some(5))])
                .unwrap()
                .contains("inside chunk 1")
        );
        assert!(join_problem(&[chunk(Some(3), Some(10))])
            .unwrap()
            .contains("not at 0"));
        assert!(
            join_problem(&[chunk(Some(0), None), chunk(Some(4), Some(5))])
                .unwrap()
                .contains("no Length")
        );
        assert!(join_problem(&[
            chunk(Some(0), Some(u64::MAX)),
            chunk(Some(u64::MAX), Some(5))
        ])
        .unwrap()
        .contains("largest"));
    }
}
