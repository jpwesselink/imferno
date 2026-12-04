//! Packages that span several volumes.
//!
//! ST 429-9:2007 lets a package span several volumes (§5.4 VolumeCount,
//! §7.2 Chunk VolumeIndex, §8 Volume Index) and split an asset into chunks
//! across them (§7.3 Offset, §7.4 Length). Each volume holds the same Asset
//! Map and a VOLINDEX.xml that gives its Index (Annex A.4, A.5). ST
//! 429-9:2014, which ST 2067-2:2016 and 2020 reference, allows one volume
//! only; ST 2067-2:2013 references no edition of ST 429-9.
//!
//! imferno reads a volume set when it is given a folder that holds the
//! volumes as sibling folders (`vol1/`, `vol2/`): each folder that holds an
//! Asset Map with a VolumeCount above 1 is a volume, known by the Index of
//! its VOLINDEX.xml, not by its name. The volume of Index 1 is read as the
//! package root. Each Chunk is read from the volume its VolumeIndex names,
//! and the chunks of a segmented asset are joined in ChunkList order
//! ([`crate::storage::package_files::PackageFile::joined`]) when they fit
//! together ([`join_problem`]). Volumes that were not given are reported
//! once (`IMFERNO:Package/VolumesNotGiven`), not as a missing file per
//! chunk. All of this is mechanics, for every edition; whether the edition
//! allows several volumes is up to its own rules.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use crate::assetmap::ImfUuid;
use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::diagnostics::ValidationIssue;

/// The most findings about the volume folders: the rest are counted in
/// the last one.
const MAX_ISSUES: usize = 10;

/// The volume folders found in a file map that holds several (see
/// [`detect`]).
#[derive(Debug)]
pub(crate) struct Layout {
    /// The folder of the volume read as the package root (Index 1 when
    /// given).
    pub root: PathBuf,
    /// The other volumes given, by Index.
    pub others: BTreeMap<u32, PathBuf>,
    /// What does not fit (`VolumeSetInconsistent`).
    pub issues: Vec<ValidationIssue>,
}

/// The volumes of a package as read (see `Imferno::volumes`).
#[derive(Debug, Default, Clone)]
pub(crate) struct VolumeSet {
    /// The VolumeCount of the Asset Map.
    pub count: u32,
    /// The folders of the volumes given, by Index (the root's included).
    pub roots: BTreeMap<u32, PathBuf>,
    /// What does not fit (`VolumeSetInconsistent`, `ChunksNotJoined`).
    pub issues: Vec<ValidationIssue>,
    /// Assets with a chunk on a volume that was not given, and those
    /// volumes, in Asset Map order.
    pub unavailable: Vec<(ImfUuid, String, BTreeSet<u32>)>,
    /// Assets whose file is not one chunk inside the package root: the
    /// asset path (that of its first chunk) and its chunks (the folder of
    /// the volume, the path of the chunk), in order.
    pub parts: HashMap<PathBuf, Vec<(PathBuf, PathBuf)>>,
    /// How many assets were joined from several chunks.
    pub joined: usize,
    /// Assets not read: a chunk on a volume not given or outside the set,
    /// or chunks that do not join.
    pub not_read: std::collections::HashSet<ImfUuid>,
}

impl VolumeSet {
    /// Whether the Asset Map names several volumes.
    pub fn multi(&self) -> bool {
        self.count > 1
    }

    /// The folder of volume `index`, when it was given.
    pub fn root_of(&self, index: u32) -> Option<&Path> {
        self.roots.get(&index).map(PathBuf::as_path)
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
                0 => "no volume was given".to_string(),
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

/// Push `issue` unless [`MAX_ISSUES`] are there; count the rest in `more`.
fn push_capped(issues: &mut Vec<ValidationIssue>, more: &mut usize, issue: ValidationIssue) {
    if issues.len() < MAX_ISSUES {
        issues.push(issue);
    } else {
        *more += 1;
    }
}

/// The volume folders of `files` (keys: absolute paths), when it holds
/// several folders with an Asset Map at the same depth and the Asset Map
/// of one of them names more than one volume. `None` otherwise: the file
/// map is one package folder, read as before.
///
/// The folder whose VOLINDEX.xml gives Index 1 is the root (else the first
/// such folder by path). Every other folder with the same Asset Map Id is
/// a volume, by the Index of its VOLINDEX.xml; one without a readable
/// VOLINDEX.xml, with an Index outside 1 to VolumeCount, or with the Index
/// of a volume already found, is not read and is reported. Linear in the
/// size of the file map.
pub(crate) fn detect(files: &HashMap<String, String>) -> Option<Layout> {
    // Each folder's Asset Map and Volume Index (the exact name first).
    #[derive(Default)]
    struct Folder<'a> {
        asset_map: Option<(bool, &'a str)>,
        volindex: Option<(bool, &'a str)>,
    }
    let mut folders: BTreeMap<&Path, Folder<'_>> = BTreeMap::new();
    for (key, text) in files {
        let path = Path::new(key.as_str());
        if !super::rooted(path) {
            continue;
        }
        let (Some(dir), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str()))
        else {
            continue;
        };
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
        id: ImfUuid,
        count: u32,
        index: Option<u32>,
    }
    let candidates: Vec<Candidate<'_>> = folders
        .iter()
        .filter(|(d, _)| d.components().count() == depth)
        .filter_map(|(dir, f)| {
            let text = f.asset_map?.1;
            let map = crate::assetmap::parse_assetmap(text).ok()?;
            Some(Candidate {
                dir,
                text,
                id: map.id,
                count: map.volume_count,
                index: f
                    .volindex
                    .and_then(|(_, t)| crate::assetmap::parse_volindex(t).ok())
                    .map(|v| v.index),
            })
        })
        .collect();
    if candidates.len() < 2 {
        return None;
    }
    let multi: Vec<&Candidate<'_>> = candidates.iter().filter(|c| c.count > 1).collect();
    let root = *multi
        .iter()
        .find(|c| c.index == Some(1))
        .or_else(|| multi.first())?;
    let root_index = root.index.unwrap_or(1);
    let count = root.count;
    let mut issues = Vec::new();
    let mut more = 0usize;
    if root_index == 0 || root_index > count {
        push_capped(
            &mut issues,
            &mut more,
            inconsistent(
                format!(
                    "The VOLINDEX.xml of '{}' gives Index {root_index}, outside the {count} \
                     volumes of the package.",
                    folder_name(root.dir)
                ),
                "It was read as the first volume all the same.".into(),
            ),
        );
    }
    let mut others: BTreeMap<u32, PathBuf> = BTreeMap::new();
    for c in candidates
        .iter()
        .filter(|c| c.id == root.id && c.dir != root.dir)
    {
        let name = folder_name(c.dir);
        let Some(index) = c.index else {
            push_capped(
                &mut issues,
                &mut more,
                inconsistent(
                    format!(
                        "Folder '{name}' has no readable VOLINDEX.xml, so its volume is unknown."
                    ),
                    "It holds the package's Asset Map but was not read: a volume of a \
                     multi-volume set is known by the Index of its VOLINDEX.xml."
                        .into(),
                ),
            );
            continue;
        };
        if index == 0 || index > count {
            push_capped(
                &mut issues,
                &mut more,
                inconsistent(
                    format!(
                        "The VOLINDEX.xml of '{name}' gives Index {index}, outside the {count} \
                         volumes of the package."
                    ),
                    format!("'{name}' was not read."),
                ),
            );
            continue;
        }
        if index == root_index || others.contains_key(&index) {
            let first = if index == root_index {
                folder_name(root.dir)
            } else {
                folder_name(&others[&index])
            };
            push_capped(
                &mut issues,
                &mut more,
                inconsistent(
                    format!(
                        "Two folders of the package say they are volume {index}: '{first}' \
                         was read and '{name}' was not."
                    ),
                    "Each volume of a set has its own Index (ST 429-9:2007 A.5).".into(),
                ),
            );
            continue;
        }
        if c.text != root.text {
            push_capped(
                &mut issues,
                &mut more,
                inconsistent(
                    format!(
                        "The Asset Map of '{name}' differs from that of '{}'.",
                        folder_name(root.dir)
                    ),
                    format!(
                        "Each volume holds the same Asset Map (ST 429-9:2007 A.4); that of \
                         '{}' (volume {root_index}) was used.",
                        folder_name(root.dir)
                    ),
                ),
            );
        }
        others.insert(index, c.dir.to_path_buf());
    }
    if more > 0 {
        issues.push(inconsistent(
            format!("{more} more problems with the volume folders were not listed."),
            format!("Only the first {MAX_ISSUES} are reported."),
        ));
    }
    Some(Layout {
        root: root.dir.to_path_buf(),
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

/// The `ChunksNotJoined` finding of asset `id`, first chunk `path`.
pub(crate) fn not_joined(id: &ImfUuid, path: &str, chunks: usize, why: &str) -> ValidationIssue {
    ValidationIssue::from_rule(
        &imferno::ChunksNotJoined,
        ImfernoEdition::Current,
        format!(
            "The {chunks} chunks of '{}' do not join into one file, so it was not checked.",
            crate::diagnostics::short_name(path)
        ),
    )
    .with_detail(format!("Asset Id {id}: {why}"))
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
