//! Hostile packages: a valid package with one part made to hurt a
//! validator — a KLV length past the end of the file or of 2^63-1, a
//! partition chain that loops, a CPL of 100 000 Segments, XML nested
//! 10 000 deep, an entity expansion bomb, Asset Map paths that climb out
//! of the package, a 0-byte or a 4 GiB asset, volumes of a multi-volume
//! package that contradict each other.
//!
//! A validator given one of these should finish quickly, within bounded
//! memory, without panicking, and report an error or say that it could
//! not validate everything: never a clean pass. The robustness test of
//! `corpus-tests` checks that for every case. Heavy cases (large files,
//! long runs in a debug build) are marked [`HostileCase::heavy`].

use std::io;
use std::path::Path;

use uuid::Uuid;

use crate::edit::{Consistency, Edit, ItemKind, KlvFile, PartitionField};
use crate::imp::Documents;
use crate::xml_edit::{self, Doc, XmlEdit, XmlOp};
use crate::{derived_uuid, Imp, Recipe};

/// One hostile package.
#[derive(Clone, Copy)]
pub struct HostileCase {
    pub name: &'static str,
    /// What is hostile about it.
    pub what: &'static str,
    /// Large or slow: run on demand (nightly), not on every test run.
    pub heavy: bool,
    /// A valid package, hostile only by its size: a clean pass is right.
    pub valid: bool,
    write: fn(&Path) -> io::Result<()>,
}

impl HostileCase {
    /// Write the package into `dir`.
    pub fn write(&self, dir: &Path) -> io::Result<()> {
        (self.write)(dir)
    }
}

impl std::fmt::Debug for HostileCase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.name, self.what)
    }
}

/// The valid package every case starts from.
pub fn base() -> Imp {
    Imp::from_recipe(&Recipe::preset("app2e2020-base", 5).expect("preset")).expect("builds")
}

/// The base package with its picture Track File (and nothing else)
/// changed by `f`; the Packing List follows the new bytes.
fn with_picture(dir: &Path, f: impl FnOnce(&mut KlvFile)) -> io::Result<()> {
    base().write_to_dir_with(dir, |docs| {
        let mut k = KlvFile::parse(&docs.track_files[0].1).expect("builder output parses");
        f(&mut k);
        docs.track_files[0].1 = k.write(Consistency::Recompute);
    })?;
    Ok(())
}

fn with_picture_bytes(dir: &Path, bytes: Vec<u8>) -> io::Result<()> {
    base().write_to_dir_with(dir, |docs| docs.track_files[0].1 = bytes)?;
    Ok(())
}

/// The base package with the first CPL changed by `f`.
fn with_cpl(dir: &Path, f: impl FnOnce(&str) -> String) -> io::Result<()> {
    base().write_to_dir_with(dir, |docs| docs.cpls[0].1 = f(&docs.cpls[0].1))?;
    Ok(())
}

fn with_docs(dir: &Path, imp: Imp, f: impl FnOnce(&mut Documents)) -> io::Result<()> {
    imp.write_to_dir_with(dir, f)?;
    Ok(())
}

/// The base package with `edits` of its Packing List and Asset Map.
fn with_xml_edits(dir: &Path, edits: Vec<XmlEdit>) -> io::Result<()> {
    let mut imp = base();
    imp.xml_edits = edits;
    imp.write_to_dir(dir)?;
    Ok(())
}

fn edit(doc: Doc, element: &str, occurrence: usize, op: XmlOp) -> XmlEdit {
    XmlEdit {
        doc,
        element: element.into(),
        occurrence,
        op,
    }
}

fn first(k: &KlvFile, kind: ItemKind) -> usize {
    k.find(kind).expect("item of that kind")
}

fn essence(k: &KlvFile) -> usize {
    first(k, ItemKind::Other)
}

// ─── MXF ────────────────────────────────────────────────────────────────────

fn mxf_length_beyond_eof(dir: &Path) -> io::Result<()> {
    with_picture(dir, |k| {
        let set = first(k, ItemKind::HeaderSet);
        let past = k.len() * 4;
        k.edit(Edit::DeclaredLength(set, past));
    })
}

fn mxf_length_max_header(dir: &Path) -> io::Result<()> {
    with_picture(dir, |k| {
        let primer = first(k, ItemKind::Primer);
        k.edit(Edit::DeclaredLength(primer, (1 << 63) - 1));
    })
}

fn mxf_length_max_essence(dir: &Path) -> io::Result<()> {
    with_picture(dir, |k| {
        let e = essence(k);
        k.edit(Edit::DeclaredLength(e, (1 << 63) - 1));
    })
}

fn mxf_length_max_index(dir: &Path) -> io::Result<()> {
    with_picture(dir, |k| {
        let i = first(k, ItemKind::IndexSegment);
        k.edit(Edit::DeclaredLength(i, u64::MAX));
    })
}

fn mxf_truncated_in_header(dir: &Path) -> io::Result<()> {
    with_picture(dir, |k| {
        let set = first(k, ItemKind::HeaderSet);
        k.edit(Edit::TruncateInItem(set));
    })
}

fn mxf_truncated_in_essence(dir: &Path) -> io::Result<()> {
    with_picture(dir, |k| {
        let e = essence(k);
        k.edit(Edit::TruncateInItem(e));
    })
}

fn mxf_truncated_in_key(dir: &Path) -> io::Result<()> {
    with_picture(dir, |k| {
        let at = k.run_in.len() as u64 + k.offset(first(k, ItemKind::Primer)) + 7;
        k.edit(Edit::Truncate(at));
    })
}

fn mxf_partition_self_loop(dir: &Path) -> io::Result<()> {
    with_picture(dir, |k| {
        let parts = k.partitions();
        let last = parts.len() - 1;
        let this = k.offset(parts[last]);
        k.edit(Edit::PartitionField {
            partition: last,
            field: PartitionField::Previous,
            value: this,
        });
    })
}

fn mxf_partition_cycle(dir: &Path) -> io::Result<()> {
    with_picture(dir, |k| {
        let parts = k.partitions();
        let last = parts.len() - 1;
        let (body, footer) = (k.offset(parts[1]), k.offset(parts[last]));
        k.edit(Edit::PartitionField {
            partition: 1,
            field: PartitionField::Previous,
            value: footer,
        });
        k.edit(Edit::PartitionField {
            partition: last,
            field: PartitionField::Previous,
            value: body,
        });
        // The header names the body partition as the footer, the footer
        // names itself.
        k.edit(Edit::PartitionField {
            partition: 0,
            field: PartitionField::Footer,
            value: body,
        });
    })
}

fn mxf_footer_beyond_eof(dir: &Path) -> io::Result<()> {
    with_picture(dir, |k| {
        for p in 0..k.partitions().len() {
            k.edit(Edit::PartitionField {
                partition: p,
                field: PartitionField::Footer,
                value: u64::MAX - 15,
            });
        }
    })
}

fn mxf_byte_counts_huge(dir: &Path) -> io::Result<()> {
    with_picture(dir, |k| {
        for p in 0..k.partitions().len() {
            for field in [
                PartitionField::HeaderByteCount,
                PartitionField::IndexByteCount,
            ] {
                k.edit(Edit::PartitionField {
                    partition: p,
                    field,
                    value: u64::MAX,
                });
            }
        }
    })
}

fn mxf_rip_to_nowhere(dir: &Path) -> io::Result<()> {
    with_picture(dir, |k| {
        for (entry, offset) in [(0, u64::MAX), (1, 1 << 40), (2, 7)] {
            k.edit(Edit::RipOffset { entry, offset });
        }
    })
}

fn mxf_rip_length_lies(dir: &Path) -> io::Result<()> {
    // The overall length at the end of the RIP points before the file.
    with_picture(dir, |k| {
        let rip = first(k, ItemKind::RandomIndexPack);
        let n = k.items[rip].value.len();
        let mut v = k.items[rip].value.clone();
        v[n - 4..].copy_from_slice(&u32::MAX.to_be_bytes());
        k.edit(Edit::SetValue(rip, v));
    })
}

fn mxf_duplicate_sets(dir: &Path) -> io::Result<()> {
    with_picture(dir, |k| {
        let sets = k.find_all(ItemKind::HeaderSet);
        // Every header set twice, in the header partition.
        for i in sets.iter().rev() {
            k.edit(Edit::Duplicate(*i));
        }
    })
}

fn mxf_remove_sets(dir: &Path) -> io::Result<()> {
    with_picture(dir, |k| {
        // Every set of the header partition but the Preface.
        let footer = *k.partitions().last().expect("partitions");
        let sets: Vec<usize> = k
            .find_all(ItemKind::HeaderSet)
            .into_iter()
            .filter(|i| *i < footer)
            .skip(1)
            .collect();
        for i in sets.iter().rev() {
            k.edit(Edit::Remove(*i));
        }
    })
}

fn mxf_wrong_keys(dir: &Path) -> io::Result<()> {
    with_picture(dir, |k| {
        let primer = first(k, ItemKind::Primer);
        let set = first(k, ItemKind::HeaderSet);
        let mut key = k.items[set].key;
        key.0[13] = 0x7f;
        k.edit(Edit::SetKey(primer, crate::klv::Ul([0x06; 16])));
        k.edit(Edit::SetKey(set, key));
    })
}

fn mxf_zero_length_values(dir: &Path) -> io::Result<()> {
    with_picture(dir, |k| {
        let primer = first(k, ItemKind::Primer);
        let set = first(k, ItemKind::HeaderSet);
        let index = first(k, ItemKind::IndexSegment);
        let footer = *k.partitions().last().expect("partitions");
        for i in [primer, set, index, footer] {
            k.edit(Edit::SetValue(i, Vec::new()));
        }
    })
}

fn mxf_ber_long(dir: &Path) -> io::Result<()> {
    with_picture(dir, |k| {
        let set = first(k, ItemKind::HeaderSet);
        let e = essence(k);
        k.edit(Edit::LongBer(set, 10));
        k.edit(Edit::LongBer(e, 128));
    })
}

fn mxf_zero_bytes(dir: &Path) -> io::Result<()> {
    with_picture_bytes(dir, Vec::new())
}

fn mxf_not_mxf(dir: &Path) -> io::Result<()> {
    with_picture_bytes(
        dir,
        (0..4096u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
            .collect(),
    )
}

fn mxf_local_set_lies(dir: &Path) -> io::Result<()> {
    // A header set whose local items claim 65535 bytes each.
    with_picture(dir, |k| {
        let set = first(k, ItemKind::HeaderSet);
        let mut v = k.items[set].value.clone();
        if v.len() >= 4 {
            v[2] = 0xff;
            v[3] = 0xff;
        }
        k.edit(Edit::SetValue(set, v));
        // The Primer Pack claims 2^32-1 entries.
        let primer = first(k, ItemKind::Primer);
        let mut p = k.items[primer].value.clone();
        p[..4].copy_from_slice(&u32::MAX.to_be_bytes());
        k.edit(Edit::SetValue(primer, p));
    })
}

// ─── XML ────────────────────────────────────────────────────────────────────

/// The first CPL with its one Segment repeated `n` times, each with its
/// own Segment Id.
fn cpl_segments(dir: &Path, n: usize) -> io::Result<()> {
    with_cpl(dir, |cpl| {
        let start = cpl.find("    <Segment>").expect("a Segment");
        let end = cpl.find("    </Segment>\n").expect("a Segment end") + "    </Segment>\n".len();
        let seg = &cpl[start..end];
        let id_start = seg.find("<Id>").expect("Segment Id") + 4;
        let id_end = seg.find("</Id>").expect("Segment Id end");
        let mut out = String::with_capacity(cpl.len() + seg.len() * n);
        out.push_str(&cpl[..start]);
        for i in 0..n {
            out.push_str(&seg[..id_start]);
            out.push_str(&format!(
                "urn:uuid:{}",
                derived_uuid(i as u64, "hostile/segment")
            ));
            out.push_str(&seg[id_end..]);
        }
        out.push_str(&cpl[end..]);
        out
    })
}

/// The first Resource of the CPL repeated `n` times in its ResourceList,
/// every copy with the same Id and its own Annotation (so the copies are
/// not identical, which ST 2067-3:2020 would allow): a finding per copy,
/// each of which must be located in the CPL without a scan of the whole
/// document.
fn cpl_duplicate_resources(dir: &Path, n: usize) -> io::Result<()> {
    with_cpl(dir, |cpl| {
        let start = cpl.find("<Resource ").or_else(|| cpl.find("<Resource>"));
        let start = start.expect("a Resource");
        let start = cpl[..start].rfind('\n').map_or(start, |i| i + 1);
        let end = cpl[start..].find("</Resource>").expect("a Resource end") + start;
        let end = end + "</Resource>".len();
        let end = cpl[end..].find('\n').map_or(end, |i| end + i + 1);
        let mut out = String::with_capacity(cpl.len() + (end - start) * n);
        out.push_str(&cpl[..end]);
        let res = &cpl[start..end];
        let id_end = res.find("</Id>").expect("Resource Id") + "</Id>".len();
        for i in 1..n {
            out.push_str(&res[..id_end]);
            out.push_str(&format!("<Annotation>copy {i}</Annotation>"));
            out.push_str(&res[id_end..]);
        }
        out.push_str(&cpl[end..]);
        out
    })
}

fn cpl_32k_duplicate_resources(dir: &Path) -> io::Result<()> {
    cpl_duplicate_resources(dir, 32_000)
}

fn cpl_10k_segments(dir: &Path) -> io::Result<()> {
    cpl_segments(dir, 10_000)
}

fn cpl_100k_segments(dir: &Path) -> io::Result<()> {
    cpl_segments(dir, 100_000)
}

/// Elements nested `depth` deep inside the CPL ExtensionProperties.
fn cpl_deep(dir: &Path, depth: usize) -> io::Result<()> {
    with_cpl(dir, |cpl| {
        let nest = format!(
            "<x:d xmlns:x=\"urn:example:deep\">{}{}</x:d>",
            "<x:d>".repeat(depth - 1),
            "</x:d>".repeat(depth - 1)
        );
        xml_edit::apply(
            cpl,
            "ApplicationIdentification",
            0,
            &XmlOp::InsertAfter(nest),
        )
        .expect("ApplicationIdentification")
    })
}

fn cpl_deep_10k(dir: &Path) -> io::Result<()> {
    cpl_deep(dir, 10_000)
}

fn cpl_deep_1m(dir: &Path) -> io::Result<()> {
    cpl_deep(dir, 1_000_000)
}

fn assetmap_deep_10k(dir: &Path) -> io::Result<()> {
    let nest = format!(
        "<x:d xmlns:x=\"urn:example:deep\">{}{}</x:d>",
        "<x:d>".repeat(9_999),
        "</x:d>".repeat(9_999)
    );
    with_xml_edits(
        dir,
        vec![edit(
            Doc::AssetMap,
            "AssetList",
            0,
            XmlOp::InsertBefore(nest),
        )],
    )
}

fn cpl_huge_text(dir: &Path, bytes: usize) -> io::Result<()> {
    with_cpl(dir, |cpl| {
        let big = "A".repeat(bytes);
        let x = xml_edit::apply(cpl, "ContentTitle", 0, &XmlOp::Text(big.clone()))
            .expect("ContentTitle");
        x.replacen(
            "<ContentTitle>",
            &format!("<ContentTitle xml:lang=\"en\" big=\"{big}\">"),
            1,
        )
    })
}

fn cpl_1m_text_and_attribute(dir: &Path) -> io::Result<()> {
    cpl_huge_text(dir, 1 << 20)
}

fn cpl_128m_text_and_attribute(dir: &Path) -> io::Result<()> {
    cpl_huge_text(dir, 128 << 20)
}

fn many_attributes(dir: &Path) -> io::Result<()> {
    with_cpl(dir, |cpl| {
        let attrs: String = (0..100_000).map(|i| format!(" a{i}=\"{i}\"")).collect();
        cpl.replacen("<ContentTitle>", &format!("<ContentTitle{attrs}>"), 1)
    })
}

/// The Asset Map Path of the picture Track File set to `path`.
fn assetmap_path(dir: &Path, path: String) -> io::Result<()> {
    with_xml_edits(dir, vec![edit(Doc::AssetMap, "Path", 0, XmlOp::Text(path))])
}

fn path_dotdot(dir: &Path) -> io::Result<()> {
    // Out of the package and back in: the file exists.
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let file = base().track_files[0].file_name.clone();
    assetmap_path(dir, format!("../{name}/{file}"))
}

fn path_dotdot_deep(dir: &Path) -> io::Result<()> {
    assetmap_path(dir, format!("{}etc/passwd", "../".repeat(64)))
}

fn path_absolute(dir: &Path) -> io::Result<()> {
    // The absolute path of the real file.
    let file = base().track_files[0].file_name.clone();
    std::fs::create_dir_all(dir)?;
    let abs = dir.canonicalize()?.join(file);
    assetmap_path(dir, abs.to_string_lossy().to_string())
}

fn path_nul(dir: &Path) -> io::Result<()> {
    let file = base().track_files[0].file_name.clone();
    with_xml_edits(
        dir,
        vec![
            edit(
                Doc::AssetMap,
                "Path",
                0,
                XmlOp::Text(format!("{file}\0.txt")),
            ),
            edit(
                Doc::AssetMap,
                "Path",
                1,
                XmlOp::Text("audio&#0;.mxf".into()),
            ),
        ],
    )
}

fn path_long(dir: &Path) -> io::Result<()> {
    assetmap_path(dir, format!("{}.mxf", "a".repeat(100_000)))
}

fn path_many_segments(dir: &Path) -> io::Result<()> {
    assetmap_path(dir, format!("{}x.mxf", "d/".repeat(20_000)))
}

fn duplicate_ids(dir: &Path) -> io::Result<()> {
    // Two Asset Map assets and two Packing List assets of one Id.
    let imp = base();
    let picture = imp.track_files[0].id;
    let mut imp = imp;
    imp.xml_edits = vec![
        edit(
            Doc::AssetMap,
            "Id",
            2,
            XmlOp::Text(format!("urn:uuid:{picture}")),
        ),
        edit(
            Doc::Pkl,
            "Id",
            2,
            XmlOp::Text(format!("urn:uuid:{picture}")),
        ),
    ];
    imp.write_to_dir(dir)?;
    Ok(())
}

fn pkl_lists_itself(dir: &Path) -> io::Result<()> {
    // The Packing List's own Id as one of its assets, with the Asset Map
    // pointing that Id at the Packing List file.
    let imp = base();
    let written = imp.write_to_dir(dir)?;
    let pkl_name = format!("PKL_{}.xml", written.pkl_id);
    let mut imp = base();
    let id = format!("urn:uuid:{}", written.pkl_id);
    imp.xml_edits = vec![edit(
        Doc::Pkl,
        "Asset",
        0,
        XmlOp::InsertBefore(format!(
            "<Asset><Id>{id}</Id><Hash>AAAAAAAAAAAAAAAAAAAAAAAAAAA=</Hash><Size>1</Size><Type>text/xml</Type><OriginalFileName>{pkl_name}</OriginalFileName><HashAlgorithm Algorithm=\"http://www.w3.org/2000/09/xmldsig#sha1\"/></Asset>\n    "
        )),
    )];
    std::fs::remove_dir_all(dir)?;
    imp.write_to_dir(dir)?;
    Ok(())
}

const OPL_NS: &str = "http://www.smpte-ra.org/schemas/2067-100/2014";

fn opl(id: Uuid, cpl: Uuid) -> Vec<u8> {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<OutputProfileList xmlns=\"{OPL_NS}\">\n  <Id>urn:uuid:{id}</Id>\n  <IssueDate>2020-01-01T00:00:00+00:00</IssueDate>\n  <CompositionPlaylistId>urn:uuid:{cpl}</CompositionPlaylistId>\n  <AliasList/>\n  <MacroList/>\n</OutputProfileList>\n"
    )
    .into_bytes()
}

fn asset_loops(dir: &Path) -> io::Result<()> {
    // OPL A plays OPL B, OPL B plays OPL A; OPL C plays itself; the CPL's
    // first resource plays the CPL itself and the second OPL A.
    let imp = base();
    let cpl = imp.cpl_id();
    let (a, b, c) = (
        derived_uuid(1, "hostile/opl-a"),
        derived_uuid(1, "hostile/opl-b"),
        derived_uuid(1, "hostile/opl-c"),
    );
    with_docs(dir, imp, |docs| {
        let x = &docs.cpls[0].1;
        let x = xml_edit::apply(x, "TrackFileId", 0, &XmlOp::Text(format!("urn:uuid:{cpl}")))
            .expect("TrackFileId");
        let x = xml_edit::apply(&x, "TrackFileId", 1, &XmlOp::Text(format!("urn:uuid:{a}")))
            .expect("TrackFileId");
        docs.cpls[0].1 = x;
        for (id, plays) in [(a, b), (b, a), (c, c)] {
            docs.other_assets.push((
                id,
                format!("OPL_{id}.xml"),
                opl(id, plays),
                "text/xml".into(),
            ));
        }
        // And an OPL that plays the CPL, which plays it back.
        let d = derived_uuid(1, "hostile/opl-d");
        docs.other_assets
            .push((d, format!("OPL_{d}.xml"), opl(d, cpl), "text/xml".into()));
    })
}

const LAUGHS: &str = "<!DOCTYPE lolz [\n<!ENTITY lol \"lol\">\n<!ENTITY lol1 \"&lol;&lol;&lol;&lol;&lol;&lol;&lol;&lol;&lol;&lol;\">\n<!ENTITY lol2 \"&lol1;&lol1;&lol1;&lol1;&lol1;&lol1;&lol1;&lol1;&lol1;&lol1;\">\n<!ENTITY lol3 \"&lol2;&lol2;&lol2;&lol2;&lol2;&lol2;&lol2;&lol2;&lol2;&lol2;\">\n<!ENTITY lol4 \"&lol3;&lol3;&lol3;&lol3;&lol3;&lol3;&lol3;&lol3;&lol3;&lol3;\">\n<!ENTITY lol5 \"&lol4;&lol4;&lol4;&lol4;&lol4;&lol4;&lol4;&lol4;&lol4;&lol4;\">\n<!ENTITY lol6 \"&lol5;&lol5;&lol5;&lol5;&lol5;&lol5;&lol5;&lol5;&lol5;&lol5;\">\n<!ENTITY lol7 \"&lol6;&lol6;&lol6;&lol6;&lol6;&lol6;&lol6;&lol6;&lol6;&lol6;\">\n<!ENTITY lol8 \"&lol7;&lol7;&lol7;&lol7;&lol7;&lol7;&lol7;&lol7;&lol7;&lol7;\">\n<!ENTITY lol9 \"&lol8;&lol8;&lol8;&lol8;&lol8;&lol8;&lol8;&lol8;&lol8;&lol8;\">\n]>\n";

/// The billion-laughs entity bomb in a document: `root` is its root
/// element, `element` the one whose text becomes `&lol9;`.
fn laughs(xml: &str, root: &str, element: &str) -> String {
    let x = xml_edit::apply(xml, element, 0, &XmlOp::Text("&lol9;".into())).expect(element);
    xml_edit::apply(&x, root, 0, &XmlOp::InsertBefore(LAUGHS.into())).expect(root)
}

fn billion_laughs_cpl(dir: &Path) -> io::Result<()> {
    with_cpl(dir, |cpl| {
        laughs(cpl, "CompositionPlaylist", "ContentTitle")
    })
}

fn billion_laughs_assetmap(dir: &Path) -> io::Result<()> {
    with_xml_edits(
        dir,
        vec![
            edit(
                Doc::AssetMap,
                "AnnotationText",
                0,
                XmlOp::Text("&lol9;".into()),
            ),
            edit(
                Doc::AssetMap,
                "AssetMap",
                0,
                XmlOp::InsertBefore(LAUGHS.into()),
            ),
            edit(Doc::Pkl, "AnnotationText", 0, XmlOp::Text("&lol9;".into())),
            edit(
                Doc::Pkl,
                "PackingList",
                0,
                XmlOp::InsertBefore(LAUGHS.into()),
            ),
        ],
    )
}

fn external_entity(dir: &Path) -> io::Result<()> {
    with_cpl(dir, |cpl| {
        let x = xml_edit::apply(cpl, "ContentTitle", 0, &XmlOp::Text("&xxe;".into()))
            .expect("ContentTitle");
        xml_edit::apply(
            &x,
            "CompositionPlaylist",
            0,
            &XmlOp::InsertBefore(
                "<!DOCTYPE x [<!ENTITY xxe SYSTEM \"file:///etc/passwd\">]>\n".into(),
            ),
        )
        .expect("root")
    })
}

fn zero_byte_asset(dir: &Path) -> io::Result<()> {
    // The audio Track File is empty; the Packing List says so.
    base().write_to_dir_with(dir, |docs| docs.track_files[1].1.clear())?;
    Ok(())
}

fn declared_4gib(dir: &Path) -> io::Result<()> {
    // Packing List and Asset Map say the picture Track File is 4 GiB; it
    // is a few KiB.
    let n = (4u64 << 30).to_string();
    with_xml_edits(
        dir,
        vec![
            edit(Doc::Pkl, "Size", 0, XmlOp::Text(n.clone())),
            edit(Doc::AssetMap, "Length", 0, XmlOp::Text(n)),
        ],
    )
}

fn sparse_4gib(dir: &Path) -> io::Result<()> {
    // The picture Track File really is 4 GiB: its bytes and then a hole
    // (sparse: no disk space is used). The Packing List gives the size.
    let imp = base();
    let len = imp.track_files[0].bytes().len() as u64 + (4u64 << 30);
    let n = len.to_string();
    let mut imp = imp;
    imp.xml_edits = vec![
        edit(Doc::Pkl, "Size", 0, XmlOp::Text(n.clone())),
        edit(Doc::AssetMap, "Length", 0, XmlOp::Text(n)),
    ];
    imp.write_to_dir(dir)?;
    let f = std::fs::OpenOptions::new()
        .write(true)
        .open(dir.join(&imp.track_files[0].file_name))?;
    f.set_len(len)?;
    Ok(())
}

/// The most sets a strong reference array of a local set can hold: its
/// length is two bytes (ST 377-1 §9.6), 8 of them the array header.
const MAX_REFS: usize = (u16::MAX as usize - 8) / 16;

/// An audio Track File with as many AudioChannelLabelSubDescriptors as its
/// SubDescriptors array can hold (4 000), and a CPL whose EssenceDescriptor
/// for it has 20 000: the Track File's, those of the first channel renamed,
/// and 16 000 more. The comparison of the two (ST 2067-2 §6.8) must not
/// take each CPL set against each set of the file.
fn descriptor_20k_sub_descriptors(dir: &Path) -> io::Result<()> {
    use crate::klv::val;
    use crate::register::register;
    use crate::EssenceKind;
    const IN_FILE: usize = 4_000;
    const IN_CPL: usize = 20_000;
    let mut imp = base();
    let reg = register();
    let e = |s: &str| reg.element(s);
    let tf = imp
        .track_files
        .iter_mut()
        .find(|t| matches!(t.kind, EssenceKind::Audio))
        .expect("an audio Track File");
    let m = &mut tf.model;
    let first = m
        .sets("AudioChannelLabelSubDescriptor")
        .next()
        .expect("a channel label")
        .clone();
    let wave = m.set_mut("WAVEPCMDescriptor").expect("a WAVEPCMDescriptor");
    let old = wave.get(&e("SubDescriptors")).expect("SubDescriptors");
    let mut ids: Vec<Uuid> = old[8..]
        .chunks(16)
        .map(|c| Uuid::from_slice(c).expect("16 bytes"))
        .collect();
    let mut sets = Vec::new();
    for i in 0..IN_FILE.min(MAX_REFS - ids.len()) {
        let id = derived_uuid(i as u64, "hostile/label");
        let mut s = first.clone();
        s.set(e("InstanceID"), val::uuid(id));
        s.set(
            e("MCALinkID"),
            val::uuid(derived_uuid(i as u64, "hostile/label-link")),
        );
        ids.push(id);
        sets.push(s);
    }
    wave.set(e("SubDescriptors"), val::uuid_batch(&ids));
    m.header_metadata.extend(sets);
    imp.write_to_dir_with(dir, |docs| {
        let cpl = &mut docs.cpls[0].1;
        // The first channel's tag name, in the CPL only.
        let name = "MCATagName xmlns:ns2=\"http://www.smpte-ra.org/reg/335/2012\">";
        *cpl = cpl.replace(&format!("{name}Left<"), &format!("{name}Links<"));
        let open = "<ns1:AudioChannelLabelSubDescriptor ";
        let close = "</ns1:AudioChannelLabelSubDescriptor>";
        let start = cpl.find(open).expect("a channel label in the CPL");
        let end = cpl[start..].find(close).expect("its end") + start + close.len();
        let label = cpl[start..end].to_string();
        let link = |s: &str| {
            let at = s.find("MCALinkID").expect("an MCALinkID");
            let at = at + s[at..].find("urn:uuid:").expect("a UUID") + 9;
            (at, at + 36)
        };
        let (a, b) = link(&label);
        let mut more = String::new();
        for i in 0..IN_CPL - IN_FILE {
            more.push_str(&label[..a]);
            more.push_str(&derived_uuid(i as u64, "hostile/cpl-label-link").to_string());
            more.push_str(&label[b..]);
        }
        cpl.insert_str(end, &more);
    })?;
    Ok(())
}

// ─── Volumes ────────────────────────────────────────────────────────────────

/// The package of volume case `text` (`crate::volume_cases`): `vol1/` and
/// `vol2/` in `dir`.
fn two_volumes(dir: &Path, text: &str) -> io::Result<()> {
    Imp::from_recipe(&Recipe::from_toml(text).expect("volume case parses"))
        .expect("builds")
        .write_to_dir(dir)?;
    Ok(())
}

/// The App #2 2013 package on two volumes: the picture split over both,
/// the audio on volume 2.
fn two_volumes_2013(dir: &Path) -> io::Result<()> {
    two_volumes(dir, crate::volume_cases::APP2_2013)
}

/// A Volume Index of `index`.
fn volindex(index: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<VolumeIndex xmlns=\"http://www.smpte-ra.org/schemas/429-9/2007/AM\">\n  <Index>{index}</Index>\n</VolumeIndex>\n"
    )
}

/// The Asset Map of every volume in `dir` changed the same way by `f`.
fn edit_asset_maps(dir: &Path, f: impl Fn(&str) -> String) -> io::Result<()> {
    for v in ["vol1", "vol2"] {
        let path = dir.join(v).join("ASSETMAP.xml");
        let text = std::fs::read_to_string(&path)?;
        std::fs::write(&path, f(&text))?;
    }
    Ok(())
}

/// `xml` with the text of `element` in the Chunk whose Path ends in
/// `path_end` replaced by `value`.
fn chunk_value(xml: &str, path_end: &str, element: &str, value: &str) -> String {
    let at = xml
        .find(&format!("{path_end}</Path>"))
        .expect("the chunk is in the Asset Map");
    let open = format!("<{element}>");
    let start = at + xml[at..].find(&open).expect("the chunk has the element") + open.len();
    let end = start + xml[start..].find('<').expect("the element ends");
    format!("{}{value}{}", &xml[..start], &xml[end..])
}

fn volumes_index_conflict(dir: &Path) -> io::Result<()> {
    two_volumes_2013(dir)?;
    std::fs::write(dir.join("vol2/VOLINDEX.xml"), volindex("1"))
}

fn volumes_index_contested(dir: &Path) -> io::Result<()> {
    two_volumes_2013(dir)?;
    std::fs::create_dir_all(dir.join("vol3"))?;
    for e in std::fs::read_dir(dir.join("vol2"))? {
        let e = e?;
        std::fs::copy(e.path(), dir.join("vol3").join(e.file_name()))?;
    }
    Ok(())
}

/// The picture's ChunkList replaced by `n` chunks of one byte each,
/// alternately on volume 1 and 2, each of a file that is not there.
fn volumes_many_chunks(dir: &Path, n: u64) -> io::Result<()> {
    two_volumes_2013(dir)?;
    edit_asset_maps(dir, |x| {
        let at = x.find(".mxf.aa</Path>").expect("the picture's first chunk");
        let start = x[..at].rfind("<ChunkList>").expect("its ChunkList") + "<ChunkList>".len();
        let end = at + x[at..].find("</ChunkList>").expect("its end");
        let mut chunks = String::with_capacity(n as usize * 100);
        for k in 0..n {
            chunks.push_str(&format!(
                "<Chunk><Path>c{k}.bin</Path><VolumeIndex>{}</VolumeIndex><Offset>{k}</Offset><Length>1</Length></Chunk>",
                1 + k % 2
            ));
        }
        format!("{}{chunks}{}", &x[..start], &x[end..])
    })
}

fn volumes_5k_chunks(dir: &Path) -> io::Result<()> {
    volumes_many_chunks(dir, 5_000)
}

fn volumes_100k_chunks(dir: &Path) -> io::Result<()> {
    volumes_many_chunks(dir, 100_000)
}

fn volumes_index_outside(dir: &Path) -> io::Result<()> {
    two_volumes_2013(dir)?;
    std::fs::write(dir.join("vol2/VOLINDEX.xml"), volindex("3"))
}

fn volumes_index_missing(dir: &Path) -> io::Result<()> {
    two_volumes_2013(dir)?;
    std::fs::remove_file(dir.join("vol2/VOLINDEX.xml"))
}

fn volumes_assetmap_differs(dir: &Path) -> io::Result<()> {
    two_volumes_2013(dir)?;
    let path = dir.join("vol2/ASSETMAP.xml");
    let text = std::fs::read_to_string(&path)?;
    std::fs::write(
        &path,
        text.replacen("<AnnotationText>", "<AnnotationText>another ", 1),
    )
}

fn volumes_chunk_volume_outside(dir: &Path) -> io::Result<()> {
    two_volumes_2013(dir)?;
    edit_asset_maps(dir, |x| chunk_value(x, ".mxf.ab", "VolumeIndex", "7"))
}

fn volumes_chunk_offset_huge(dir: &Path) -> io::Result<()> {
    two_volumes_2013(dir)?;
    edit_asset_maps(dir, |x| {
        chunk_value(x, ".mxf.ab", "Offset", "9223372036854775807")
    })
}

fn volumes_chunks_overlap(dir: &Path) -> io::Result<()> {
    two_volumes_2013(dir)?;
    edit_asset_maps(dir, |x| chunk_value(x, ".mxf.ab", "Offset", "100"))
}

fn volumes_chunk_length_beyond(dir: &Path) -> io::Result<()> {
    two_volumes_2013(dir)?;
    edit_asset_maps(dir, |x| chunk_value(x, ".mxf.ab", "Length", "1000000000"))
}

fn volumes_count_huge(dir: &Path) -> io::Result<()> {
    two_volumes(dir, crate::volume_cases::APP2E_2020)?;
    edit_asset_maps(dir, |x| {
        x.replacen(
            "<VolumeCount>2</VolumeCount>",
            "<VolumeCount>4294967295</VolumeCount>",
            1,
        )
    })
}

fn volumes_count_zero(dir: &Path) -> io::Result<()> {
    two_volumes(dir, crate::volume_cases::APP2E_2020)?;
    edit_asset_maps(dir, |x| {
        x.replacen(
            "<VolumeCount>2</VolumeCount>",
            "<VolumeCount>0</VolumeCount>",
            1,
        )
    })
}

fn volumes_many_folders(dir: &Path) -> io::Result<()> {
    two_volumes_2013(dir)?;
    let map = std::fs::read(dir.join("vol2/ASSETMAP.xml"))?;
    for n in 3..1000 {
        let v = dir.join(format!("vol{n}"));
        std::fs::create_dir_all(&v)?;
        std::fs::write(v.join("ASSETMAP.xml"), &map)?;
        std::fs::write(v.join("VOLINDEX.xml"), volindex(&n.to_string()))?;
    }
    Ok(())
}

const fn case(
    name: &'static str,
    what: &'static str,
    heavy: bool,
    write: fn(&Path) -> io::Result<()>,
) -> HostileCase {
    HostileCase {
        name,
        what,
        heavy,
        valid: false,
        write,
    }
}

/// A valid package, heavy by its size.
const fn stress(
    name: &'static str,
    what: &'static str,
    write: fn(&Path) -> io::Result<()>,
) -> HostileCase {
    HostileCase {
        name,
        what,
        heavy: true,
        valid: true,
        write,
    }
}

/// Every hostile case.
pub const CASES: &[HostileCase] = &[
    case(
        "mxf-length-beyond-eof",
        "a header set declares 4 times the file length",
        false,
        mxf_length_beyond_eof,
    ),
    case(
        "mxf-length-max-header",
        "the Primer Pack declares 2^63-1 bytes",
        false,
        mxf_length_max_header,
    ),
    case(
        "mxf-length-max-essence",
        "an essence element declares 2^63-1 bytes",
        false,
        mxf_length_max_essence,
    ),
    case(
        "mxf-length-max-index",
        "an index table segment declares 2^64-1 bytes",
        false,
        mxf_length_max_index,
    ),
    case(
        "mxf-truncated-in-header",
        "the file ends inside a header set",
        false,
        mxf_truncated_in_header,
    ),
    case(
        "mxf-truncated-in-essence",
        "the file ends inside an essence element",
        false,
        mxf_truncated_in_essence,
    ),
    case(
        "mxf-truncated-in-key",
        "the file ends inside the Primer Pack key",
        false,
        mxf_truncated_in_key,
    ),
    case(
        "mxf-partition-self-loop",
        "the footer's PreviousPartition is itself",
        false,
        mxf_partition_self_loop,
    ),
    case(
        "mxf-partition-cycle",
        "body and footer name each other as previous; the header names the body as footer",
        false,
        mxf_partition_cycle,
    ),
    case(
        "mxf-footer-beyond-eof",
        "every FooterPartition points past the end",
        false,
        mxf_footer_beyond_eof,
    ),
    case(
        "mxf-byte-counts-huge",
        "HeaderByteCount and IndexByteCount 2^64-1",
        false,
        mxf_byte_counts_huge,
    ),
    case(
        "mxf-rip-to-nowhere",
        "RIP offsets 2^64-1, 2^40 and 7",
        false,
        mxf_rip_to_nowhere,
    ),
    case(
        "mxf-rip-length-lies",
        "the RIP's overall length is 2^32-1",
        false,
        mxf_rip_length_lies,
    ),
    case(
        "mxf-duplicate-sets",
        "every header metadata set twice",
        false,
        mxf_duplicate_sets,
    ),
    case(
        "mxf-remove-sets",
        "every header set but the Preface removed",
        false,
        mxf_remove_sets,
    ),
    case(
        "mxf-wrong-keys",
        "the Primer Pack and the Preface under wrong keys",
        false,
        mxf_wrong_keys,
    ),
    case(
        "mxf-zero-length-values",
        "Primer Pack, a set, an index segment and the footer pack empty",
        false,
        mxf_zero_length_values,
    ),
    case(
        "mxf-ber-long",
        "BER lengths of 9 and 127 length bytes",
        false,
        mxf_ber_long,
    ),
    case(
        "mxf-local-set-lies",
        "local items of 65535 bytes, a Primer Pack of 2^32-1 entries",
        false,
        mxf_local_set_lies,
    ),
    case(
        "mxf-zero-bytes",
        "the picture Track File is empty",
        false,
        mxf_zero_bytes,
    ),
    case(
        "mxf-not-mxf",
        "the picture Track File is 4 KiB of noise",
        false,
        mxf_not_mxf,
    ),
    case(
        "cpl-32k-duplicate-resources",
        "one Resource repeated 32 000 times, every copy with the same Id",
        true,
        cpl_32k_duplicate_resources,
    ),
    stress(
        "cpl-10k-segments",
        "a CPL of 10 000 Segments",
        cpl_10k_segments,
    ),
    stress(
        "cpl-100k-segments",
        "a CPL of 100 000 Segments",
        cpl_100k_segments,
    ),
    case(
        "cpl-deep-10k",
        "elements nested 10 000 deep in the CPL",
        false,
        cpl_deep_10k,
    ),
    case(
        "cpl-deep-1m",
        "elements nested 1 000 000 deep in the CPL",
        true,
        cpl_deep_1m,
    ),
    case(
        "assetmap-deep-10k",
        "elements nested 10 000 deep in the Asset Map",
        false,
        assetmap_deep_10k,
    ),
    case(
        "cpl-huge-text",
        "a 1 MiB ContentTitle text and attribute",
        false,
        cpl_1m_text_and_attribute,
    ),
    case(
        "cpl-huge-text-128m",
        "a 128 MiB ContentTitle text and attribute",
        true,
        cpl_128m_text_and_attribute,
    ),
    case(
        "cpl-many-attributes",
        "100 000 attributes on one element",
        false,
        many_attributes,
    ),
    case(
        "path-dotdot",
        "an Asset Map path out of the package and back in",
        false,
        path_dotdot,
    ),
    case(
        "path-dotdot-deep",
        "an Asset Map path 64 levels up to /etc/passwd",
        false,
        path_dotdot_deep,
    ),
    case(
        "path-absolute",
        "an absolute Asset Map path to the real file",
        false,
        path_absolute,
    ),
    case(
        "path-nul",
        "Asset Map paths with a NUL byte and a NUL character reference",
        false,
        path_nul,
    ),
    case(
        "path-long",
        "an Asset Map path of 100 000 characters",
        false,
        path_long,
    ),
    case(
        "path-many-segments",
        "an Asset Map path of 20 000 directories",
        false,
        path_many_segments,
    ),
    case(
        "duplicate-ids",
        "two Asset Map and two Packing List assets of one Id",
        false,
        duplicate_ids,
    ),
    case(
        "pkl-lists-itself",
        "the Packing List lists itself as an asset",
        false,
        pkl_lists_itself,
    ),
    case(
        "asset-loops",
        "OPLs that play each other or themselves; a CPL that plays itself",
        false,
        asset_loops,
    ),
    case(
        "billion-laughs-cpl",
        "an entity expansion bomb in the CPL",
        false,
        billion_laughs_cpl,
    ),
    case(
        "billion-laughs-assetmap",
        "entity expansion bombs in the Asset Map and Packing List",
        false,
        billion_laughs_assetmap,
    ),
    case(
        "external-entity",
        "an external entity to /etc/passwd in the CPL",
        false,
        external_entity,
    ),
    case(
        "zero-byte-asset",
        "a 0-byte audio Track File",
        false,
        zero_byte_asset,
    ),
    case(
        "declared-4gib",
        "a few-KiB Track File declared as 4 GiB",
        false,
        declared_4gib,
    ),
    case(
        "sparse-4gib",
        "a 4 GiB sparse Track File",
        true,
        sparse_4gib,
    ),
    case(
        "descriptor-20k-sub-descriptors",
        "a CPL EssenceDescriptor of 20 000 sub-descriptors for a Track File of 4 000",
        true,
        descriptor_20k_sub_descriptors,
    ),
    case(
        "volumes-index-conflict",
        "two volume folders whose VOLINDEX.xml both give Index 1",
        false,
        volumes_index_conflict,
    ),
    case(
        "volumes-index-contested",
        "a third volume folder that also gives Index 2",
        false,
        volumes_index_contested,
    ),
    case(
        "volumes-5k-chunks",
        "the picture in 5 000 chunks across both volumes",
        false,
        volumes_5k_chunks,
    ),
    case(
        "volumes-100k-chunks",
        "the picture in 100 000 chunks across both volumes (a 15 MB Asset Map)",
        true,
        volumes_100k_chunks,
    ),
    case(
        "volumes-index-outside",
        "a VOLINDEX.xml Index of 3 in a package of 2 volumes",
        false,
        volumes_index_outside,
    ),
    case(
        "volumes-index-missing",
        "volume 2 without a VOLINDEX.xml",
        false,
        volumes_index_missing,
    ),
    case(
        "volumes-assetmap-differs",
        "volume 2 holds another Asset Map than volume 1",
        false,
        volumes_assetmap_differs,
    ),
    case(
        "volumes-chunk-volume-outside",
        "a chunk on volume 7 of a package of 2 volumes",
        false,
        volumes_chunk_volume_outside,
    ),
    case(
        "volumes-chunk-offset-huge",
        "the second chunk of the picture at Offset 2^63-1",
        false,
        volumes_chunk_offset_huge,
    ),
    case(
        "volumes-chunks-overlap",
        "the second chunk of the picture starts inside the first",
        false,
        volumes_chunks_overlap,
    ),
    case(
        "volumes-chunk-length-beyond",
        "the second chunk of the picture declares 1 GB, past the end of its file",
        false,
        volumes_chunk_length_beyond,
    ),
    case(
        "volumes-count-huge",
        "an Asset Map VolumeCount of 2^32-1 on two volumes",
        false,
        volumes_count_huge,
    ),
    case(
        "volumes-count-zero",
        "an Asset Map VolumeCount of 0 on two volumes",
        false,
        volumes_count_zero,
    ),
    case(
        "volumes-many-folders",
        "997 more volume folders of the package, Index 3 to 999",
        false,
        volumes_many_folders,
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique() {
        let mut seen = std::collections::BTreeSet::new();
        for c in CASES {
            assert!(seen.insert(c.name), "{} twice", c.name);
        }
    }

    #[test]
    fn light_cases_write() {
        for c in CASES.iter().filter(|c| !c.heavy) {
            let dir = std::env::temp_dir().join(format!(
                "imferno-builder-hostile-{}-{}",
                std::process::id(),
                c.name
            ));
            c.write(&dir).unwrap_or_else(|e| panic!("{c:?}: {e}"));
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }
}
