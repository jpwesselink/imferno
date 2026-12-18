//! Supplemental packages written together with the package they depend on
//! (ST 2067-2:2013 §7.6 Partial IMP; 2016 §7.2.3 and 2020 §7.2, an IMP
//! that is not complete): an original version in `ov/` with a CPL of
//! picture and audio, and a version file in `vf/` whose CPL plays that
//! picture and audio and adds its own timed text. Each folder is a package
//! of its own. Committed as `corpus/recipes/supplemental/…`; the corpus
//! tests validate `vf/` with `ov/` (`imferno validate vf --with ov`) and
//! check that the findings are exactly those the recipe expects, and that
//! `vf/` alone says which Track Files it could not check.
//!
//! The faults are ones only a package validated with another shows: a
//! Track File of the original is read only for what relates it to the
//! version file's CPL (its Package UID against the CPL TrackFileId, its
//! descriptor against the CPL's copy); and two Packing Lists can only
//! disagree on an asset across packages when both are read.
//!
//! A case counts as the sample package of the one rule it breaks
//! ([`covered_rule`]) only when it rests on nothing contested. A version
//! file whose Packing List lists a Track File of the original that it
//! does not contain (`lists`) is such a construction under
//! ST 2067-2:2013 §7.1, which makes an IMP one Packing List and all the
//! assets it references; a case built on it is a test of how imferno
//! behaves, not a sample package.

/// The App #2E 2020 original version and version file, after the fields
/// of a recipe that come before its tables.
macro_rules! app2e_2020 {
    () => {
        r#"
[[track_file]]
role = "picture"
kind = "picture"

[[track_file]]
role = "audio"
kind = "audio"

[[track_file]]
role = "timed-text"
kind = "timed-text"

[[cpl]]
app = "app2e2020"
track_files = ["picture", "audio"]

[[cpl]]
app = "app2e2020"
track_files = ["picture", "audio", "timed-text"]

[supplemental]
cpls = [1]
track_files = ["timed-text"]
"#
    };
}

/// The App #2 2013 original version and version file, after the fields
/// of a recipe that come before its tables.
macro_rules! app2_2013 {
    () => {
        r#"
[[track_file]]
role = "picture"
kind = "picture"

[[track_file]]
role = "audio"
kind = "audio"

[[track_file]]
role = "timed-text"
kind = "timed-text"

[[cpl]]
app = "app2v2013"
track_files = ["picture", "audio"]

[[cpl]]
app = "app2v2013"
track_files = ["picture", "audio", "timed-text"]

[supplemental]
cpls = [1]
track_files = ["timed-text"]
"#
    };
}

/// App #2E 2020: a version file that adds timed text to its original.
pub const APP2E_2020: &str = concat!(
    r#"
format = 10
name = "app2e2020-version-file"
case = "supplemental/app2e2020-version-file"
seed = 41
description = "Two App #2E 2020 packages: an original version in ov/, whose CPL plays a picture and an audio Track File, and a version file in vf/, whose CPL plays the same picture and audio and adds a timed text Track File of its own. Validated with the original (imferno validate vf --with ov), every Track File the version file's CPL plays is found and checked, and there is no finding. Validated alone, the version file says which two Track Files it could not check."
expect = "valid"
"#,
    app2e_2020!()
);

/// App #2 2013: a version file that adds timed text to its original.
pub const APP2_2013: &str = concat!(
    r#"
format = 10
name = "app2v2013-version-file"
case = "supplemental/app2v2013-version-file"
seed = 42
description = "Two App #2 2013 packages: an original version in ov/, whose CPL plays a picture and an audio Track File, and a version file in vf/, whose CPL plays the same picture and audio and adds a timed text Track File of its own. Validated with the original (imferno validate vf --with ov), every Track File the version file's CPL plays is found and checked, and no rule is broken. ST 2067-2:2013 sets no delivery rules, which imferno says once. Validated alone, the version file says which two Track Files it could not check."
expect = "IMFERNO:Package/DeliveryNotChecked Info"
"#,
    app2_2013!()
);

/// The version file's copy of the audio descriptor has no channel labels;
/// the original's audio Track File has them.
pub const MCA_SUB_DESCRIPTORS: &str = concat!(
    r#"
format = 10
name = "mca-sub-descriptors"
case = "supplemental/st2067-2-2020/mca-sub-descriptors"
seed = 41
description = "The App #2E 2020 version file of supplemental/app2e2020-version-file, validated with its original version: the version file's CPL describes the original's audio Track File with an Essence Descriptor that has no SubDescriptors, so the CPL gives the audio no channel labels, which ST 2067-2:2020 §5.3.6.2 requires. The audio Track File in the original has its labels, so the CPL's copy of its descriptor also differs from the file (§6.8), which imferno finds by reading the file from the original. Validated alone, the version file reports only the channel label rule."
expect = "ST2067-2:2020:5.3.6.2/MCASubDescriptors Error; ST2067-2:2020:6.8/EssenceDescriptorDiffersFromTrackFile Error"
"#,
    app2e_2020!(),
    r#"
[[mutation]]
target = "cpl/1/SubDescriptors#1"
value = "remove"
"#
);

/// The original's picture Track File has another Package UID than its
/// Packing List asset Id.
pub const TRACK_FILE_ID_PACKAGE_UID_MISMATCH: &str = concat!(
    r#"
format = 10
name = "track-file-id-package-uid-mismatch"
case = "supplemental/st2067-2-2020/track-file-id-package-uid-mismatch"
seed = 41
description = "The App #2E 2020 version file of supplemental/app2e2020-version-file, validated with its original version: the original's picture Track File has a Top-level File Package UID whose last byte differs from its asset Id, so the TrackFileId the version file's CPL gives for it is not the material number of that Package UID (ST 2067-2:2020 §6.5). That the original's Packing List gives it another Id than its Package UID is the original's own finding (AssetIdPackageUidMismatch), reported when the original is validated, not with the version file."
expect = "ST2067-2:2020:6.5/TrackFileIdPackageUidMismatch Error"
"#,
    app2e_2020!(),
    r#"
[[mutation]]
target = "trackfile/picture/item/SourcePackage/PackageID"
value = "patch:31:ff"

[[mutation]]
target = "trackfile/picture/item/EssenceData/LinkedPackageID"
value = "patch:31:ff"

[[mutation]]
target = "trackfile/picture/item/SourceClip#0/SourcePackageID"
value = "patch:31:ff"
"#
);

/// The version file's Packing List lists the original's picture, which it
/// does not contain, and gives it another size than the original's
/// Packing List. A test of how imferno compares Packing Lists across
/// packages, not a sample package of the rule: under ST 2067-2:2013 §7.1
/// such a version file is probably not an IMP (see [`covered_rule`]).
pub const PACKING_LISTS_DISAGREE_ON_ASSET: &str = concat!(
    r#"
format = 10
name = "packing-lists-disagree-on-asset"
case = "supplemental/st2067-2-2013/packing-lists-disagree-on-asset"
seed = 42
description = "The App #2 2013 version file of supplemental/app2v2013-version-file, its Packing List also listing the original's picture, which is not in the version file's Asset Map, and giving it a Size of 1024 bytes; the original's Packing List gives its true size. Validated with its original version: two Packing Lists that give one asset Id different sizes describe two assets under one Id, which ST 2067-2:2013 §7.2 does not allow. The picture is read from the original. ST 2067-2:2013 sets no delivery rules, which imferno says once. Not a sample package of the rule: ST 2067-2:2013 §7.1 makes an IMP one Packing List and all the assets it references, so a Packing List that lists an asset its package does not contain is probably not conformant; this case only tests how imferno compares the two Packing Lists."
expect = "ST2067-2:2013:7.2/PackingListsDisagreeOnAsset Error; IMFERNO:Package/DeliveryNotChecked Info"
"#,
    app2_2013!(),
    r#"lists = ["picture"]

[[mutation]]
target = "supplemental/pkl/Size#0"
value = "text:1024"
"#
);

/// The version file carries a copy of the original's picture under the
/// same Id, written again a year later by the same application (ST 377-1
/// §7.5.2 rule 1: it updates the Modification Date): the two Packing Lists
/// give that Id different Hashes. Both packages contain every asset their
/// Packing List lists, so the case rests on nothing contested: the sample
/// package of the rule (a Warning under ST 2067-2:2016 and 2020).
pub const PACKING_LISTS_DISAGREE_ON_ASSET_2020: &str = concat!(
    r#"
format = 10
name = "packing-lists-disagree-on-asset"
case = "supplemental/st2067-2-2020/packing-lists-disagree-on-asset"
seed = 41
description = "The App #2E 2020 version file of supplemental/app2e2020-version-file, validated with its original version: the version file carries its own copy of the original's picture Track File, under the same asset Id, written again a year later by the same application (the same essence and header metadata, with a later FileLastModified and Modification Date, as ST 377-1 §7.5.2 rule 1 allows). Each package contains every asset its Packing List lists, and each Packing List gives the Hash of its own copy, so the two Packing Lists give the picture's Id different Hashes. ST 2067-2:2020 §7.3.1 requires only that the Ids within one Packing List differ; that two Packing Lists giving one Id different Hashes describe two different assets is an inference, so imferno reports it as a warning for review."
expect = "ST2067-2:2020:7.3.1/PackingListsDisagreeOnAsset Warning"
"#,
    app2e_2020!(),
    r#"copies = ["picture"]
"#
);

/// Every committed supplemental case.
pub const SUPPLEMENTAL_CASES: &[&str] = &[
    APP2E_2020,
    APP2_2013,
    MCA_SUB_DESCRIPTORS,
    TRACK_FILE_ID_PACKAGE_UID_MISMATCH,
    PACKING_LISTS_DISAGREE_ON_ASSET,
    PACKING_LISTS_DISAGREE_ON_ASSET_2020,
];

/// The rule a case shows alone: the one code its `expect` lists that is
/// not imferno's own; `None` for a case that breaks no rule.
pub fn rule_code(recipe: &crate::Recipe) -> Option<String> {
    use crate::readme::Expect;
    let codes: Vec<String> = match Expect::parse(recipe.expect.as_deref()?).ok()? {
        Expect::Valid => Vec::new(),
        Expect::Finding { code, .. } => vec![code],
        Expect::Findings(all) => all.into_iter().map(|(code, _)| code).collect(),
    };
    let mut rules = codes.into_iter().filter(|c| !c.starts_with("IMFERNO:"));
    let code = rules.next()?;
    rules.next().is_none().then_some(code)
}

/// The rule a case is the sample package of: its [`rule_code`], unless
/// the version file's Packing List lists a Track File of the original it
/// does not contain (`lists`), which ST 2067-2:2013 §7.1 probably does
/// not allow; such a case tests imferno's behaviour, not the rule.
pub fn covered_rule(recipe: &crate::Recipe) -> Option<String> {
    if recipe
        .supplemental
        .as_ref()
        .is_some_and(|s| !s.lists.is_empty())
    {
        return None;
    }
    rule_code(recipe)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Imp, Recipe};

    /// Each case parses, names a case under `supplemental/`, and is written
    /// as two packages, `ov/` and `vf/`, each with its CPL, Packing List,
    /// Asset Map and Volume Index; the README is in `vf/`.
    #[test]
    fn cases_are_two_packages() {
        for text in SUPPLEMENTAL_CASES {
            let r = Recipe::from_toml(text).unwrap();
            let name = r.case_name().unwrap();
            assert!(name.starts_with("supplemental/"), "{name}");
            let files = Imp::from_recipe(&r).unwrap().write_to_memory();
            assert!(files
                .iter()
                .all(|(n, _)| n.starts_with("ov/") || n.starts_with("vf/")));
            for dir in ["ov", "vf"] {
                let count = |prefix: &str| {
                    files
                        .iter()
                        .filter(|(n, _)| {
                            n.strip_prefix(&format!("{dir}/"))
                                .is_some_and(|f| f.starts_with(prefix))
                        })
                        .count()
                };
                for prefix in ["PKL_", "CPL_", "ASSETMAP.xml", "VOLINDEX.xml"] {
                    assert_eq!(count(prefix), 1, "{name} {dir} {prefix}");
                }
            }
            assert!(files.iter().any(|(n, _)| n == "vf/README.md"));
            assert!(!files.iter().any(|(n, _)| n == "ov/README.md"));
            // The timed text is the version file's, picture and audio the
            // original's; a copy of the picture is the version file's too.
            let copies = r.supplemental.as_ref().unwrap().copies.len();
            let mut dirs: Vec<&str> = files
                .iter()
                .filter(|(n, _)| n.ends_with(".mxf"))
                .map(|(n, _)| n.split('/').next().unwrap())
                .collect();
            dirs.sort();
            assert_eq!(
                dirs,
                [&["ov", "ov", "vf"][..], &vec!["vf"; copies]].concat(),
                "{name}"
            );
        }
    }

    /// The failing cases each name one rule, but the descriptor case,
    /// which breaks two; the passing ones none.
    #[test]
    fn each_failing_case_names_one_rule() {
        let codes: Vec<Option<String>> = SUPPLEMENTAL_CASES
            .iter()
            .map(|t| rule_code(&Recipe::from_toml(t).unwrap()))
            .collect();
        assert_eq!(
            codes,
            [
                None,
                None,
                None,
                Some("ST2067-2:2020:6.5/TrackFileIdPackageUidMismatch".into()),
                Some("ST2067-2:2013:7.2/PackingListsDisagreeOnAsset".into()),
                Some("ST2067-2:2020:7.3.1/PackingListsDisagreeOnAsset".into()),
            ]
        );
    }

    /// Only the cases that rest on nothing contested are sample packages:
    /// not the one whose version file lists a Track File it does not
    /// contain.
    #[test]
    fn covered_rules() {
        let covered: Vec<String> = SUPPLEMENTAL_CASES
            .iter()
            .filter_map(|t| covered_rule(&Recipe::from_toml(t).unwrap()))
            .collect();
        assert_eq!(
            covered,
            [
                "ST2067-2:2020:6.5/TrackFileIdPackageUidMismatch",
                "ST2067-2:2020:7.3.1/PackingListsDisagreeOnAsset"
            ]
        );
    }

    /// A `supplemental/assetmap/…` mutation edits the version file's
    /// Asset Map, an `assetmap/…` one the original's; the other Asset
    /// Map keeps its Creator.
    #[test]
    fn asset_map_mutations_land_in_their_package() {
        let asset_map = |extra: &str, dir: &str| {
            let r = Recipe::from_toml(&format!("{APP2E_2020}{extra}")).unwrap();
            let files = Imp::from_recipe(&r).unwrap().write_to_memory();
            files
                .into_iter()
                .find(|(n, _)| *n == format!("{dir}/ASSETMAP.xml"))
                .map(|(_, b)| String::from_utf8(b).unwrap())
                .unwrap()
        };
        let mutation = |target: &str| {
            format!("\n[[mutation]]\ntarget = \"{target}\"\nvalue = \"text:mutated-creator\"\n")
        };
        for (target, edited, kept) in [
            ("supplemental/assetmap/Creator", "vf", "ov"),
            ("assetmap/Creator", "ov", "vf"),
        ] {
            let m = mutation(target);
            assert!(
                asset_map(&m, edited).contains("<Creator>mutated-creator</Creator>"),
                "{target}"
            );
            let other = asset_map(&m, kept);
            assert!(
                other.contains("<Creator>imferno-builder</Creator>"),
                "{target}"
            );
            assert!(!other.contains("mutated-creator"), "{target}");
        }
    }

    /// A copy is the version file's own asset under the original's Id: in
    /// its Packing List and Asset Map, of the same size as the original's
    /// file and with other bytes, so the two Packing Lists give the Id
    /// different Hashes.
    #[test]
    fn a_copy_has_the_id_and_size_of_the_original_and_other_bytes() {
        let r = Recipe::from_toml(PACKING_LISTS_DISAGREE_ON_ASSET_2020).unwrap();
        let files = Imp::from_recipe(&r).unwrap().write_to_memory();
        let picture = |dir: &str| {
            files
                .iter()
                .find(|(n, _)| n.starts_with(&format!("{dir}/picture_")))
                .unwrap()
        };
        let (ov_name, ov) = picture("ov");
        let (vf_name, vf) = picture("vf");
        assert_eq!(
            ov_name.trim_start_matches("ov/"),
            vf_name.trim_start_matches("vf/")
        );
        assert_eq!(ov.len(), vf.len());
        assert_ne!(ov, vf);
        let text_of = |prefix: &str| {
            files
                .iter()
                .find(|(n, _)| n.starts_with(prefix))
                .map(|(_, b)| String::from_utf8(b.clone()).unwrap())
                .unwrap()
        };
        let file = vf_name.trim_start_matches("vf/");
        assert!(text_of("vf/PKL_").contains(file));
        assert!(text_of("vf/ASSETMAP.xml").contains(file));
    }

    /// The version file's Packing List lists the original's picture only
    /// when the recipe says so; its Asset Map never maps it.
    #[test]
    fn listed_track_files_are_in_the_packing_list_only() {
        for (text, listed) in [
            (APP2E_2020, false),
            (APP2_2013, false),
            (PACKING_LISTS_DISAGREE_ON_ASSET, true),
        ] {
            let r = Recipe::from_toml(text).unwrap();
            let files = Imp::from_recipe(&r).unwrap().write_to_memory();
            let text_of = |prefix: &str| {
                files
                    .iter()
                    .find(|(n, _)| n.starts_with(prefix))
                    .map(|(_, b)| String::from_utf8(b.clone()).unwrap())
                    .unwrap()
            };
            let picture = files
                .iter()
                .find(|(n, _)| n.starts_with("ov/picture_"))
                .map(|(n, _)| n.trim_start_matches("ov/").to_string())
                .unwrap();
            assert_eq!(text_of("vf/PKL_").contains(&picture), listed);
            assert!(!text_of("vf/ASSETMAP.xml").contains(&picture));
            assert!(text_of("ov/PKL_").contains(&picture));
        }
    }
}
