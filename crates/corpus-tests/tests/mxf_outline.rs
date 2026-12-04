//! The outline of an MXF file (`imferno_core::mxf::outline`) on Track
//! Files the builder writes: read from disk, and collected while a package
//! is validated through random access to its files (as the browser does),
//! where it is built from what the checks read and nothing more.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use corpus_tests::random_access::{package_files, package_files_limited, validate_with_files};
use imferno_builder::{App, App2E, Imp, Recipe, TrackFile};
use imferno_core::mxf::outline::{
    self, EssenceKind, EssenceScan, MetadataSet, MxfOutline, PartitionKind, Presence,
};
use imferno_core::package::ValidationOptions;
use imferno_core::storage::package_files::ReadLimits;

fn write(dir: &Path, name: &str, tf: &TrackFile) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, tf.bytes()).expect("write track file");
    p
}

fn sets<'a>(set: &'a MetadataSet, out: &mut Vec<&'a MetadataSet>) {
    out.push(set);
    for c in &set.children {
        sets(c, out);
    }
}

fn all_sets(o: &MxfOutline) -> Vec<&MetadataSet> {
    let mut v = Vec::new();
    if let Some(root) = &o.header_metadata {
        sets(root, &mut v);
    }
    v
}

fn field<'a>(set: &'a MetadataSet, name: &str) -> Option<&'a str> {
    set.fields
        .iter()
        .find(|f| f.name == name)
        .map(|f| f.value.as_str())
}

/// A package of a preset recipe, written to a temporary folder.
fn preset_package(prefix: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/recipes/presets");
    let path = std::fs::read_dir(&dir)
        .expect("corpus/recipes/presets")
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| s.strip_prefix(prefix))
                .is_some_and(|rest| rest.starts_with('-') && rest.len() == 9)
        })
        .unwrap_or_else(|| panic!("no preset {prefix}"));
    let recipe = Recipe::from_toml(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let pkg = tmp.path().join(prefix);
    Imp::from_recipe(&recipe)
        .unwrap()
        .write_to_dir(&pkg)
        .unwrap();
    let pkg = pkg.canonicalize().unwrap();
    (tmp, pkg)
}

fn mxf_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "mxf"))
        .collect();
    v.sort();
    v
}

/// Validate `dir` by random access with outlines collected.
fn collect(dir: &Path, limits: Option<ReadLimits>) -> BTreeMap<PathBuf, MxfOutline> {
    let files = match limits {
        Some(l) => package_files_limited(dir, l),
        None => package_files(dir),
    };
    let options = ValidationOptions {
        skip_hashes: true,
        ..Default::default()
    };
    let ((report, _), outlines) = outline::collect(|| validate_with_files(dir, files, &options));
    assert!(report.is_some(), "the package parses");
    outlines
}

#[test]
fn a_picture_track_file_on_disk() {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::App2E(App2E::V2020);
    let tf = TrackFile::picture_j2k(app)
        .seed(7)
        .role("t/0")
        .frames(5)
        .build();
    let path = write(tmp.path(), "picture.mxf", &tf);
    let o = outline::outline_of_file(&path).unwrap();

    assert_eq!(o.file_size, std::fs::metadata(&path).unwrap().len());
    assert_eq!(o.essence_kind, Some(EssenceKind::Picture));
    assert!(!o.encrypted);
    assert!(o.partitions_complete);
    let kinds: Vec<PartitionKind> = o.partitions.iter().map(|p| p.kind).collect();
    assert_eq!(
        kinds,
        [
            PartitionKind::Header,
            PartitionKind::Body,
            PartitionKind::Body,
            PartitionKind::Footer
        ]
    );
    // The partitions tile the file up to the Random Index Pack.
    let rip = o.rip.as_ref().expect("a Random Index Pack");
    for w in o.partitions.windows(2) {
        assert_eq!(w[0].offset + w[0].length, w[1].offset);
    }
    let last = o.partitions.last().unwrap();
    assert_eq!(last.offset + last.length, rip.offset);
    assert_eq!(rip.offset + rip.length, o.file_size);
    assert_eq!(rip.entries.len(), 4);
    assert_eq!(o.rip_state, Presence::Read);

    // Essence partition: five frames, counted; index partition: five entries.
    let essence = o.partitions[1].essence.as_ref().expect("essence");
    assert_eq!(essence.scan, EssenceScan::Counted);
    assert_eq!(essence.items, Some(5));
    assert_eq!(o.partitions[1].body_sid, 1);
    let index = o.partitions[2].index.as_ref().expect("index");
    assert_eq!(index.state, Presence::Read);
    assert_eq!(index.segments.len(), 1);
    assert_eq!(index.segments[0].entries, 5);
    assert_eq!(index.segments[0].edit_rate.as_deref(), Some("24/1"));
    assert!(o
        .partitions
        .iter()
        .all(|p| p.closed == Some(true) && p.complete == Some(true) && p.kag == 1));
    assert_eq!(
        o.partitions[0].essence_containers[0].name.as_deref(),
        Some("MXFGCP1FrameWrappedPictureElement")
    );
    assert!(o
        .operational_pattern
        .as_ref()
        .unwrap()
        .name
        .as_deref()
        .unwrap()
        .starts_with("MXFOP1a"));

    // Header metadata: Preface → Identification, ContentStorage → packages
    // → tracks → Sequence; the File Package's descriptor; every set located
    // in the partition the metadata was read from.
    assert_eq!(o.header_metadata_state, Presence::Read);
    let root = o.header_metadata.as_ref().unwrap();
    assert_eq!(root.class, "Preface");
    let classes: Vec<&str> = root.children.iter().map(|c| c.class.as_str()).collect();
    assert_eq!(classes, ["Identification", "ContentStorage"]);
    let all = all_sets(&o);
    let from = o
        .partitions
        .iter()
        .find(|p| Some(p.offset) == o.header_metadata_partition)
        .and_then(|p| p.header_metadata)
        .expect("the partition the header metadata was read from");
    for s in &all {
        let at = s
            .offset
            .unwrap_or_else(|| panic!("{} not located", s.class));
        assert!(at >= from.offset && at + s.length.unwrap() <= from.offset + from.length);
    }
    assert!(all.iter().any(|s| s.class == "MaterialPackage"));
    let track = all
        .iter()
        .find(|s| s.class == "TimelineTrack")
        .expect("a track");
    assert_eq!(field(track, "EditRate"), Some("24/1"));
    let sequence = all.iter().find(|s| s.class == "Sequence").unwrap();
    assert_eq!(
        field(sequence, "ComponentDataDefinition"),
        Some("PictureEssenceTrack")
    );
    assert_eq!(field(sequence, "ComponentLength"), Some("5"));
    let descriptor = all
        .iter()
        .find(|s| s.class == "CDCIDescriptor" || s.class == "RGBADescriptor")
        .expect("a picture descriptor");
    assert!(field(descriptor, "StoredWidth").is_some());
    assert!(descriptor
        .children
        .iter()
        .any(|c| c.class == "JPEG2000SubDescriptor"));
}

#[test]
fn an_audio_track_file_lists_its_channel_labels() {
    let tmp = tempfile::tempdir().unwrap();
    let tf = TrackFile::audio_pcm(48_000, 2)
        .seed(7)
        .role("t/1")
        .frames(3)
        .build();
    let o = outline::outline_of_file(&write(tmp.path(), "audio.mxf", &tf)).unwrap();
    assert_eq!(o.essence_kind, Some(EssenceKind::Sound));
    let all = all_sets(&o);
    let wave = all.iter().find(|s| s.class == "WAVEPCMDescriptor").unwrap();
    assert_eq!(field(wave, "ChannelCount"), Some("2"));
    let tags: Vec<&str> = all
        .iter()
        .filter_map(|s| field(s, "MCATagSymbol"))
        .collect();
    assert_eq!(tags, ["chL", "chR", "sgST"]);
    // Clip-wrapped: one essence element.
    assert_eq!(o.partitions[1].essence.as_ref().unwrap().items, Some(1));
}

#[test]
fn an_encrypted_track_file() {
    let (_tmp, dir) = preset_package("app2e2020-encrypted");
    let outlines: Vec<MxfOutline> = mxf_files(&dir)
        .iter()
        .map(|p| outline::outline_of_file(p).unwrap())
        .collect();
    let enc: Vec<&MxfOutline> = outlines.iter().filter(|o| o.encrypted).collect();
    assert_eq!(enc.len(), 1, "the picture is encrypted, the rest is not");
    let o = enc[0];
    assert_eq!(o.essence_kind, Some(EssenceKind::Picture));
    let essence = o.partitions[1].essence.as_ref().unwrap();
    assert!(essence.items.unwrap() > 0);
    assert_eq!(
        essence.encrypted, essence.items,
        "every essence item is an encrypted triplet"
    );
    assert!(o.partitions[0]
        .essence_containers
        .iter()
        .any(|l| l.name.as_deref() == Some("MXFGCFrameWrappedEncryptedData")));
    assert!(all_sets(o)
        .iter()
        .any(|s| s.class == "CryptographicContext"));
}

/// Through random access, the outline is that of the file on disk: the
/// checks read every part it shows (a small file's essence is scanned).
#[test]
fn random_access_gives_the_outline_of_disk() {
    for preset in [
        "app2e2020-base",
        "app2e2020-encrypted",
        "app2e2020-iab",
        "app2e2020-isxd",
        "app2e2020-sadm",
    ] {
        let (_tmp, dir) = preset_package(preset);
        let outlines = collect(&dir, None);
        let files = mxf_files(&dir);
        assert_eq!(
            outlines.len(),
            files.len(),
            "{preset}: one outline per MXF file"
        );
        for path in files {
            let disk = outline::outline_of_file(&path).unwrap();
            let mut random = outlines
                .get(&path)
                .unwrap_or_else(|| panic!("{}", path.display()))
                .clone();
            // The checks need not walk every essence item: what they did
            // not read is marked, never guessed.
            for (r, d) in random.partitions.iter_mut().zip(&disk.partitions) {
                if let (Some(re), Some(de)) = (r.essence.as_mut(), d.essence.as_ref()) {
                    if re.scan == EssenceScan::NotRead {
                        assert_eq!((re.items, re.fill, re.encrypted), (None, None, None));
                        *re = de.clone();
                    }
                }
            }
            assert_eq!(random, disk, "{preset}: {}", path.display());
        }
        let kinds: Vec<Option<EssenceKind>> = outlines.values().map(|o| o.essence_kind).collect();
        let want = match preset {
            "app2e2020-iab" => EssenceKind::Iab,
            "app2e2020-isxd" => EssenceKind::Isxd,
            "app2e2020-sadm" => EssenceKind::Sadm,
            _ => EssenceKind::Picture,
        };
        assert!(kinds.contains(&Some(want)), "{preset}: {kinds:?}");
    }
}

/// Past the read limits, what was not read is marked as not read, never as
/// absent.
#[test]
fn what_the_read_limits_cut_off_is_not_read() {
    let (_tmp, dir) = preset_package("app2e2020-base");
    let outlines = collect(
        &dir,
        Some(ReadLimits {
            bytes: 2048,
            reads: 1,
        }),
    );
    assert!(!outlines.is_empty());
    for (path, o) in &outlines {
        let disk = outline::outline_of_file(path).unwrap();
        assert_eq!(disk.rip_state, Presence::Read);
        assert_ne!(o.rip_state, Presence::Absent, "{}", path.display());
        if o.rip.is_none() {
            assert_eq!(o.rip_state, Presence::NotRead);
        }
        assert_ne!(
            o.header_metadata_state,
            Presence::Absent,
            "{}",
            path.display()
        );
        for p in &o.partitions {
            if let Some(i) = &p.index {
                assert!(matches!(i.state, Presence::Read | Presence::NotRead));
            }
        }
        // Not every partition could be found from 2 KiB.
        assert!(!o.partitions_complete || o.partitions.len() == disk.partitions.len());
    }
}

/// Without outlines asked for, none are made.
#[test]
fn nothing_is_collected_outside_collect() {
    let (_tmp, dir) = preset_package("app2e2020-base");
    let options = ValidationOptions {
        skip_hashes: true,
        ..Default::default()
    };
    validate_with_files(&dir, package_files(&dir), &options);
    let ((), outlines) = outline::collect(|| ());
    assert!(outlines.is_empty());
}

/// What the playground does with a finding on an MXF file: find, in the
/// outline collected while the package was validated by random access, the
/// part that starts at the finding's byte offset. A header metadata finding
/// lands on the set it names, a partition finding on the partition pack.
#[test]
fn a_finding_offset_is_where_the_outline_shows_its_set_or_partition() {
    use imferno_builder::rule_cases::RULE_MUTATIONS;
    let case = |code: &str| {
        RULE_MUTATIONS
            .iter()
            .find(|m| m.code == code)
            .unwrap_or_else(|| panic!("no case {code}"))
    };
    for (code, set) in [
        // A header metadata set: the sound descriptor.
        (
            "ST2067-2:2020:5.3.2.3/QuantizationBitsNot24",
            Some("WAVEPCMDescriptor"),
        ),
        // A partition pack: the body partition whose ThisPartition is wrong.
        ("ST377-1:2011:7.1/ThisPartitionOffset", None),
    ] {
        let entry = case(code);
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("pkg");
        Imp::from_recipe(&entry.recipe().unwrap())
            .unwrap()
            .write_to_dir(&dir)
            .unwrap();
        let dir = dir.canonicalize().unwrap();
        let options = ValidationOptions {
            skip_hashes: true,
            ..Default::default()
        };
        let ((report, _), outlines) =
            outline::collect(|| validate_with_files(&dir, package_files(&dir), &options));
        let report = report.expect("the package parses");
        let finding = report
            .errors
            .iter()
            .chain(&report.warnings)
            .find(|i| i.code == code)
            .unwrap_or_else(|| panic!("{code} is raised"));
        let loc = &finding.location;
        let name = loc.file.as_ref().and_then(|f| f.file_name()).unwrap();
        let o = outlines
            .iter()
            .find(|(p, _)| p.file_name() == Some(name))
            .map(|(_, o)| o)
            .unwrap_or_else(|| panic!("{code}: an outline of {name:?}"));
        let at = loc.offset.unwrap_or_else(|| panic!("{code}: no offset"));
        match set {
            Some(class) => {
                assert_eq!(loc.path.as_deref(), Some(class), "{code}");
                let found = all_sets(o)
                    .into_iter()
                    .find(|s| s.offset == Some(at))
                    .unwrap_or_else(|| panic!("{code}: no set at byte {at}"));
                assert_eq!(found.class, class, "{code}");
            }
            None => {
                let p = o
                    .partitions
                    .iter()
                    .find(|p| p.offset == at)
                    .unwrap_or_else(|| panic!("{code}: no partition at byte {at}"));
                assert_eq!(p.kind, PartitionKind::Body, "{code}");
            }
        }
    }
}
