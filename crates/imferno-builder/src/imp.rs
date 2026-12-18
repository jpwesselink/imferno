//! An IMF package: Composition Playlist (ST 2067-3), Packing List (ST 429-8
//! or the ST 2067-2:2016 form), Asset Map and Volume Index (ST 429-9), and
//! any Output Profile Lists and Sidecar Composition Maps
//! ([`crate::opl_scm`]).
//!
//! The CPL EssenceDescriptor of each Track File is its File Descriptor
//! converted to RegXML from the written MXF, with the converter and
//! registers imferno reads Track Files with.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use base64::Engine;
use sha1::{Digest, Sha1};
use uuid::Uuid;

use crate::edition::App;
use crate::track_file::{EssenceKind, TrackFile};
use crate::xml_edit::{self, Doc};
use crate::{derived_uuid, Rate, Timestamp};

/// The documents of a package before the Packing List and Asset Map are
/// computed: a test may edit any of them, and the PKL hashes and sizes and
/// the Asset Map lengths then follow the edited bytes.
#[derive(Debug, Clone)]
pub struct Documents {
    /// File name and contents of each CPL.
    pub cpls: Vec<(String, String)>,
    /// File name and bytes of each Track File.
    pub track_files: Vec<(String, Vec<u8>)>,
    /// Further assets listed in the Packing List and Asset Map (an Output
    /// Profile List, a sidecar file): Id, file name, bytes, media type.
    pub other_assets: Vec<(Uuid, String, Vec<u8>, String)>,
}

/// A written package.
#[derive(Debug, Clone)]
pub struct WrittenImp {
    pub dir: PathBuf,
    /// The Id of the first CPL.
    pub cpl_id: Uuid,
    pub cpl_ids: Vec<Uuid>,
    pub pkl_id: Uuid,
    /// File name and size of every file written.
    pub files: Vec<(String, u64)>,
}

/// The files of a package, in memory.
#[derive(Debug, Clone)]
pub struct PackageFiles {
    /// File name and bytes, in write order.
    pub files: Vec<(String, Vec<u8>)>,
    pub cpl_ids: Vec<Uuid>,
    pub pkl_id: Uuid,
}

/// One CPL of a package: its Application and the Track Files (by role) it
/// plays, in one Segment. Several CPLs may share a Track File.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CplSpec {
    pub app: App,
    pub track_files: Vec<String>,
}

/// Builder of an IMF package: Track Files and one or more CPLs of one
/// Segment each.
#[derive(Debug, Clone)]
pub struct Imp {
    /// The Application of the default CPL (when `cpls` is empty).
    pub app: App,
    /// The Core Constraints edition of the Packing List; `None`: that of
    /// the first CPL.
    pub core: Option<crate::Core>,
    pub seed: u64,
    pub title: String,
    /// `None`: derived from the seed.
    pub issue_date: Option<Timestamp>,
    /// The case this package was built from: its name names the output
    /// directory, and name and recipe hash go, with the builder format,
    /// into the CPL Annotation.
    pub case: Option<crate::recipe::Case>,
    pub track_files: Vec<TrackFile>,
    /// The CPLs; empty: one CPL of `app` playing every Track File.
    pub cpls: Vec<CplSpec>,
    /// Write a Hash on each CPL Resource.
    pub resource_hashes: bool,
    /// A hash of the spec of each CPL (by index), added to the labels its
    /// identifiers are derived under, so that two packages of one seed
    /// whose CPLs differ get different CPL Ids: one Id never names two
    /// different documents. Empty or missing: the seed alone.
    pub cpl_salts: Vec<String>,
    /// The same for the Packing List and Asset Map, which list every file.
    pub package_salt: Option<String>,
    /// Edits of the written XML documents (recipe mutations): CPL edits
    /// before the Packing List hashes them, Packing List edits before the
    /// Asset Map gives its length.
    pub xml_edits: Vec<crate::xml_edit::XmlEdit>,
    /// Output Profile Lists (see [`crate::opl_scm`]).
    pub opls: Vec<crate::opl_scm::OplSpec>,
    /// Sidecar Composition Maps and their sidecar assets.
    pub scms: Vec<crate::opl_scm::ScmSpec>,
    /// The documents signed (CPLs, the Packing List, SCMs), with TEST-ONLY
    /// keys and certificates (see [`crate::sign`]).
    pub signed: Vec<Doc>,
    /// Changes to the certificates a document is signed with.
    pub cert_edits: Vec<(Doc, crate::sign::CertEdit)>,
    /// Roles of the Track Files listed in the Packing List, Asset Map and
    /// CPLs whose file is not written (a missing asset).
    pub unwritten: Vec<String>,
    /// The text of the package's `README.md` (see [`crate::readme`]),
    /// listed in the Packing List and Asset Map after every other asset;
    /// `None`: no README.
    pub readme: Option<String>,
    /// The volumes the package spans (ST 429-9:2007); `None`: one volume,
    /// written as before.
    pub volumes: Option<Volumes>,
    /// A supplemental package written with its original; `None`: one
    /// package, written as before.
    pub supplemental: Option<Supplemental>,
    /// Changes to the files of the package as written (recipe targets
    /// `package/…`), after every document is made.
    pub package_edits: Vec<PackageEdit>,
}

/// A change to the files of a package as written (recipe target
/// `package/…`), made after every document is made: no Packing List or
/// Asset Map entry changes with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageEdit {
    /// `package/volindex = omit`: no `VOLINDEX.xml` is written.
    OmitVolindex,
    /// `package/volindex = truncate:<n>`: `VOLINDEX.xml` ends after its
    /// first n bytes.
    TruncateVolindex(usize),
    /// `package/rename = <from> -> <to>`: the file `from` is written as
    /// `to`; the documents still name it `from`.
    Rename(String, String),
    /// `package/copy = <from> -> <to>`: a copy of the file `from` is also
    /// written as `to` (`/` between folders), listed nowhere.
    Copy(String, String),
    /// `package/folder_name = <name>`: the package is written in a folder
    /// of this name (the last part of its case name, see
    /// [`Imp::write_to_parent`]). The name of the folder that holds the
    /// Asset Map is limited (ST 429-9:2014 Annex A.4).
    FolderName(String),
}

/// A supplemental package written together with the original package it
/// depends on (a Partial IMP: ST 2067-2:2013 §7.6, 2016 §7.2.3, 2020
/// §7.2): two folders, [`ORIGINAL_DIR`] and [`SUPPLEMENTAL_DIR`], each a
/// package of its own with its Packing List, Asset Map and Volume Index.
/// The CPLs and Track Files listed here are the supplemental package's,
/// every other one the original's; a supplemental CPL may play Track Files
/// of either. The README is in the supplemental package.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Supplemental {
    /// The CPLs (numbers from 0) of the supplemental package.
    pub cpls: Vec<usize>,
    /// The Track Files (by role) of the supplemental package.
    pub track_files: Vec<String>,
    /// Track Files (by role) of the original that the supplemental
    /// package's Packing List lists too, as the original's Packing List
    /// does; they are not in its Asset Map, and their file is not in it.
    pub lists: Vec<String>,
    /// Track Files (by role) of the original that the supplemental
    /// package carries a copy of, under the same Id: the copy written
    /// again a year later by the same application
    /// ([`crate::track_file::TrackFile::rewritten`]), so its bytes, and the
    /// Hash its Packing List gives, differ.
    pub copies: Vec<String>,
}

/// The folder of the original package of a [`Supplemental`] package.
pub const ORIGINAL_DIR: &str = "ov";
/// The folder of the supplemental package of a [`Supplemental`] package.
pub const SUPPLEMENTAL_DIR: &str = "vf";

/// A package that spans several volumes (ST 429-9:2007 §5.4, §7, §8): one
/// folder per volume (`vol1/`, `vol2/`, …), each with the same Asset Map
/// (Annex A.4) and a VOLINDEX.xml giving its Index (Annex A.5). The
/// documents (CPLs, Packing List, OPLs, SCMs, README.md) are on volume 1.
/// ST 429-9:2014 allows one volume only.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Volumes {
    /// The VolumeCount, 2 or more.
    pub count: u32,
    /// Track Files (by role) written whole on another volume than 1.
    pub placed: Vec<(String, u32)>,
    /// Track Files (by role) split into chunks, one per volume listed, in
    /// order: chunk `n` of a file of `len` bytes holds bytes from
    /// `n * ceil(len / chunks)`, its file named after the Track File with
    /// `.aa`, `.ab`, … added (as in the ST 429-9:2007 sample).
    pub split: Vec<(String, Vec<u32>)>,
}

/// The chunk file name suffix `n` (from 0): `.aa`, `.ab`, … `.az`, `.ba`.
fn chunk_suffix(n: usize) -> String {
    let a = b'a' + (n / 26 % 26) as u8;
    let b = b'a' + (n % 26) as u8;
    format!(".{}{}", a as char, b as char)
}

const AM_NS: &str = "http://www.smpte-ra.org/schemas/429-9/2007/AM";
const XSI_NS: &str = "http://www.w3.org/2001/XMLSchema-instance";
/// The namespace of the ISXDSequence (ST 2067-202:2023 §6 Table 1).
const ISXD_SEQUENCE_NS: &str = "http://www.smpte-ra.org/ns/2067-202/2022";
/// The namespace of the IABSequence, every edition (ST 2067-201 §6.2).
const IAB_SEQUENCE_NS: &str = "http://www.smpte-ra.org/ns/2067-201/2019";
/// The namespace of ST 2067-203:2023 (§6.3.1 Table 4).
const SADM_NS: &str = "http://www.smpte-ra.org/ns/2067-203/2022";
/// Operational Mode A of ST 2067-203:2023 (§7.2.3).
const SADM_MODE_A: &str = "http://www.smpte-ra.org/ns/2067-203/2022#Operational-Mode-A";
/// The namespace of ST 2067-204:2026-05 (§6.3.1 Table 3).
const ADM_NS: &str = "http://www.smpte-ra.org/ns/2067-204/2022";
/// Operational Mode A of ST 2067-204:2026-05 (§7.2.3).
const ADM_MODE_A: &str = "http://www.smpte-ra.org/ns/2067-204/2022#Operational-Mode-A";

const SHA1_URI: &str = "http://www.w3.org/2000/09/xmldsig#sha1";

/// A Track File a CPL plays, with its bytes as written.
type Played<'a> = (&'a TrackFile, &'a [u8]);

fn urn(u: Uuid) -> String {
    format!("urn:uuid:{u}")
}

fn sha1_b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(Sha1::digest(bytes))
}

/// `s` as XML character data. A carriage return is
/// written as a reference: a parser turns a literal one (and CR LF) into
/// a line feed (XML 1.0 §2.11), so the value would not read back as
/// written.
pub(crate) fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\r', "&#xD;")
}

/// The metadictionary of the SMPTE registers imferno embeds.
fn dictionaries() -> &'static regxml_dict::MetaDictionary {
    static CELL: OnceLock<regxml_dict::MetaDictionary> = OnceLock::new();
    CELL.get_or_init(|| {
        regxml_dict::importer::import_registers(&[
            include_bytes!("../../imferno-core/resources/registers/Elements.xml"),
            include_bytes!("../../imferno-core/resources/registers/Groups.xml"),
            include_bytes!("../../imferno-core/resources/registers/Types.xml"),
        ])
        .expect("the SMPTE registers load")
    })
}

/// The File Descriptor of an MXF file in RegXML, without the XML
/// declaration: the content of a CPL EssenceDescriptor after its Id.
pub fn essence_descriptor_regxml(mxf: &[u8]) -> String {
    try_essence_descriptor_regxml(mxf)
        .expect("RegXML of the File Descriptor of the header metadata")
}

/// [`essence_descriptor_regxml`], or `None` when the header metadata
/// cannot be read or has no EssenceDescription (a KLV edit broke it).
pub fn try_essence_descriptor_regxml(mxf: &[u8]) -> Option<String> {
    // The whole Preface: the converter's descriptor-only mode does not find
    // every descriptor class (DCTimedTextDescriptor). A Preface the
    // converter refuses (a set two Strong References name) falls back to
    // that mode, which reads only the descriptor.
    from_preface(mxf).or_else(|| descriptor_only(mxf))
}

fn convert(mxf: &[u8], root_mode: regxml::RootMode) -> Option<String> {
    let mut out = Vec::new();
    regxml::MxfFragmentBuilder::from_reader(
        &mut Cursor::new(mxf),
        &mut out,
        dictionaries(),
        regxml::MxfFragmentOptions {
            partition: regxml::PartitionTarget::Header,
            root_mode,
            ..Default::default()
        },
    )
    .ok()?;
    String::from_utf8(out).ok()
}

fn from_preface(mxf: &[u8]) -> Option<String> {
    let xml = convert(mxf, regxml::RootMode::Preface)?;
    // The content of the top-level File Package's EssenceDescription item;
    // every element of the converter's output declares its own prefixes.
    let open = xml
        .find(":EssenceDescription ")
        .or_else(|| xml.find(":EssenceDescription>"))?;
    let start = open + xml[open..].find('>')? + 1;
    let close = xml.rfind(":EssenceDescription>")?;
    let end = xml[..close].rfind("</")?;
    // A reference to a set the file does not have is written as the
    // UUID text, not as the descriptor's element.
    Some(xml[start..end].trim().to_string()).filter(|d| d.starts_with('<'))
}

fn descriptor_only(mxf: &[u8]) -> Option<String> {
    let xml = convert(mxf, regxml::RootMode::EssenceDescriptor)?;
    let body = match xml.trim_start().strip_prefix("<?xml") {
        Some(rest) => &rest[rest.find("?>")? + 2..],
        None => xml.as_str(),
    };
    Some(body.trim().to_string()).filter(|d| d.starts_with('<'))
}

impl Imp {
    pub fn new(app: App) -> Self {
        Imp {
            app,
            core: None,
            seed: 1,
            title: "imferno-builder".into(),
            issue_date: None,
            case: None,
            track_files: Vec::new(),
            cpls: Vec::new(),
            resource_hashes: false,
            cpl_salts: Vec::new(),
            package_salt: None,
            xml_edits: Vec::new(),
            opls: Vec::new(),
            scms: Vec::new(),
            signed: Vec::new(),
            cert_edits: Vec::new(),
            unwritten: Vec::new(),
            readme: None,
            volumes: None,
            supplemental: None,
            package_edits: Vec::new(),
        }
    }

    /// The name of the folder the package is written in, when a
    /// `package/folder_name` edit gives one.
    pub fn folder_name(&self) -> Option<&str> {
        self.package_edits.iter().find_map(|e| match e {
            PackageEdit::FolderName(n) => Some(n.as_str()),
            _ => None,
        })
    }

    /// `files` with the [`PackageEdit`]s made; the name of a file a
    /// rename or copy names that is not there is an error.
    fn edit_files(
        &self,
        mut files: Vec<(String, Vec<u8>)>,
    ) -> Result<Vec<(String, Vec<u8>)>, String> {
        let is_volindex = |n: &str| n == "VOLINDEX.xml" || n.ends_with("/VOLINDEX.xml");
        for e in &self.package_edits {
            match e {
                PackageEdit::OmitVolindex => files.retain(|(n, _)| !is_volindex(n)),
                PackageEdit::TruncateVolindex(len) => {
                    for (_, bytes) in files.iter_mut().filter(|(n, _)| is_volindex(n)) {
                        bytes.truncate(*len);
                    }
                }
                PackageEdit::Rename(from, to) => {
                    let file = files
                        .iter_mut()
                        .find(|(n, _)| n == from)
                        .ok_or_else(|| format!("package/rename: no file {from}"))?;
                    file.0 = to.clone();
                }
                PackageEdit::Copy(from, to) => {
                    let bytes = files
                        .iter()
                        .find(|(n, _)| n == from)
                        .map(|(_, b)| b.clone())
                        .ok_or_else(|| format!("package/copy: no file {from}"))?;
                    files.push((to.clone(), bytes));
                }
                PackageEdit::FolderName(_) => {}
            }
        }
        if let Some(n) = files
            .iter()
            .enumerate()
            .find(|(i, (n, _))| files[..*i].iter().any(|(m, _)| m == n))
            .map(|(_, (n, _))| n)
        {
            return Err(format!("package/…: two files named {n}"));
        }
        Ok(files)
    }

    /// Whether the [`PackageEdit`]s can be made: each file a rename or
    /// copy names is there, and no two files get one name.
    pub(crate) fn check_package_edits(&self) -> Result<(), String> {
        if self.package_edits.is_empty() {
            return Ok(());
        }
        let docs = self.documents();
        self.edit_files(self.package_files_unedited(&docs).files)
            .map(|_| ())
    }

    /// Document `xml` of kind `doc` as written: its edits applied and,
    /// when it is signed, with a Signer and a Signature made after the
    /// edits (so an edit of the document or of the Signature is signed as
    /// edited; see [`crate::sign::fill`]).
    pub(crate) fn finish(&self, xml: &str, doc: Doc) -> String {
        if !self.signed.contains(&doc) {
            return xml_edit::apply_all(xml, doc, &self.xml_edits);
        }
        let chain =
            crate::sign::Chain::build(self.seed, &crate::sign::edits_of(doc, &self.cert_edits));
        let xml = crate::sign::with_skeleton(xml, &chain, doc);
        let xml = xml_edit::apply_all(&xml, doc, &self.xml_edits);
        crate::sign::fill(&xml, &chain.signer.key)
    }

    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    pub fn add_track_file(mut self, tf: TrackFile) -> Self {
        self.track_files.push(tf);
        self
    }

    /// Add a CPL of `app` playing the Track Files of `roles`.
    pub fn add_cpl(mut self, app: App, roles: &[&str]) -> Self {
        self.cpls.push(CplSpec {
            app,
            track_files: roles.iter().map(|r| r.to_string()).collect(),
        });
        self
    }

    /// The CPLs to write.
    pub fn cpl_specs(&self) -> Vec<CplSpec> {
        if self.cpls.is_empty() {
            vec![CplSpec {
                app: self.app,
                track_files: self.track_files.iter().map(|t| t.role.clone()).collect(),
            }]
        } else {
            self.cpls.clone()
        }
    }

    /// The Core Constraints edition of the Packing List.
    pub fn pkl_core(&self) -> crate::Core {
        self.core.unwrap_or_else(|| self.cpl_specs()[0].app.core())
    }

    /// The issue date of the documents.
    pub fn date(&self) -> Timestamp {
        self.issue_date
            .unwrap_or_else(|| Timestamp::from_seed(self.seed))
    }

    /// The CPL Annotation: the case and builder format when built from a
    /// case, the title otherwise.
    pub fn annotation(&self) -> String {
        match &self.case {
            Some(case) => crate::recipe::annotation(case),
            None => self.title.clone(),
        }
    }

    fn id(&self, label: &str) -> Uuid {
        derived_uuid(self.seed, &format!("imp/{label}"))
    }

    /// The Id of the Packing List or Asset Map (`what`).
    pub(crate) fn package_id(&self, what: &str) -> Uuid {
        match &self.package_salt {
            Some(salt) => self.id(&format!("{what}/{salt}")),
            None => self.id(what),
        }
    }

    fn cpl_salt(&self, n: usize) -> Option<&str> {
        self.cpl_salts
            .get(n)
            .map(String::as_str)
            .filter(|s| !s.is_empty())
    }

    /// The Id of an identifier `label` of CPL `n` (`""`: the CPL Id).
    pub(crate) fn cpl_part_id(&self, n: usize, label: &str) -> Uuid {
        let base = if n == 0 {
            "cpl".to_string()
        } else {
            format!("cpl/{n}")
        };
        match (self.cpl_salt(n), label) {
            (Some(salt), "") => self.id(&format!("{base}/{salt}")),
            (Some(salt), l) => self.id(&format!("{base}/{salt}/{l}")),
            (None, "") => self.id(&base),
            (None, l) if n == 0 => self.id(l),
            (None, l) => self.id(&format!("{base}/{l}")),
        }
    }

    /// The Id of CPL `n`.
    pub fn cpl_id_of(&self, n: usize) -> Uuid {
        self.cpl_part_id(n, "")
    }

    /// The Id of the first CPL.
    pub fn cpl_id(&self) -> Uuid {
        self.cpl_id_of(0)
    }

    fn track_file(&self, role: &str) -> (usize, &TrackFile) {
        self.track_files
            .iter()
            .enumerate()
            .find(|(_, t)| t.role == role)
            .unwrap_or_else(|| panic!("no Track File of role {role:?}"))
    }

    /// The edit rate of a composition: that of its first picture or timed
    /// text Track File, 24/1 without one.
    fn edit_rate_of(&self, spec: &CplSpec) -> Rate {
        spec.track_files
            .iter()
            .flat_map(|r| r.split(['+', '|']))
            .map(|r| self.track_file(r).1)
            .find(|t| {
                !matches!(
                    t.kind,
                    EssenceKind::Audio | EssenceKind::Iab | EssenceKind::Sadm | EssenceKind::Adm
                )
            })
            .map(|t| t.edit_rate)
            .unwrap_or(Rate::new(24, 1))
    }

    /// The edit rate of the first CPL.
    pub fn edit_rate(&self) -> Rate {
        self.edit_rate_of(&self.cpl_specs()[0])
    }

    /// CPL `n` of `spec`, for Track Files written as `files` (same order as
    /// `self.track_files`).
    pub fn cpl_xml(&self, n: usize, spec: &CplSpec, files: &[(String, Vec<u8>)]) -> String {
        let core = spec.app.core();
        let cc = core.namespace();
        let cid = |label: &str| self.cpl_part_id(n, label);
        // One Sequence per entry; an entry `a+b` plays Track Files a and
        // b one after the other in one Sequence, and `a|b` plays them as
        // the left and right eye of one stereoscopic Resource (ST 2067-2
        // Annex C): `groups` has the Track File of each Resource (its left
        // eye), `rights` the right eye of a stereoscopic one.
        let file = |r: &str| {
            let (i, tf) = self.track_file(r);
            (tf, files[i].1.as_slice())
        };
        let groups: Vec<Vec<(&TrackFile, &[u8])>> = spec
            .track_files
            .iter()
            .map(|g| {
                g.split('+')
                    .map(|r| file(r.split('|').next().unwrap_or(r)))
                    .collect()
            })
            .collect();
        let rights: Vec<Vec<Option<Played>>> = spec
            .track_files
            .iter()
            .map(|g| {
                g.split('+')
                    .map(|r| r.split_once('|').map(|(_, b)| file(b)))
                    .collect()
            })
            .collect();
        let tracks: Vec<(&TrackFile, &[u8])> = groups
            .iter()
            .zip(&rights)
            .flat_map(|(g, rs)| {
                g.iter()
                    .zip(rs)
                    .flat_map(|(l, r)| std::iter::once(*l).chain(*r))
            })
            .collect();
        // The TrackId of the first timed text Virtual Track: the parent of
        // a CDP Virtual Track (ST 2067-2 §6.3.5).
        let timed_text_track = groups
            .iter()
            .find(|g| g[0].0.kind == EssenceKind::TimedText)
            .map(|g| urn(cid(&format!("{}/track", g[0].0.role))));
        let mut x = String::new();
        x.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        x.push_str(&format!(
            "<CompositionPlaylist xmlns=\"{}\" xmlns:cc=\"{cc}\" xmlns:xsi=\"{XSI_NS}\">\n",
            core.cpl_namespace()
        ));
        x.push_str(&format!("  <Id>{}</Id>\n", urn(self.cpl_id_of(n))));
        x.push_str(&format!(
            "  <Annotation>{}</Annotation>\n",
            esc(&self.annotation())
        ));
        x.push_str(&format!("  <IssueDate>{}</IssueDate>\n", self.date().xml()));
        x.push_str("  <Issuer>imferno</Issuer>\n  <Creator>imferno-builder</Creator>\n");
        x.push_str("  <ContentOriginator>imferno</ContentOriginator>\n");
        x.push_str(&format!(
            "  <ContentTitle>{}</ContentTitle>\n",
            esc(&self.title)
        ));
        x.push_str("  <ContentKind>feature</ContentKind>\n");
        x.push_str(&format!(
            "  <ContentVersionList>\n    <ContentVersion>\n      <Id>{}</Id>\n      <LabelText>{}</LabelText>\n    </ContentVersion>\n  </ContentVersionList>\n",
            urn(cid("content-version")),
            esc(&self.title)
        ));
        x.push_str("  <EssenceDescriptorList>\n");
        for (tf, bytes) in &tracks {
            x.push_str(&format!(
                "    <EssenceDescriptor>\n      <Id>{}</Id>\n{}\n    </EssenceDescriptor>\n",
                urn(cid(&format!("{}/descriptor", tf.role))),
                // A KLV edit that breaks the header metadata leaves the CPL
                // with the descriptor the file was written with.
                try_essence_descriptor_regxml(bytes)
                    .unwrap_or_else(|| essence_descriptor_regxml(&tf.model.write()))
            ));
        }
        x.push_str("  </EssenceDescriptorList>\n");
        x.push_str(&format!(
            "  <EditRate>{}</EditRate>\n",
            self.edit_rate_of(spec).cpl()
        ));
        x.push_str(&format!(
            "  <ExtensionProperties>\n    <cc:ApplicationIdentification>{}</cc:ApplicationIdentification>\n",
            spec.app.application_identification()
        ));
        // One Virtual Track Parameter Set per MGA S-ADM or ADM Audio
        // Virtual Track (ST 2067-203:2023 §6.3.4, ST 2067-204:2026-05
        // §6.3.4), in Operational Mode A; an S-ADM one selects the
        // soundfield groups of its Resource (§6.3.4.5).
        for group in &groups {
            let tf = group[0].0;
            let (p, ns, set, mode_el, mode) = match tf.kind {
                EssenceKind::Sadm => (
                    "sadm",
                    SADM_NS,
                    "MGASADMVirtualTrackParameterSet",
                    "MGASADMOperationalMode",
                    SADM_MODE_A,
                ),
                EssenceKind::Adm => (
                    "adm",
                    ADM_NS,
                    "ADMAudioVirtualTrackParameterSet",
                    "ADMOperationalMode",
                    ADM_MODE_A,
                ),
                _ => continue,
            };
            let mut selector = String::new();
            for (r, _) in group.iter().filter(|(t, _)| t.kind == EssenceKind::Sadm) {
                let links: String = r
                    .mga_soundfield_link_ids()
                    .iter()
                    .map(|l| {
                        format!(
                            "        <{p}:MGASoundfieldGroupLinkID>{}</{p}:MGASoundfieldGroupLinkID>\n",
                            urn(*l)
                        )
                    })
                    .collect();
                selector.push_str(&format!(
                    "      <{p}:MGASADMSoundfieldGroupSelector>\n        <{p}:ResourceId>{}</{p}:ResourceId>\n{links}      </{p}:MGASADMSoundfieldGroupSelector>\n",
                    urn(cid(&format!("{}/resource", r.role)))
                ));
            }
            x.push_str(&format!(
                "    <{p}:{set} xmlns:{p}=\"{ns}\">\n      <{p}:Id>{}</{p}:Id>\n      <{p}:TrackId>{}</{p}:TrackId>\n      <{p}:{mode_el}>{mode}</{p}:{mode_el}>\n{selector}    </{p}:{set}>\n",
                urn(cid(&format!("{}/parameter-set", tf.role))),
                urn(cid(&format!("{}/track", tf.role))),
            ));
        }
        x.push_str("  </ExtensionProperties>\n");
        x.push_str(&format!(
            "  <SegmentList>\n    <Segment>\n      <Id>{}</Id>\n      <SequenceList>\n",
            urn(cid("segment"))
        ));
        for (group, rights) in groups.iter().zip(&rights) {
            let tf = group[0].0;
            // The plug-in Sequences are in the namespace of their standard
            // (ST 2067-202 §6 Table 1, ST 2067-201 §6.2 Table 5.1).
            let (seq, ns) = match tf.kind {
                EssenceKind::Picture | EssenceKind::Mpeg => ("cc:MainImageSequence", String::new()),
                EssenceKind::Audio => ("cc:MainAudioSequence", String::new()),
                EssenceKind::TimedText => ("cc:SubtitlesSequence", String::new()),
                EssenceKind::Anc => ("cc:AncillaryDataSequence", String::new()),
                EssenceKind::Cdp => ("cc:CDPSequence", String::new()),
                EssenceKind::Isxd => (
                    "isxd:ISXDSequence",
                    format!(" xmlns:isxd=\"{ISXD_SEQUENCE_NS}\""),
                ),
                EssenceKind::Iab => (
                    "iab:IABSequence",
                    format!(" xmlns:iab=\"{IAB_SEQUENCE_NS}\""),
                ),
                EssenceKind::Sadm => (
                    "sadm:MGASADMSignalSequence",
                    format!(" xmlns:sadm=\"{SADM_NS}\""),
                ),
                EssenceKind::Adm => ("adm:ADMAudioSequence", format!(" xmlns:adm=\"{ADM_NS}\"")),
            };
            x.push_str(&format!(
                "        <{seq}{ns}>\n          <Id>{}</Id>\n          <TrackId>{}</TrackId>\n          <ResourceList>\n",
                urn(cid(&format!("{}/sequence", tf.role))),
                urn(cid(&format!("{}/track", tf.role))),
            ));
            // The elements of a TrackFileResourceType after its Id, each
            // line indented by `pad`.
            let track_file_fields = |r: &TrackFile, bytes: &[u8], pad: &str| {
                let hash = if self.resource_hashes {
                    let h = format!("{pad}<Hash>{}</Hash>\n", sha1_b64(bytes));
                    if core == crate::Core::V2013 {
                        h
                    } else {
                        format!("{h}{pad}<HashAlgorithm Algorithm=\"{SHA1_URI}\"/>\n")
                    }
                } else {
                    String::new()
                };
                format!(
                    "{pad}<EditRate>{}</EditRate>\n{pad}<IntrinsicDuration>{}</IntrinsicDuration>\n{pad}<EntryPoint>0</EntryPoint>\n{pad}<SourceDuration>{}</SourceDuration>\n{pad}<SourceEncoding>{}</SourceEncoding>\n{pad}<TrackFileId>{}</TrackFileId>\n{}{}",
                    r.edit_rate.cpl(),
                    r.duration,
                    r.duration,
                    urn(cid(&format!("{}/descriptor", r.role))),
                    urn(r.id),
                    // ST 2067-3 §6.12.3: the key of an encrypted Track File.
                    crate::crypt::key_id_of(&r.model)
                        .map(|k| format!("{pad}<KeyId>{}</KeyId>\n", urn(k)))
                        .unwrap_or_default(),
                    hash,
                )
            };
            for ((r, bytes), right) in group.iter().zip(rights) {
                match right {
                    None => x.push_str(&format!(
                        "            <Resource xsi:type=\"TrackFileResourceType\">\n              <Id>{}</Id>\n{}            </Resource>\n",
                        urn(cid(&format!("{}/resource", r.role))),
                        track_file_fields(r, bytes, "              "),
                    )),
                    // ST 2067-2 Annex C: the eyes share the Resource's
                    // EditRate and SourceDuration.
                    Some((rr, rbytes)) => x.push_str(&format!(
                        "            <Resource xsi:type=\"cc:StereoImageTrackFileResourceType\">\n              <Id>{}</Id>\n              <EditRate>{}</EditRate>\n              <IntrinsicDuration>{}</IntrinsicDuration>\n              <EntryPoint>0</EntryPoint>\n              <SourceDuration>{}</SourceDuration>\n              <cc:LeftEye>\n                <Id>{}</Id>\n{}              </cc:LeftEye>\n              <cc:RightEye>\n                <Id>{}</Id>\n{}              </cc:RightEye>\n            </Resource>\n",
                        urn(cid(&format!("{}/stereo-resource", r.role))),
                        r.edit_rate.cpl(),
                        r.duration,
                        r.duration,
                        urn(cid(&format!("{}/resource", r.role))),
                        track_file_fields(r, bytes, "                "),
                        urn(cid(&format!("{}/resource", rr.role))),
                        track_file_fields(rr, rbytes, "                "),
                    )),
                }
            }
            x.push_str("          </ResourceList>\n");
            // ST 2067-2 §6.3.5: a CDP Virtual Track names its timed text
            // Virtual Track.
            if tf.kind == EssenceKind::Cdp {
                if let Some(parent) = &timed_text_track {
                    x.push_str(&format!(
                        "          <cc:ParentTrackID>{parent}</cc:ParentTrackID>\n"
                    ));
                }
            }
            x.push_str(&format!("        </{seq}>\n"));
        }
        x.push_str(
            "      </SequenceList>\n    </Segment>\n  </SegmentList>\n</CompositionPlaylist>\n",
        );
        x
    }

    /// The CPLs and Track Files, before the Packing List.
    pub fn documents(&self) -> Documents {
        let files: Vec<(String, Vec<u8>)> = self
            .track_files
            .iter()
            .map(|t| (t.file_name.clone(), t.bytes()))
            .collect();
        let cpls = self
            .cpl_specs()
            .iter()
            .enumerate()
            .map(|(n, spec)| {
                (
                    format!("CPL_{}.xml", self.cpl_id_of(n)),
                    self.finish(&self.cpl_xml(n, spec, &files), Doc::Cpl(n)),
                )
            })
            .collect();
        let mut other_assets = self.opl_scm_assets();
        if let Some(text) = &self.readme {
            let bytes = text.as_bytes().to_vec();
            other_assets.push((
                self.readme_id(&bytes),
                crate::readme::FILE_NAME.to_string(),
                bytes,
                crate::readme::MEDIA_TYPE.to_string(),
            ));
        }
        Documents {
            cpls,
            track_files: files,
            other_assets,
        }
    }

    /// The asset Id of the README of `bytes`. ST 2067-2:2016 and 2020
    /// §7.3.1: an asset Table 19 does not list has the Type 5 UUID of its
    /// SHA-1 hash. ST 2067-2:2013 has no such rule, and its §4.2 gives every
    /// asset Id Version 4: there it is derived from the seed.
    pub fn readme_id(&self, bytes: &[u8]) -> Uuid {
        match self.pkl_core() {
            crate::Core::V2013 => self.package_id("readme"),
            crate::Core::V2016 | crate::Core::V2020 => crate::opl_scm::type5_asset_id(bytes),
        }
    }

    pub fn write_to_dir(&self, dir: impl AsRef<Path>) -> std::io::Result<WrittenImp> {
        self.write_to_dir_with(dir, |_| {})
    }

    /// Write the package into `parent/<case name>` (or `parent/<CPL Id>`
    /// when it was not built from a case).
    pub fn write_to_parent(&self, parent: impl AsRef<Path>) -> std::io::Result<WrittenImp> {
        let name = match &self.case {
            Some(case) => case.name.clone(),
            None => self.cpl_id().to_string(),
        };
        self.write_to_dir(parent.as_ref().join(name))
    }

    /// Write the package after `edit` changed its documents.
    pub fn write_to_dir_with(
        &self,
        dir: impl AsRef<Path>,
        edit: impl FnOnce(&mut Documents),
    ) -> std::io::Result<WrittenImp> {
        let mut docs = self.documents();
        edit(&mut docs);
        self.write_documents(dir, &docs)
    }

    /// The files of the package, in memory: the same names and bytes
    /// [`Imp::write_to_dir`] writes, in the same order.
    pub fn write_to_memory(&self) -> Vec<(String, Vec<u8>)> {
        self.package_files(&self.documents()).files
    }

    /// Write `docs` with a Packing List, Asset Map and Volume Index.
    pub fn write_documents(
        &self,
        dir: impl AsRef<Path>,
        docs: &Documents,
    ) -> std::io::Result<WrittenImp> {
        let dir = dir.as_ref();
        std::fs::create_dir_all(dir)?;
        let package = self.package_files(docs);
        let mut files = Vec::new();
        for (name, bytes) in &package.files {
            let path = dir.join(name);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(path, bytes)?;
            files.push((name.clone(), bytes.len() as u64));
        }
        Ok(WrittenImp {
            dir: dir.to_path_buf(),
            cpl_id: package.cpl_ids[0],
            cpl_ids: package.cpl_ids,
            pkl_id: package.pkl_id,
            files,
        })
    }

    /// `docs` with a Packing List, Asset Map and Volume Index, as file
    /// names and bytes: the assets, then the PKL, `ASSETMAP.xml` and
    /// `VOLINDEX.xml`. A [`Supplemental`] package and its original are
    /// written into [`SUPPLEMENTAL_DIR`] and [`ORIGINAL_DIR`], the original
    /// first.
    pub fn package_files(&self, docs: &Documents) -> PackageFiles {
        let mut package = self.package_files_unedited(docs);
        if !self.package_edits.is_empty() {
            // Checked when the recipe was read (`check_package_edits`).
            package.files = self
                .edit_files(package.files)
                .expect("package edits checked");
        }
        package
    }

    /// [`Imp::package_files`] before the [`PackageEdit`]s.
    fn package_files_unedited(&self, docs: &Documents) -> PackageFiles {
        let mut assets: Vec<Asset> = Vec::new();
        for (tf, (name, bytes)) in self.track_files.iter().zip(&docs.track_files) {
            assets.push((tf.id, name.clone(), bytes, "application/mxf"));
        }
        let cpl_ids: Vec<Uuid> = (0..docs.cpls.len()).map(|n| self.cpl_id_of(n)).collect();
        for (id, (name, xml)) in cpl_ids.iter().zip(&docs.cpls) {
            assets.push((*id, name.clone(), xml.as_bytes(), "text/xml"));
        }
        for (id, name, bytes, ty) in &docs.other_assets {
            assets.push((*id, name.clone(), bytes, ty));
        }
        let unwritten: Vec<&str> = self
            .track_files
            .iter()
            .zip(&docs.track_files)
            .filter(|(t, _)| self.unwritten.contains(&t.role))
            .map(|(_, (name, _))| name.as_str())
            .collect();
        let written = |name: &str| !unwritten.contains(&name);
        let pkl_id = self.package_id("pkl");

        let Some(sup) = &self.supplemental else {
            let (pkl_name, pkl, am) = self.listing(
                docs,
                &assets,
                (pkl_id, self.package_id("assetmap")),
                (Doc::Pkl, Doc::AssetMap),
                |_| true,
            );
            return PackageFiles {
                files: self.volume_files(docs, &assets, written, pkl_name, pkl, am),
                cpl_ids,
                pkl_id,
            };
        };

        // Which package an asset is in: by its Track File role, its CPL
        // number or (the README) its name.
        let track_role = |name: &str| -> Option<&str> {
            self.track_files
                .iter()
                .zip(&docs.track_files)
                .find(|(_, (n, _))| n == name)
                .map(|(t, _)| t.role.as_str())
        };
        let cpl_of = |name: &str| docs.cpls.iter().position(|(n, _)| n == name);
        let in_supplemental = |name: &str| match (track_role(name), cpl_of(name)) {
            (Some(role), _) => sup.track_files.iter().any(|r| r == role),
            (None, Some(n)) => sup.cpls.contains(&n),
            (None, None) => self.readme.is_some() && name == crate::readme::FILE_NAME,
        };
        // An original's Track File the supplemental Packing List lists too.
        let listed_too =
            |name: &str| track_role(name).is_some_and(|role| sup.lists.iter().any(|r| r == role));
        let original: Vec<Asset> = assets
            .iter()
            .filter(|a| !in_supplemental(&a.1))
            .cloned()
            .collect();
        // The supplemental package's copies of Track Files of the original.
        let copies: Vec<(Uuid, String, Vec<u8>)> = self
            .track_files
            .iter()
            .zip(&docs.track_files)
            .filter(|(t, _)| sup.copies.contains(&t.role))
            .map(|(t, (name, _))| (t.id, name.clone(), t.rewritten().bytes()))
            .collect();
        let mut supplemental: Vec<Asset> = assets
            .iter()
            .filter(|a| in_supplemental(&a.1) || listed_too(&a.1))
            .cloned()
            .collect();
        for (id, name, bytes) in &copies {
            supplemental.push((*id, name.clone(), bytes, "application/mxf"));
        }

        let mut files = Vec::new();
        for (dir, part, ids, kinds) in [
            (
                ORIGINAL_DIR,
                &original,
                (pkl_id, self.package_id("assetmap")),
                (Doc::Pkl, Doc::AssetMap),
            ),
            (
                SUPPLEMENTAL_DIR,
                &supplemental,
                (
                    self.package_id("supplemental/pkl"),
                    self.package_id("supplemental/assetmap"),
                ),
                (Doc::SupplementalPkl, Doc::SupplementalAssetMap),
            ),
        ] {
            let in_package = |name: &str| dir == ORIGINAL_DIR || !listed_too(name);
            let (pkl_name, pkl, am) = self.listing(docs, part, ids, kinds, in_package);
            let package: Vec<Asset> = part.iter().filter(|a| in_package(&a.1)).cloned().collect();
            for (name, bytes) in self.volume_files(docs, &package, written, pkl_name, pkl, am) {
                files.push((format!("{dir}/{name}"), bytes));
            }
        }
        PackageFiles {
            files,
            cpl_ids,
            pkl_id,
        }
    }

    /// The Packing List of `assets`, and the Asset Map of those `in_map`
    /// says are in the package, with the Ids `ids` (Packing List, Asset
    /// Map), edited as the documents `kinds`: the Packing List's file name,
    /// the Packing List and the Asset Map.
    fn listing(
        &self,
        docs: &Documents,
        assets: &[Asset],
        (pkl_id, am_id): (Uuid, Uuid),
        (pkl_doc, am_doc): (Doc, Doc),
        in_map: impl Fn(&str) -> bool,
    ) -> (String, String, String) {
        let core = self.pkl_core();
        let date = self.date().xml();
        let mut pkl = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<PackingList xmlns=\"{}\">\n  <Id>{}</Id>\n  <AnnotationText>{}</AnnotationText>\n  <IssueDate>{date}</IssueDate>\n  <Issuer>imferno</Issuer>\n  <Creator>imferno-builder</Creator>\n  <AssetList>\n",
            core.pkl_namespace(),
            urn(pkl_id),
            esc(&self.title)
        );
        for (id, name, bytes, ty) in assets {
            let algorithm = if core == crate::Core::V2013 {
                String::new()
            } else {
                format!("      <HashAlgorithm Algorithm=\"{SHA1_URI}\"/>\n")
            };
            pkl.push_str(&format!(
                "    <Asset>\n      <Id>{}</Id>\n      <AnnotationText>{}</AnnotationText>\n      <Hash>{}</Hash>\n      <Size>{}</Size>\n      <Type>{ty}</Type>\n      <OriginalFileName>{}</OriginalFileName>\n{algorithm}    </Asset>\n",
                urn(*id),
                esc(name),
                sha1_b64(bytes),
                bytes.len(),
                esc(name),
            ));
        }
        pkl.push_str("  </AssetList>\n</PackingList>\n");
        let pkl = self.finish(&pkl, pkl_doc);
        let pkl_name = format!("PKL_{pkl_id}.xml");

        let volume_count = self.volumes.as_ref().map_or(1, |v| v.count);
        let mut am = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<AssetMap xmlns=\"{AM_NS}\">\n  <Id>{}</Id>\n  <AnnotationText>{}</AnnotationText>\n  <Creator>imferno-builder</Creator>\n  <VolumeCount>{volume_count}</VolumeCount>\n  <IssueDate>{date}</IssueDate>\n  <Issuer>imferno</Issuer>\n  <AssetList>\n",
            urn(am_id),
            esc(&self.title)
        );
        // The README last, after the Packing List: the other entries keep
        // their places (a recipe mutation may pick one by its number).
        let is_readme = |name: &str| self.readme.is_some() && name == crate::readme::FILE_NAME;
        let entry = |(id, name, bytes, _): &Asset| (*id, name.clone(), bytes.len() as u64, false);
        let mapped = || assets.iter().filter(|a| in_map(&a.1));
        let mut entries: Vec<(Uuid, String, u64, bool)> =
            mapped().filter(|a| !is_readme(&a.1)).map(entry).collect();
        entries.push((pkl_id, pkl_name.clone(), pkl.len() as u64, true));
        entries.extend(mapped().filter(|a| is_readme(&a.1)).map(entry));
        for (id, name, len, is_pkl) in &entries {
            am.push_str(&format!(
                "    <Asset>\n      <Id>{}</Id>\n{}      <ChunkList>\n",
                urn(*id),
                if *is_pkl {
                    "      <PackingList>true</PackingList>\n"
                } else {
                    ""
                },
            ));
            for (path, vol, offset, length) in self.chunks_of(docs, name, *len) {
                am.push_str(&format!(
                    "        <Chunk>\n          <Path>{}</Path>\n          <VolumeIndex>{vol}</VolumeIndex>\n          <Offset>{offset}</Offset>\n          <Length>{length}</Length>\n        </Chunk>\n",
                    esc(&path)
                ));
            }
            am.push_str("      </ChunkList>\n    </Asset>\n");
        }
        am.push_str("  </AssetList>\n</AssetMap>\n");
        let am = xml_edit::apply_all(&am, am_doc, &self.xml_edits);
        (pkl_name, pkl, am)
    }

    /// The chunks of the asset `name` of `len` bytes: (file name, volume,
    /// offset, length).
    fn chunks_of(&self, docs: &Documents, name: &str, len: u64) -> Vec<(String, u32, u64, u64)> {
        let Some(v) = &self.volumes else {
            return vec![(name.to_string(), 1, 0, len)];
        };
        // The Track File of the file name, for its volumes.
        let role = self
            .track_files
            .iter()
            .zip(&docs.track_files)
            .find(|(_, (n, _))| n == name)
            .map(|(t, _)| t.role.as_str());
        if let Some((_, vols)) = v.split.iter().find(|(r, _)| Some(r.as_str()) == role) {
            let n = vols.len().max(1) as u64;
            let step = len.div_ceil(n);
            return vols
                .iter()
                .enumerate()
                .map(|(k, vol)| {
                    let offset = (k as u64 * step).min(len);
                    let end = ((k as u64 + 1) * step).min(len);
                    (
                        format!("{name}{}", chunk_suffix(k)),
                        *vol,
                        offset,
                        end - offset,
                    )
                })
                .collect();
        }
        let vol = v
            .placed
            .iter()
            .find(|(r, _)| Some(r.as_str()) == role)
            .map_or(1, |(_, vol)| *vol);
        vec![(name.to_string(), vol, 0, len)]
    }

    /// The files of one package: those of its `assets` that are
    /// `written`, the Packing List `pkl` (file `pkl_name`), the Asset Map
    /// `am` and a Volume Index; one folder per volume when it spans
    /// several.
    fn volume_files(
        &self,
        docs: &Documents,
        assets: &[Asset],
        written: impl Fn(&str) -> bool,
        pkl_name: String,
        pkl: String,
        am: String,
    ) -> Vec<(String, Vec<u8>)> {
        let volindex = |index: u32| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<VolumeIndex xmlns=\"{AM_NS}\">\n  <Index>{index}</Index>\n</VolumeIndex>\n"
            )
        };
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        match &self.volumes {
            None => {
                files.extend(
                    assets
                        .iter()
                        .filter(|(_, name, _, _)| written(name))
                        .map(|(_, name, bytes, _)| (name.clone(), bytes.to_vec())),
                );
                files.push((pkl_name, pkl.into_bytes()));
                files.push(("ASSETMAP.xml".to_string(), am.into_bytes()));
                files.push(("VOLINDEX.xml".to_string(), volindex(1).into_bytes()));
            }
            // One folder per volume: the chunks of each asset on theirs,
            // the documents on volume 1, the Asset Map and a Volume Index
            // on each.
            Some(v) => {
                for (_, name, bytes, _) in assets {
                    if !written(name) {
                        continue;
                    }
                    for (path, vol, offset, length) in
                        self.chunks_of(docs, name, bytes.len() as u64)
                    {
                        let range = offset as usize..(offset + length) as usize;
                        files.push((format!("vol{vol}/{path}"), bytes[range].to_vec()));
                    }
                }
                files.push((format!("vol1/{pkl_name}"), pkl.into_bytes()));
                for vol in 1..=v.count {
                    files.push((format!("vol{vol}/ASSETMAP.xml"), am.clone().into_bytes()));
                    files.push((format!("vol{vol}/VOLINDEX.xml"), volindex(vol).into_bytes()));
                }
            }
        }
        files
    }
}

/// An asset of a package: its Id, file name, bytes and media type.
type Asset<'a> = (Uuid, String, &'a [u8], &'a str);
