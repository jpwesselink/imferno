//! Track File presets: JPEG 2000 picture (frame-wrapped, ST 422), PCM audio
//! (clip-wrapped, ST 382) with MCA labels (ST 377-4), IMSC1 timed text
//! (ST 429-5), ISXD data (frame-wrapped, ST 2067-202) and IAB immersive
//! audio (clip-wrapped, ST 2067-201), each an OP1a IMF Essence Component
//! (ST 2067-5) laid out as
//! ST 2067-2 asks: header partition, essence partition, index partition
//! following it, footer partition with a copy of the header metadata,
//! Random Index Pack.

use uuid::Uuid;

use crate::edition::{App, Core};
use crate::j2k::{coding_style, magb_p, magnitude_bits, quantization, J2kParams};
use crate::klv::{val, BerLength, LocalSet, Ul};
use crate::mxf::{Essence, IndexPlacement, IndexTable, PartitionStatus, TrackFileModel, Wrapping};
use crate::register::register;
use crate::{derived_uuid, Rate, Timestamp};

/// What a Track File carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EssenceKind {
    Picture,
    Audio,
    TimedText,
    /// ISXD data (ST 2067-202).
    Isxd,
    /// IAB immersive audio (ST 2067-201).
    Iab,
    /// MGA S-ADM audio (ST 2067-203).
    Sadm,
    /// PCM audio with ADM metadata (ST 2067-204).
    Adm,
    /// Ancillary data (ST 436-1, ST 2067-2 §5.5), played by an
    /// AncillaryDataSequence.
    Anc,
    /// Ancillary data carrying caption data packets (ST 334-1), played by a
    /// CDPSequence (ST 2067-2:2016, 2020 §5.6).
    Cdp,
    /// MPEG-2 video (ST 381-1), described by an MPEG Video Descriptor.
    Mpeg,
}

/// A Track File: the MXF model and what a CPL needs to know of it.
#[derive(Debug, Clone)]
pub struct TrackFile {
    pub kind: EssenceKind,
    /// The seed every identifier, date and payload byte is derived from.
    pub seed: u64,
    /// The role path the identifiers are derived under (with the seed).
    pub role: String,
    /// UUID of the top-level File Package: the Track File's asset Id.
    pub id: Uuid,
    /// Edit rate of the essence track.
    pub edit_rate: Rate,
    /// Duration in edit units of the essence track.
    pub duration: u64,
    pub model: TrackFileModel,
    pub file_name: String,
    /// KLV edits applied to the written bytes (recipe mutations the model
    /// cannot express).
    pub klv_ops: Vec<crate::edit::KlvOp>,
    /// Bytes written in place of the MXF file: a file that is not MXF.
    pub content: Option<Vec<u8>>,
}

impl TrackFile {
    /// This Track File written again a year later by the same application:
    /// the same essence and header metadata under the same Id, with the
    /// Preface's Last Modified Date and the Modification Date of its one
    /// Identification Set one year on (ST 377-1 §7.5.2 rule 1), so other
    /// bytes of the same size.
    pub fn rewritten(&self) -> TrackFile {
        let reg = register();
        let mut copy = self.clone();
        for (set, item) in [
            ("Preface", "FileLastModified"),
            ("Identification", "FileModificationDate"),
        ] {
            let key = reg.set_key(set);
            let item = reg.element(item);
            for s in copy
                .model
                .header_metadata
                .iter_mut()
                .filter(|s| s.key == key)
            {
                if let Some(mut date) = s.get(&item).map(<[u8]>::to_vec) {
                    let year = u16::from_be_bytes([date[0], date[1]]) + 1;
                    date[..2].copy_from_slice(&year.to_be_bytes());
                    s.set(item, date);
                }
            }
        }
        copy
    }

    /// The MXF bytes.
    pub fn bytes(&self) -> Vec<u8> {
        if let Some(content) = &self.content {
            return content.clone();
        }
        let bytes = self.model.write();
        if self.klv_ops.is_empty() {
            return bytes;
        }
        crate::edit::apply_ops(&bytes, &self.klv_ops)
    }

    /// A frame-wrapped JPEG 2000 picture Track File for `app`.
    pub fn picture_j2k(app: App) -> PictureBuilder {
        PictureBuilder::new(app)
    }

    /// A clip-wrapped PCM audio Track File, `channels` 2 (stereo) or 6
    /// (5.1), at `sample_rate` Hz.
    pub fn audio_pcm(sample_rate: u32, channels: u16) -> AudioBuilder {
        AudioBuilder::new(sample_rate, channels)
    }

    /// An IMSC1 text profile timed text Track File.
    pub fn timed_text() -> TimedTextBuilder {
        TimedTextBuilder::new()
    }
}

/// The ST 2067-2 §5.1.5 Package UID of a Track File: a basic UMID with
/// the UUID in the material number.
pub fn umid(id: Uuid) -> Vec<u8> {
    let mut v = vec![
        0x06, 0x0a, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x05, 0x01, 0x01, 0x0f, 0x20, 0x13, 0x00, 0x00,
        0x00,
    ];
    v.extend_from_slice(id.as_bytes());
    v
}

/// The key of a Generic Container essence element (ST 379-1 §7.1): the
/// GC element key prefix, then item type, element count, element type and
/// element number (bytes 13 to 16), which are also the track number.
pub fn gc_element_key(track_number: u32) -> Ul {
    let mut k = [
        0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0, 0, 0, 0,
    ];
    k[12..].copy_from_slice(&track_number.to_be_bytes());
    Ul(k)
}

/// The header metadata every preset shares, around its descriptor.
struct Skeleton<'a> {
    seed: u64,
    id: Uuid,
    name: &'a str,
    edit_rate: Rate,
    duration: u64,
    data_definition: &'a str,
    track_number: u32,
    essence_container: Ul,
    /// Descriptor with its own items; the common File Descriptor items are
    /// added here.
    descriptor: LocalSet,
    sub_descriptors: Vec<LocalSet>,
    timestamp: Timestamp,
}

const TRACK_ID: u32 = 2;

impl Skeleton<'_> {
    fn uuid(&self, label: &str) -> Uuid {
        derived_uuid(self.seed, &format!("{}/{label}", self.id))
    }

    fn build(self) -> (Vec<LocalSet>, Uuid) {
        let reg = register();
        let e = |s: &str| reg.element(s);
        let generation = self.uuid("generation");
        let ts = val::timestamp(self.timestamp);
        let rate = val::rational(self.edit_rate.num, self.edit_rate.den);
        let data_def = val::ul(reg.label(self.data_definition));

        let set = |symbol: &str, label: &str| {
            LocalSet::new(reg.set_key(symbol))
                .with(e("InstanceID"), val::uuid(self.uuid(label)))
                .with(e("LinkedGenerationID"), val::uuid(generation))
        };
        let iid = |label: &str| self.uuid(label);

        let mut sets = Vec::new();
        let preface = set("Preface", "preface")
            .with(e("FileLastModified"), ts.clone())
            .with(e("FormatVersion"), val::u16(0x0103))
            .with(e("ObjectModelVersion"), val::u32(1))
            .with(
                e("OperationalPattern"),
                val::ul(reg.label("MXFOP1aSingleItemSinglePackageUniTrackStreamInternal")),
            )
            .with(e("IdentificationList"), val::uuid_batch(&[iid("ident")]))
            .with(e("ContentStorageObject"), val::uuid(iid("storage")))
            .with(e("PrimaryPackage"), val::uuid(iid("file-package")))
            .with(
                e("EssenceContainers"),
                val::ul_batch(&[self.essence_container]),
            )
            .with(e("DescriptiveSchemes"), val::ul_batch(&[]));
        sets.push(preface);

        let ident = LocalSet::new(reg.set_key("Identification"))
            .with(e("InstanceID"), val::uuid(iid("ident")))
            .with(e("GenerationID"), val::uuid(generation))
            .with(
                e("ApplicationSupplierName"),
                val::utf16(&crate::readme::holder()),
            )
            .with(e("ApplicationName"), val::utf16("imferno-builder"))
            .with(e("ApplicationVersionString"), val::utf16("0.1.0"))
            .with(
                e("ApplicationProductID"),
                val::uuid(derived_uuid(0, "imferno-builder")),
            )
            .with(e("FileModificationDate"), ts.clone());
        sets.push(ident);

        sets.push(
            set("ContentStorage", "storage")
                .with(
                    e("Packages"),
                    val::uuid_batch(&[iid("material-package"), iid("file-package")]),
                )
                .with(
                    e("EssenceDataObjects"),
                    val::uuid_batch(&[iid("essence-data")]),
                ),
        );
        sets.push(
            set("EssenceData", "essence-data")
                .with(e("LinkedPackageID"), umid(self.id))
                .with(e("IndexStreamID"), val::u32(2))
                .with(e("EssenceStreamID"), val::u32(1)),
        );

        // Material Package: one track, a Source Clip of the file package.
        let mp_umid = self.uuid("material-package-umid");
        sets.push(
            set("MaterialPackage", "material-package")
                .with(e("PackageID"), umid(mp_umid))
                .with(e("PackageName"), val::utf16(self.name))
                .with(e("CreationTime"), ts.clone())
                .with(e("PackageLastModified"), ts.clone())
                .with(e("PackageTracks"), val::uuid_batch(&[iid("mp-track")])),
        );
        let track = |label: &str, seq: &str, number: u32| {
            set("TimelineTrack", label)
                .with(e("TrackID"), val::u32(TRACK_ID))
                .with(e("TrackName"), val::utf16(self.name))
                .with(e("EssenceTrackNumber"), val::u32(number))
                .with(e("EditRate"), rate.clone())
                .with(e("Origin"), val::i64(0))
                .with(e("TrackSegment"), val::uuid(iid(seq)))
        };
        let sequence = |label: &str, clip: &str| {
            set("Sequence", label)
                .with(e("ComponentDataDefinition"), data_def.clone())
                .with(e("ComponentLength"), val::i64(self.duration as i64))
                .with(e("ComponentObjects"), val::uuid_batch(&[iid(clip)]))
        };
        let clip = |label: &str, package: Option<Uuid>| {
            set("SourceClip", label)
                .with(e("ComponentDataDefinition"), data_def.clone())
                .with(e("ComponentLength"), val::i64(self.duration as i64))
                .with(e("StartPosition"), val::i64(0))
                .with(
                    e("SourcePackageID"),
                    package.map(umid).unwrap_or_else(|| vec![0u8; 32]),
                )
                .with(
                    e("SourceTrackID"),
                    val::u32(if package.is_some() { TRACK_ID } else { 0 }),
                )
        };
        sets.push(track("mp-track", "mp-sequence", 0));
        sets.push(sequence("mp-sequence", "mp-clip"));
        sets.push(clip("mp-clip", Some(self.id)));

        // Top-level File Package.
        sets.push(
            set("SourcePackage", "file-package")
                .with(e("PackageID"), umid(self.id))
                .with(e("PackageName"), val::utf16(self.name))
                .with(e("CreationTime"), ts.clone())
                .with(e("PackageLastModified"), ts.clone())
                .with(e("PackageTracks"), val::uuid_batch(&[iid("fp-track")]))
                .with(e("EssenceDescription"), val::uuid(iid("descriptor"))),
        );
        sets.push(track("fp-track", "fp-sequence", self.track_number));
        sets.push(sequence("fp-sequence", "fp-clip"));
        sets.push(clip("fp-clip", None));

        let mut d = self.descriptor.clone();
        // The descriptor's own SampleRate when it has one (an interlaced
        // picture: the field rate), else the edit rate.
        let sample_rate = d
            .get(&e("SampleRate"))
            .map_or_else(|| rate.clone(), |v| v.to_vec());
        d.remove(&e("SampleRate"));
        let mut common = LocalSet::new(d.key)
            .with(e("InstanceID"), val::uuid(iid("descriptor")))
            .with(e("LinkedGenerationID"), val::uuid(generation))
            .with(e("LinkedTrackID"), val::u32(TRACK_ID))
            .with(e("SampleRate"), sample_rate)
            .with(e("EssenceLength"), val::i64(self.duration as i64))
            .with(e("ContainerFormat"), val::ul(self.essence_container));
        common.items.append(&mut d.items);
        if !self.sub_descriptors.is_empty() {
            let ids: Vec<Uuid> = self
                .sub_descriptors
                .iter()
                .map(|s| {
                    Uuid::from_slice(s.get(&e("InstanceID")).expect("sub-descriptor InstanceID"))
                        .expect("16 bytes")
                })
                .collect();
            common.set(e("SubDescriptors"), val::uuid_batch(&ids));
        }
        sets.push(common);
        for mut s in self.sub_descriptors {
            s.set(e("LinkedGenerationID"), val::uuid(generation));
            sets.push(s);
        }
        (sets, generation)
    }
}

fn model(
    seed: u64,
    id: Uuid,
    header_metadata: Vec<LocalSet>,
    essence_container: Ul,
    essence: Essence,
    index: IndexTable,
    index_edit_rate: Rate,
) -> TrackFileModel {
    TrackFileModel {
        major_version: 1,
        minor_version: 3,
        kag_size: 1,
        operational_pattern: register()
            .label("MXFOP1aSingleItemSinglePackageUniTrackStreamInternal"),
        essence_containers: vec![essence_container],
        header_essence_containers: None,
        header_metadata,
        header_fill: 8192,
        header_status: PartitionStatus::ClosedComplete,
        body_status: PartitionStatus::ClosedComplete,
        footer_status: PartitionStatus::ClosedComplete,
        footer_header_metadata: true,
        body_sid: 1,
        index_sid: 2,
        essence,
        index: Some(index),
        index_placement: IndexPlacement::FollowEssence,
        footer_index_copy: false,
        index_edit_rate: (index_edit_rate.num, index_edit_rate.den),
        index_instance_id: derived_uuid(seed, &format!("{id}/index")),
        footer: true,
        random_index_pack: true,
        run_in: Vec::new(),
        generic_streams: Vec::new(),
        essence_partitions: 1,
        partition_units: Vec::new(),
        element_keys: Vec::new(),
        system_item: false,
        system_item_timecode: false,
        index_units: None,
        index_shift: None,
        second_container: 0,
        key_id: None,
    }
}

// ─── Picture ────────────────────────────────────────────────────────────────

/// Colour components and sampling of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorModel {
    /// RGB 4:4:4 (RGBA Picture Essence Descriptor).
    Rgb444,
    /// Y'CbCr 4:2:2 (CDCI Picture Essence Descriptor).
    YCbCr422,
}

/// Builder of a JPEG 2000 picture Track File.
#[derive(Debug, Clone)]
pub struct PictureBuilder {
    pub app: App,
    pub seed: u64,
    pub frames: u32,
    pub width: u32,
    pub height: u32,
    pub edit_rate: Rate,
    pub bit_depth: u8,
    pub color: ColorModel,
    /// High-throughput JPEG 2000 (ISO/IEC 15444-15), which ST 2067-21
    /// admits from 2023 on.
    pub ht: bool,
    /// An interlaced image (ST 2067-21:2020 §5.2.2.3): each frame two
    /// fields of half its height, each field one codestream (§5.5.1) in an
    /// essence element of its own, ST 422 "I1" wrapping (§6.1.1).
    /// `height` stays the frame height.
    pub interlaced: bool,
    /// Bytes of dummy tile data per frame.
    pub payload: usize,
    /// Every frame the committed title card codestream of these coding
    /// parameters instead of dummy data ([`crate::showcase`]).
    pub showcase: bool,
    /// `None`: derived from the seed.
    pub timestamp: Option<Timestamp>,
    pub role: String,
}

impl PictureBuilder {
    fn new(app: App) -> Self {
        let color = if app.imf_j2k_profiles() {
            ColorModel::Rgb444
        } else {
            ColorModel::YCbCr422
        };
        PictureBuilder {
            app,
            seed: 1,
            frames: 3,
            width: 1920,
            height: 1080,
            edit_rate: Rate::new(24, 1),
            bit_depth: 10,
            color,
            ht: false,
            interlaced: false,
            payload: 64,
            showcase: false,
            timestamp: None,
            role: "picture".into(),
        }
    }

    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }
    /// The role path the identifiers are derived under, e.g.
    /// `trackfile/0`: Track Files of one seed need distinct roles.
    pub fn role(mut self, role: impl Into<String>) -> Self {
        self.role = role.into();
        self
    }
    fn stamp(&self) -> Timestamp {
        self.timestamp
            .unwrap_or_else(|| Timestamp::from_seed(self.seed))
    }
    pub fn frames(mut self, frames: u32) -> Self {
        self.frames = frames;
        self
    }
    pub fn width(mut self, width: u32) -> Self {
        self.width = width;
        self
    }
    pub fn height(mut self, height: u32) -> Self {
        self.height = height;
        self
    }
    pub fn edit_rate(mut self, num: i32, den: i32) -> Self {
        self.edit_rate = Rate::new(num, den);
        self
    }
    pub fn bit_depth(mut self, bits: u8) -> Self {
        self.bit_depth = bits;
        self
    }
    pub fn color(mut self, color: ColorModel) -> Self {
        self.color = color;
        self
    }
    pub fn ht(mut self, ht: bool) -> Self {
        self.ht = ht;
        self
    }
    /// An interlaced image of two fields per frame, ST 422 "I1" wrapping.
    pub fn interlaced(mut self, interlaced: bool) -> Self {
        self.interlaced = interlaced;
        self
    }
    /// The height of each codestream: the frame, or for an interlaced
    /// image the field.
    fn coded_height(&self) -> u32 {
        if self.interlaced {
            self.height / 2
        } else {
            self.height
        }
    }
    /// The frames a title card you can look at ([`crate::showcase`]).
    pub fn showcase(mut self, showcase: bool) -> Self {
        self.showcase = showcase;
        self
    }

    /// The JPEG 2000 profile: its PictureCompression label symbol and Rsiz.
    fn profile(&self) -> (String, u16) {
        if self.ht {
            // ISO/IEC 15444-15 A.2: Rsiz bit 14 set.
            ("HTJ2KPictureCodingSchemeGeneric".into(), 0x4000)
        } else if self.app.imf_j2k_profiles() {
            // ISO/IEC 15444-1 IMF profiles: Rsiz 0400h (2K) or 0500h (4K)
            // with the sub-level in bits 4-7 and the main level in 0-3.
            let (main, sub) = (6u16, 3u16);
            let (family, base) = if self.width <= 2048 && self.height <= 1556 {
                ("2K", 0x0400)
            } else {
                ("4K", 0x0500)
            };
            (
                format!("J2K_{family}IMF_SingleTileLossyProfile_M{main}S{sub}"),
                base | (sub << 4) | main,
            )
        } else {
            // Broadcast Contribution Single Tile profile, level 3.
            (
                "JPEG2000BroadcastContributionSingleTileProfileLevel3".into(),
                0x0103,
            )
        }
    }

    fn levels(&self) -> u8 {
        if self.width > 2048 {
            6
        } else {
            5
        }
    }

    /// The JPEG 2000 coding parameters of the frames: for a showcase
    /// picture those of its title card codestream ([`Self::showcase_card`]).
    ///
    /// # Panics
    /// For a showcase picture of coding parameters no title card is
    /// encoded with.
    pub fn j2k(&self) -> J2kParams {
        if self.showcase {
            return self
                .showcase_card()
                .unwrap_or_else(|| panic!("{}", self.no_card()))
                .1;
        }
        self.declared_j2k()
    }

    /// The title card codestream of the coding parameters the builder
    /// declares for this picture, and its parameters.
    pub fn showcase_card(&self) -> Option<(&'static [u8], J2kParams)> {
        crate::showcase::card_for(&self.declared_j2k())
    }

    /// Why [`Self::showcase_card`] has none.
    pub fn no_card(&self) -> String {
        let what = format!(
            "{}x{} {}-bit {}{}, {}",
            self.width,
            self.height,
            self.bit_depth,
            match self.color {
                ColorModel::Rgb444 => "RGB",
                ColorModel::YCbCr422 => "YCbCr 4:2:2",
            },
            if self.ht { " HTJ2K" } else { "" },
            self.profile().0
        );
        if crate::showcase::CARDS.is_empty() {
            format!(
                "showcase picture {what}: imferno-builder is built without its showcase feature"
            )
        } else {
            format!(
                "showcase picture {what}: no title card is encoded with these coding parameters \
                 (crates/imferno-builder/showcase)"
            )
        }
    }

    /// The coding parameters the builder declares for the picture.
    fn declared_j2k(&self) -> J2kParams {
        let s = self.bit_depth - 1;
        let components = match self.color {
            ColorModel::Rgb444 => vec![(s, 1, 1); 3],
            ColorModel::YCbCr422 => vec![(s, 1, 1), (s, 2, 1), (s, 2, 1)],
        };
        J2kParams {
            rsiz: self.profile().1,
            width: self.width,
            height: self.coded_height(),
            components,
            // HT: RPCL (ST 2067-21:2026 Table H.1); otherwise CPRL.
            coding_style_default: coding_style(
                if self.ht { 0x02 } else { 0x04 },
                self.levels(),
                self.color == ColorModel::Rgb444,
                if self.ht { 0x40 } else { 0 },
            ),
            quantization_default: quantization(self.levels(), self.bit_depth),
            // Pcap15 only; Ccap15: HTIRV (bit 5) and the MAGB_P of the
            // parameter B that ST 2067-21:2023 Table I.3 gives for the bit
            // depth and the colour transform (the most 2026 Table H.3
            // recommends), which covers the magnitude bits the QCD gives
            // (the bit depth); B is those bits for a depth with no row.
            capabilities: self.ht.then(|| {
                let bits = magnitude_bits(&quantization(self.levels(), self.bit_depth));
                let rgb = self.color == ColorModel::Rgb444;
                let b = match (self.bit_depth, rgb) {
                    (8, _) => 9,
                    (10, _) => 11,
                    (12, false) => 13,
                    (12, true) => 14,
                    (16, false) => 17,
                    (16, true) => 18,
                    _ => bits,
                };
                (1u32 << 17, vec![0x0020 | magb_p(b.max(bits))])
            }),
        }
    }

    pub fn build(self) -> TrackFile {
        let reg = register();
        let e = |s: &str| reg.element(s);
        let id = derived_uuid(self.seed, &format!("{}/package", self.role));
        let name = format!("picture_{id}");
        let j2k = self.j2k();
        let max = (1u32 << self.bit_depth) - 1;
        let layout = |codes: [u8; 3]| {
            let mut v = Vec::new();
            for c in codes {
                v.extend([c, self.bit_depth]);
            }
            v.resize(16, 0);
            v
        };
        let gcd = {
            let (mut a, mut b) = (self.width, self.height);
            while b != 0 {
                (a, b) = (b, a % b);
            }
            a
        };
        // The first line of each field (ST 377-1 G.2.12): of a 1125-line
        // system (ST 274) for 1080 lines, of a 625-line one (ITU-R BT.656)
        // for 576, else the first line of a 1125-line system, field 2
        // 563 lines on. Progressive: line 42 of a 1125-line system.
        let line_map = match (self.interlaced, self.height) {
            (false, _) => (42, 0),
            (true, 576) => (23, 336),
            (true, _) => (21, 584),
        };
        let symbol = match self.color {
            ColorModel::Rgb444 => "RGBADescriptor",
            ColorModel::YCbCr422 => "CDCIDescriptor",
        };
        let mut d = LocalSet::new(reg.set_key(symbol))
            .with(
                e("PictureCompression"),
                val::ul(reg.label(&self.profile().0)),
            )
            // ST 377-1 G.2.1: FULL_FRAME 00h, SEPARATE_FIELDS 01h, whose
            // stored, sampled and display rectangles are those of a field.
            .with(e("FrameLayout"), val::u8(u8::from(self.interlaced)))
            .with(e("StoredWidth"), val::u32(self.width))
            .with(e("StoredHeight"), val::u32(self.coded_height()))
            .with(e("SampledWidth"), val::u32(self.width))
            .with(e("SampledHeight"), val::u32(self.coded_height()))
            .with(e("SampledXOffset"), val::i32(0))
            .with(e("SampledYOffset"), val::i32(0))
            .with(e("DisplayWidth"), val::u32(self.width))
            .with(e("DisplayHeight"), val::u32(self.coded_height()))
            .with(e("DisplayXOffset"), val::i32(0))
            .with(e("DisplayYOffset"), val::i32(0))
            .with(
                e("ImageAspectRatio"),
                val::rational((self.width / gcd) as i32, (self.height / gcd) as i32),
            )
            .with(
                e("VideoLineMap"),
                val::batch(&[val::i32(line_map.0), val::i32(line_map.1)], 4),
            )
            .with(
                e("ColorPrimaries"),
                val::ul(reg.label("ColorPrimaries_ITU709")),
            )
            .with(
                e("TransferCharacteristic"),
                val::ul(reg.label("TransferCharacteristic_ITU709")),
            );
        // ST 2067-20 §6.1.2.1.1 and ST 2067-21:2020 §6.2.1 list
        // DisplayF2Offset among the items of every image descriptor;
        // ST 2067-21:2023 and 2026 ask progressive images not to carry it.
        if self.interlaced
            || !matches!(
                self.app,
                App::App2E(crate::App2E::V2023 | crate::App2E::V2026)
            )
        {
            d.set(e("DisplayF2Offset"), val::i32(0));
        }
        if self.interlaced {
            // ST 377-1 G.2.10: 1, the first field the first in time.
            d.set(e("FieldDominance"), val::u8(1));
            // ST 422:2014 Table A.1 (I1) and ST 377-1 G.2.2: the rate of the
            // stored rectangles, here fields, twice the frame rate.
            d.set(
                e("SampleRate"),
                val::rational(self.edit_rate.num * 2, self.edit_rate.den),
            );
        }
        let j2c_layout = match self.color {
            ColorModel::Rgb444 => {
                d.set(e("PixelLayout"), layout(*b"RGB"));
                d.set(e("ComponentMaxRef"), val::u32(max));
                d.set(e("ComponentMinRef"), val::u32(0));
                d.set(e("ScanningDirection"), val::u8(0));
                layout(*b"RGB")
            }
            ColorModel::YCbCr422 => {
                let black = 16u32 << (self.bit_depth - 8);
                let white = 235u32 << (self.bit_depth - 8);
                let chroma = 240u32 << (self.bit_depth - 8);
                d.set(
                    e("CodingEquations"),
                    val::ul(reg.label("CodingEquations_ITU709")),
                );
                d.set(e("ComponentDepth"), val::u32(u32::from(self.bit_depth)));
                d.set(e("HorizontalSubsampling"), val::u32(2));
                d.set(e("VerticalSubsampling"), val::u32(1));
                d.set(e("ColorSiting"), val::u8(0));
                d.set(e("BlackRefLevel"), val::u32(black));
                d.set(e("WhiteRefLevel"), val::u32(white));
                d.set(e("ColorRange"), val::u32(chroma - black + 1));
                layout(*b"YUV")
            }
        };
        let skeleton_uuid = |label: &str| derived_uuid(self.seed, &format!("{id}/{label}"));
        let sub = LocalSet::new(reg.set_key("JPEG2000SubDescriptor"))
            .with(e("InstanceID"), val::uuid(skeleton_uuid("j2k-sub")))
            .with(e("Rsiz"), val::u16(j2k.rsiz))
            .with(e("Xsiz"), val::u32(self.width))
            .with(e("Ysiz"), val::u32(self.coded_height()))
            .with(e("XOsiz"), val::u32(0))
            .with(e("YOsiz"), val::u32(0))
            .with(e("XTsiz"), val::u32(self.width))
            .with(e("YTsiz"), val::u32(self.coded_height()))
            .with(e("XTOsiz"), val::u32(0))
            .with(e("YTOsiz"), val::u32(0))
            .with(e("Csiz"), val::u16(j2k.components.len() as u16))
            .with(e("PictureComponentSizing"), j2k.component_sizing())
            .with(e("CodingStyleDefault"), j2k.coding_style_default.clone())
            .with(e("QuantizationDefault"), j2k.quantization_default.clone())
            .with(e("J2CLayout"), j2c_layout);
        let mut sub = sub;
        if let Some(caps) = j2k.extended_capabilities() {
            sub.set(e("J2KExtendedCapabilities"), caps);
        }

        // ST 422 picture element: item 15h, element 08h. "I1" (§6.1.1.3):
        // the two fields are a pair of elements of one number, counted
        // twice in the Essence Element Count.
        let (track_number, container, wrapping) = if self.interlaced {
            (
                0x1502_0801,
                reg.label("MXFGCI1InterlacedFrame1FieldKLV"),
                Wrapping::Interlaced,
            )
        } else {
            (
                0x1501_0801,
                reg.label("MXFGCP1FrameWrappedPictureElement"),
                Wrapping::Frame,
            )
        };
        let (sets, _) = Skeleton {
            seed: self.seed,
            id,
            name: &name,
            edit_rate: self.edit_rate,
            duration: u64::from(self.frames),
            data_definition: "PictureEssenceTrack",
            track_number,
            essence_container: container,
            descriptor: d,
            sub_descriptors: vec![sub],
            timestamp: self.stamp(),
        }
        .build();
        let comment = crate::readme::essence_provenance(&self.role);
        let frames = match self.showcase_card().filter(|_| self.showcase) {
            // The same title card every frame.
            Some((card, _)) => {
                let frame = crate::j2k::with_comment(card, &comment).expect("a main header");
                vec![frame; self.frames as usize]
            }
            // Interlaced: the first, then the second field of each frame.
            None if self.interlaced => (0..self.frames * 2)
                .map(|k| {
                    let (i, f) = (k / 2, k % 2 + 1);
                    let salt =
                        derived_uuid(self.seed, &format!("{}/frame/{i}/field/{f}", self.role));
                    j2k.codestream(self.payload, salt.as_bytes()[0], &comment)
                })
                .collect(),
            None => (0..self.frames)
                .map(|i| {
                    let salt = derived_uuid(self.seed, &format!("{}/frame/{i}", self.role));
                    j2k.codestream(self.payload, salt.as_bytes()[0], &comment)
                })
                .collect(),
        };
        let essence = Essence {
            key: gc_element_key(track_number),
            wrapping,
            elements: frames,
            length: BerLength::Fixed(4),
        };
        TrackFile {
            seed: self.seed,
            role: self.role.clone(),
            kind: EssenceKind::Picture,
            id,
            edit_rate: self.edit_rate,
            duration: u64::from(self.frames),
            model: model(
                self.seed,
                id,
                sets,
                container,
                essence,
                IndexTable::Vbr {
                    flags: 0x80,
                    delta_entry: true,
                },
                self.edit_rate,
            ),
            file_name: format!("{name}.mxf"),
            klv_ops: Vec::new(),
            content: None,
        }
    }
}

// ─── Audio ──────────────────────────────────────────────────────────────────

/// Builder of a PCM audio Track File.
#[derive(Debug, Clone)]
pub struct AudioBuilder {
    pub seed: u64,
    pub sample_rate: u32,
    pub channels: u16,
    pub bits: u16,
    /// Duration in samples.
    pub samples: u64,
    pub language: String,
    /// The edit rate of the picture the audio syncs to: the Reference Image
    /// Edit Rate item (ST 2067-2:2013 and 2016 Annex F, 2020 Annex E).
    pub reference_image_edit_rate: Rate,
    /// The Reference Audio Alignment Level item, dBFS (same annexes).
    pub reference_audio_alignment_level: i8,
    /// An ADM Audio Track File (ST 2067-204): the Channel Assignment of
    /// the ADM labeling framework and no MCA labels of ST 377-4.
    pub adm: bool,
    /// A tone burst per channel, one channel after the other, instead of
    /// silence ([`crate::showcase::pcm`]).
    pub showcase: bool,
    /// `None`: derived from the seed.
    pub timestamp: Option<Timestamp>,
    pub role: String,
}

/// The AudioLabelingFrameworkADMContent label of ST 2131:2026-05 (its
/// label table; the SMPTE Labels register imferno embeds predates it).
pub const ADM_CONTENT_FRAMEWORK: Ul = Ul([
    0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x0d, 0x04, 0x02, 0x02, 0x10, 0x05, 0x01, 0x00, 0x00,
]);

impl AudioBuilder {
    fn new(sample_rate: u32, channels: u16) -> Self {
        AudioBuilder {
            seed: 1,
            sample_rate,
            channels,
            bits: 24,
            samples: u64::from(sample_rate) / 8,
            language: "en".into(),
            reference_image_edit_rate: Rate::new(24, 1),
            reference_audio_alignment_level: -20,
            adm: false,
            showcase: false,
            timestamp: None,
            role: "audio".into(),
        }
    }

    /// An ADM Audio Track File (ST 2067-204:2026-05 §5.1, §5.4.1): Channel
    /// Assignment AudioLabelingFrameworkADMContent, no Audio Channel or
    /// Soundfield Group Label SubDescriptors. The ST 2131 SubDescriptors
    /// and RIFF chunks are not written: the SMPTE registers imferno embeds
    /// do not define them.
    pub fn adm(mut self, adm: bool) -> Self {
        self.adm = adm;
        self
    }

    /// A tone burst per channel you can hear ([`crate::showcase::pcm`]).
    pub fn showcase(mut self, showcase: bool) -> Self {
        self.showcase = showcase;
        self
    }

    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }
    /// The role path the identifiers are derived under, e.g.
    /// `trackfile/0`: Track Files of one seed need distinct roles.
    pub fn role(mut self, role: impl Into<String>) -> Self {
        self.role = role.into();
        self
    }
    fn stamp(&self) -> Timestamp {
        self.timestamp
            .unwrap_or_else(|| Timestamp::from_seed(self.seed))
    }
    pub fn samples(mut self, samples: u64) -> Self {
        self.samples = samples;
        self
    }
    /// The duration of `frames` frames at 24 fps.
    pub fn frames(self, frames: u64) -> Self {
        self.frames_at(frames, Rate::new(24, 1))
    }
    /// The duration of `frames` frames at `rate`.
    pub fn frames_at(mut self, frames: u64, rate: Rate) -> Self {
        self.reference_image_edit_rate = rate;
        self.samples = frames * u64::from(self.sample_rate) * rate.den as u64 / rate.num as u64;
        self
    }
    pub fn bits(mut self, bits: u16) -> Self {
        self.bits = bits;
        self
    }
    pub fn language(mut self, tag: &str) -> Self {
        self.language = tag.into();
        self
    }
    pub fn build(self) -> TrackFile {
        let reg = register();
        let e = |s: &str| reg.element(s);
        let id = derived_uuid(self.seed, &format!("{}/package", self.role));
        let name = format!("{}_{id}", if self.adm { "adm" } else { "audio" });
        let block_align = self.channels * self.bits.div_ceil(8);
        let rate = Rate::new(self.sample_rate as i32, 1);
        let mut d = LocalSet::new(reg.set_key("WAVEPCMDescriptor"))
            .with(e("AudioSampleRate"), val::rational(rate.num, 1))
            .with(e("Locked"), val::bool(true))
            .with(e("ChannelCount"), val::u32(u32::from(self.channels)))
            .with(e("QuantizationBits"), val::u32(u32::from(self.bits)))
            .with(e("BlockAlign"), val::u16(block_align))
            .with(
                e("AverageBytesPerSecond"),
                val::u32(self.sample_rate * u32::from(block_align)),
            )
            .with(
                e("ChannelAssignment"),
                val::ul(if self.adm {
                    ADM_CONTENT_FRAMEWORK
                } else {
                    reg.label("SMPTEST20672ApplicationOfTheMXFMultichannelAudioFramework")
                }),
            );
        // ST 2067-2 §5.3.5 Table 6, every edition: 2013 has the Reference
        // Image Edit Rate present and equal to the Composition Edit Rate,
        // 2016 and 2020 have both items "should be present".
        let r = self.reference_image_edit_rate;
        d.set(e("ReferenceImageEditRate"), val::rational(r.num, r.den));
        d.set(
            e("ReferenceAudioAlignmentLevel"),
            vec![self.reference_audio_alignment_level as u8],
        );

        let mut subs = Vec::new();
        if !self.adm {
            let (group, group_symbol, group_name, channels): (
                &str,
                &str,
                &str,
                Vec<(&str, &str, &str)>,
            ) = match self.channels {
                2 => (
                    "SMPTEST20678StandardStereo",
                    "sgST",
                    "Standard Stereo",
                    vec![
                        ("LeftAudioChannel", "chL", "Left"),
                        ("RightAudioChannel", "chR", "Right"),
                    ],
                ),
                6 => (
                    "_51SoundfieldGroup",
                    "sg51",
                    "5.1",
                    vec![
                        ("LeftAudioChannel", "chL", "Left"),
                        ("RightAudioChannel", "chR", "Right"),
                        ("CenterAudioChannel", "chC", "Center"),
                        ("LFEAudioChannel", "chLFE", "LFE"),
                        ("LeftSurroundAudioChannel", "chLs", "Left Surround"),
                        ("RightSurroundAudioChannel", "chRs", "Right Surround"),
                    ],
                ),
                n => panic!("audio_pcm: {n} channels; 2 (stereo) and 6 (5.1) are written"),
            };
            let u = |label: &str| derived_uuid(self.seed, &format!("{id}/{label}"));
            let group_link = u("sg-link");
            let sg = LocalSet::new(reg.set_key("SoundfieldGroupLabelSubDescriptor"))
                .with(e("InstanceID"), val::uuid(u("sg")))
                .with(e("MCALabelDictionaryID"), val::ul(reg.label(group)))
                .with(e("MCALinkID"), val::uuid(group_link))
                .with(e("MCATagSymbol"), val::utf16(group_symbol))
                .with(e("MCATagName"), val::utf16(group_name))
                .with(
                    e("RFC5646SpokenLanguage"),
                    self.language.as_bytes().to_vec(),
                )
                // ST 2067-2 §5.3.6.5 Table 7.
                .with(e("MCATitle"), val::utf16("imferno-builder"))
                .with(e("MCATitleVersion"), val::utf16("1"))
                .with(e("MCAAudioContentKind"), val::utf16("PRM"))
                .with(e("MCAAudioElementKind"), val::utf16("FCMP"));
            for (i, (label, symbol, tag_name)) in channels.iter().enumerate() {
                subs.push(
                    LocalSet::new(reg.set_key("AudioChannelLabelSubDescriptor"))
                        .with(e("InstanceID"), val::uuid(u(&format!("ch{i}"))))
                        .with(e("MCALabelDictionaryID"), val::ul(reg.label(label)))
                        .with(e("MCALinkID"), val::uuid(u(&format!("ch{i}-link"))))
                        .with(e("MCATagSymbol"), val::utf16(symbol))
                        .with(e("MCATagName"), val::utf16(tag_name))
                        .with(e("MCAChannelID"), val::u32(i as u32 + 1))
                        .with(e("SoundfieldGroupLinkID"), val::uuid(group_link)),
                );
            }
            subs.push(sg);
        }

        // ST 382 clip-wrapped BWF element: item 16h, element 02h.
        let track_number = 0x1601_0201;
        let container = reg.label("MXFGCClipWrappedBroadcastWaveAudioData");
        let (sets, _) = Skeleton {
            seed: self.seed,
            id,
            name: &name,
            edit_rate: rate,
            duration: self.samples,
            data_definition: "SoundEssenceTrack",
            track_number,
            essence_container: container,
            descriptor: d,
            sub_descriptors: subs,
            timestamp: self.stamp(),
        }
        .build();
        let essence = Essence {
            key: gc_element_key(track_number),
            wrapping: Wrapping::Clip,
            elements: vec![if self.showcase {
                // 5.1 has its LFE channel fourth.
                let lfe = (self.channels == 6 && !self.adm).then_some(3);
                crate::showcase::pcm(
                    self.samples,
                    self.sample_rate,
                    self.channels,
                    self.bits,
                    lfe,
                )
            } else {
                vec![0u8; (self.samples * u64::from(block_align)) as usize]
            }],
            // ST 382 §6.5.5: the length of a clip-wrapped wave element is
            // 8-byte BER long form.
            length: BerLength::Fixed(8),
        };
        TrackFile {
            seed: self.seed,
            role: self.role.clone(),
            kind: if self.adm {
                EssenceKind::Adm
            } else {
                EssenceKind::Audio
            },
            id,
            edit_rate: rate,
            duration: self.samples,
            model: model(
                self.seed,
                id,
                sets,
                container,
                essence,
                IndexTable::Cbr {
                    edit_unit_byte_count: u32::from(block_align),
                },
                rate,
            ),
            file_name: format!("{name}.mxf"),
            klv_ops: Vec::new(),
            content: None,
        }
    }
}

// ─── Timed text ─────────────────────────────────────────────────────────────

/// The IMSC1 text profile designator (ST 2067-2 §5.4).
pub const IMSC1_TEXT: &str = "http://www.w3.org/ns/ttml/profile/imsc1/text";

/// The SMPTE-TT profile designator (ST 2052-1:2010 §5.8), which the
/// document of an ST 2067-2:2013 Track File references.
pub const SMPTE_TT_FULL: &str =
    "http://www.smpte-ra.org/schemas/2052-1/2010/profiles/smpte-tt-full";

/// The font of a timed text font resource: Monoid Regular 0.61 by Andreas
/// Larsen, an OpenType font (TrueType outlines), used under the MIT License
/// (`fonts/LICENSE-Monoid.txt`). Carried unmodified.
pub const FONT: &[u8] = include_bytes!("../fonts/Monoid-Regular.ttf");

/// The text and background colours of the subtitle of the default
/// document: the brand orange of "Imferno testing materials.", the text
/// colour of the rest, on the dark background of the imferno site.
pub const SUBTITLE_COLORS: (&str, &str, &str) = ("#f97316", "#dfdfd6", "#121212");

/// Builder of an IMSC1 timed text Track File.
#[derive(Debug, Clone)]
pub struct TimedTextBuilder {
    pub seed: u64,
    pub frames: u64,
    pub edit_rate: Rate,
    pub language: String,
    /// The TTML document; `None` writes a one-subtitle document that ends
    /// within the duration.
    pub document: Option<String>,
    pub core: Core,
    /// `None`: derived from the seed.
    pub timestamp: Option<Timestamp>,
    pub role: String,
}

impl TimedTextBuilder {
    fn new() -> Self {
        TimedTextBuilder {
            seed: 1,
            frames: 3,
            edit_rate: Rate::new(24, 1),
            language: "en".into(),
            document: None,
            core: Core::V2020,
            timestamp: None,
            role: "timed-text".into(),
        }
    }

    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }
    /// The role path the identifiers are derived under, e.g.
    /// `trackfile/0`: Track Files of one seed need distinct roles.
    pub fn role(mut self, role: impl Into<String>) -> Self {
        self.role = role.into();
        self
    }
    fn stamp(&self) -> Timestamp {
        self.timestamp
            .unwrap_or_else(|| Timestamp::from_seed(self.seed))
    }
    pub fn frames(mut self, frames: u64) -> Self {
        self.frames = frames;
        self
    }
    pub fn edit_rate(mut self, num: i32, den: i32) -> Self {
        self.edit_rate = Rate::new(num, den);
        self
    }
    /// The Core Constraints edition the document is written for.
    pub fn core(mut self, core: Core) -> Self {
        self.core = core;
        self
    }
    /// The Core Constraints edition of `app`.
    pub fn for_app(self, app: App) -> Self {
        self.core(app.core())
    }
    /// The ResourceID of the descriptor.
    pub fn resource_id(&self) -> Uuid {
        derived_uuid(self.seed, &format!("{}/resource", self.id()))
    }
    fn id(&self) -> Uuid {
        derived_uuid(self.seed, &format!("{}/package", self.role))
    }
    pub fn document(mut self, ttml: impl Into<String>) -> Self {
        self.document = Some(ttml.into());
        self
    }

    /// The default document: one paragraph from 0 to the last frame that
    /// shows the provenance of the Track File
    /// ([`crate::readme::essence_provenance`]), which its head also carries
    /// as ttm:desc and ttm:copyright metadata. For ST 2067-2:2013 the head
    /// carries the TimedTextResourceID (§5.4.3) too, and the document, a
    /// SMPTE-TT one (§5.4.2), references the SMPTE-TT profile (ST 2052-1
    /// §5.8) instead of the IMSC1 Text Profile.
    pub fn default_document(&self) -> String {
        // TTML1 §12.1.3 and §12.1.4 document metadata (IMSC #metadata):
        // where the document comes from, after the TimedTextResourceID.
        // Roles and the repository URL hold no character XML escapes.
        let provenance = format!(
            "<ttm:desc>{}</ttm:desc><ttm:copyright>{}</ttm:copyright>",
            crate::readme::essence_provenance(&self.role),
            crate::readme::essence_copyright(),
        );
        let resource_id = if self.core == Core::V2013 {
            format!(
                "<TimedTextResourceID xmlns=\"{}\">urn:uuid:{}</TimedTextResourceID>",
                Core::V2013.namespace(),
                self.resource_id()
            )
        } else {
            String::new()
        };
        let head = format!("<head><metadata>{resource_id}{provenance}</metadata></head>");
        // The copyright, shown on two lines: "Imferno testing materials." in
        // the brand colour, the rest in the text colour, the repository on
        // the second line. The format and role stay in the metadata only.
        // The paragraph sets its line height, as the IMSC Text Profile
        // recommends (IMSC 1.0 §7.4, IMSC 1.1 §8.4.6).
        let shown = crate::readme::essence_copyright();
        let (opening, rest) = shown.split_at(crate::readme::ESSENCE_OPENING.len());
        let rest = rest.replacen(
            &format!(" {}", crate::readme::REPOSITORY),
            &format!("<br/>{}", crate::readme::REPOSITORY),
            1,
        );
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<tt xmlns=\"http://www.w3.org/ns/ttml\" xmlns:ttp=\"http://www.w3.org/ns/ttml#parameter\" \
xmlns:tts=\"http://www.w3.org/ns/ttml#styling\" \
xmlns:ttm=\"http://www.w3.org/ns/ttml#metadata\" \
ttp:profile=\"{profile}\" ttp:timeBase=\"media\" ttp:frameRate=\"{fr}\" {mult}xml:lang=\"{lang}\">\n\
{head}\n<body><div><p begin=\"0f\" end=\"{end}f\" tts:color=\"{text}\" tts:backgroundColor=\"{background}\" tts:lineHeight=\"125%\">\
<span tts:color=\"{brand}\">{opening}</span>{rest}</p></div></body>\n</tt>\n",
            fr = (self.edit_rate.num + self.edit_rate.den - 1) / self.edit_rate.den,
            mult = if self.edit_rate.den == 1 {
                String::new()
            } else {
                "ttp:frameRateMultiplier=\"1000 1001\" ".to_string()
            },
            profile = if self.core == Core::V2013 {
                SMPTE_TT_FULL
            } else {
                IMSC1_TEXT
            },
            lang = self.language,
            end = self.frames,
            brand = SUBTITLE_COLORS.0,
            text = SUBTITLE_COLORS.1,
            background = SUBTITLE_COLORS.2,
            opening = opening,
            rest = rest,
        )
    }

    pub fn build(self) -> TrackFile {
        let reg = register();
        let e = |s: &str| reg.element(s);
        let id = self.id();
        let name = format!("timed_text_{id}");
        let doc = self
            .document
            .clone()
            .unwrap_or_else(|| self.default_document());
        let d = LocalSet::new(reg.set_key("DCTimedTextDescriptor"))
            .with(e("ResourceID"), val::uuid(self.resource_id()))
            .with(e("UCSEncoding"), val::utf16("UTF-8"))
            .with(e("NamespaceURI"), val::utf16(IMSC1_TEXT))
            .with(e("RFC5646LanguageTagList"), val::utf16(&self.language));
        // ST 429-5 clip-wrapped timed text element: item 17h, element 0Bh.
        let track_number = 0x1701_0b01;
        let container = reg.label("MXFGCDCinemaTimedTextStream");
        let (sets, _) = Skeleton {
            seed: self.seed,
            id,
            name: &name,
            edit_rate: self.edit_rate,
            duration: self.frames,
            data_definition: "DataEssenceTrack",
            track_number,
            essence_container: container,
            descriptor: d,
            sub_descriptors: Vec::new(),
            timestamp: self.stamp(),
        }
        .build();
        let essence = Essence {
            key: gc_element_key(track_number),
            wrapping: Wrapping::Clip,
            elements: vec![doc.into_bytes()],
            length: BerLength::Fixed(4),
        };
        // ST 429-5 §7.2: one index entry, an empty DeltaEntryArray; §11.6:
        // the Index Table Segment in the Footer Partition. ST 2067-5 §5.1.5
        // has each partition hold one kind of data, so this footer carries
        // the index copy and no copy of the header metadata.
        let mut model = model(
            self.seed,
            id,
            sets,
            container,
            essence,
            IndexTable::Vbr {
                flags: 0x80,
                delta_entry: false,
            },
            self.edit_rate,
        );
        model.footer_index_copy = true;
        model.footer_header_metadata = false;
        TrackFile {
            seed: self.seed,
            role: self.role.clone(),
            kind: EssenceKind::TimedText,
            id,
            edit_rate: self.edit_rate,
            duration: self.frames,
            model,
            file_name: format!("{name}.mxf"),
            klv_ops: Vec::new(),
            content: None,
        }
    }
}

// ─── Ancillary data ─────────────────────────────────────────────────────────

/// Builder of an Ancillary Data Track File (ST 2067-2 §5.5): ST 436-1 ANC
/// data, frame-wrapped, one ANC element per edit unit. The elements of a
/// plain one hold no packets; those of a CDP Track File (§5.6) one ST
/// 334-1 caption packet each (see [`cdp_anc_element`]).
#[derive(Debug, Clone)]
pub struct AncBuilder {
    pub seed: u64,
    pub frames: u64,
    pub edit_rate: Rate,
    /// Played by a CDPSequence (ST 2067-2 §5.6): the same file.
    pub cdp: bool,
    /// `None`: derived from the seed.
    pub timestamp: Option<Timestamp>,
    pub role: String,
}

impl TrackFile {
    /// A frame-wrapped Ancillary Data Track File.
    pub fn ancillary() -> AncBuilder {
        AncBuilder {
            seed: 1,
            frames: 3,
            edit_rate: Rate::new(24, 1),
            cdp: false,
            timestamp: None,
            role: "anc".into(),
        }
    }
}

impl AncBuilder {
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }
    pub fn role(mut self, role: impl Into<String>) -> Self {
        self.role = role.into();
        self
    }
    pub fn frames(mut self, frames: u64) -> Self {
        self.frames = frames;
        self
    }
    pub fn edit_rate(mut self, num: i32, den: i32) -> Self {
        self.edit_rate = Rate::new(num, den);
        self
    }
    pub fn cdp(mut self, cdp: bool) -> Self {
        self.cdp = cdp;
        self
    }

    pub fn build(self) -> TrackFile {
        let reg = register();
        let id = derived_uuid(self.seed, &format!("{}/package", self.role));
        let name = format!("anc_{id}");
        let d = LocalSet::new(reg.set_key("ANCDataDescriptor"));
        // ST 436-1 frame-wrapped ANC data element: item 17h, element 02h.
        let track_number = 0x1701_0201;
        let container = reg.label("MXFGCGenericANCDataMappingUndefinedPayload");
        let stamp = self
            .timestamp
            .unwrap_or_else(|| Timestamp::from_seed(self.seed));
        let (sets, _) = Skeleton {
            seed: self.seed,
            id,
            name: &name,
            edit_rate: self.edit_rate,
            duration: self.frames,
            data_definition: "DataEssenceTrack",
            track_number,
            essence_container: container,
            descriptor: d,
            sub_descriptors: Vec::new(),
            timestamp: stamp,
        }
        .build();
        let essence = Essence {
            key: gc_element_key(track_number),
            wrapping: Wrapping::Frame,
            // ST 436-1: the ANC element of a frame; without CDP packets,
            // NumberOfPackets 0.
            elements: (0..self.frames)
                .map(|n| {
                    if self.cdp {
                        cdp_anc_element(self.edit_rate, n as u16)
                    } else {
                        vec![0u8, 0u8]
                    }
                })
                .collect(),
            length: BerLength::Fixed(4),
        };
        TrackFile {
            seed: self.seed,
            role: self.role.clone(),
            kind: if self.cdp {
                EssenceKind::Cdp
            } else {
                EssenceKind::Anc
            },
            id,
            edit_rate: self.edit_rate,
            duration: self.frames,
            model: model(
                self.seed,
                id,
                sets,
                container,
                essence,
                IndexTable::Vbr {
                    flags: 0x80,
                    delta_entry: true,
                },
                self.edit_rate,
            ),
            file_name: format!("{name}.mxf"),
            klv_ops: Vec::new(),
            content: None,
        }
    }
}

/// The ST 436-1 ANC element (Table 7) of one frame of a CDP Track File
/// (ST 2067-2 §5.6): one VANC packet of 8-bit luma samples on line 9,
/// DID 61h and SDID 01h (ST 334-1 Table 1), whose user data words are a
/// caption distribution packet of a header and a footer only (ST 334-2
/// §5: identifier 9669h, length, frame rate, flags, sequence counter;
/// footer 74h, the counter, the checksum that makes the bytes sum to
/// zero). The payload array is padded with zeros to four bytes (ST 436-1
/// Annex B).
pub fn cdp_anc_element(rate: Rate, counter: u16) -> Vec<u8> {
    // ST 334-2 Table 3: cdp_frame_rate.
    let fps = (rate.num + rate.den - 1) / rate.den.max(1);
    let code: u8 = match (fps, rate.den) {
        (24, 1001) => 1,
        (24, _) => 2,
        (25, _) => 3,
        (30, 1001) => 4,
        (30, _) => 5,
        (50, _) => 6,
        (60, 1001) => 7,
        _ => 8,
    };
    let [hi, lo] = counter.to_be_bytes();
    let mut cdp = vec![
        0x96,
        0x69,
        0,
        (code << 4) | 0x0f,
        0x01,
        hi,
        lo,
        0x74,
        hi,
        lo,
    ];
    cdp[2] = cdp.len() as u8 + 1;
    let sum = cdp.iter().fold(0u8, |a, b| a.wrapping_add(*b));
    cdp.push(0u8.wrapping_sub(sum));
    let mut samples = vec![0x61, 0x01, cdp.len() as u8];
    samples.extend_from_slice(&cdp);
    let mut array = samples.clone();
    array.resize(samples.len().next_multiple_of(4), 0);
    let mut e = Vec::new();
    e.extend_from_slice(&1u16.to_be_bytes()); // Number of ANC packets
    e.extend_from_slice(&9u16.to_be_bytes()); // Line Number
    e.push(0x04); // Wrapping Type: VANC progressive frame
    e.push(0x04); // Payload Sample Coding: 8-bit luma
    e.extend_from_slice(&(samples.len() as u16).to_be_bytes());
    e.extend_from_slice(&(array.len() as u32).to_be_bytes());
    e.extend_from_slice(&1u32.to_be_bytes()); // Payload Array Element Length
    e.extend_from_slice(&array);
    e
}

// ─── MPEG video ──────────────────────────────────────────────────────────────

/// Builder of a frame-wrapped MPEG-2 video Track File (ST 381-1): an
/// MPEG Video Descriptor with every item ST 2067-5 §5.3 lists, over dummy
/// frames (a sequence header, a GOP header and a picture start code each,
/// then zeros), which no check decodes.
#[derive(Debug, Clone)]
pub struct MpegBuilder {
    pub seed: u64,
    pub frames: u64,
    pub edit_rate: Rate,
    /// `None`: derived from the seed.
    pub timestamp: Option<Timestamp>,
    pub role: String,
}

impl TrackFile {
    /// A frame-wrapped MPEG-2 video Track File, 1920x1080 MP@HL I-frames.
    pub fn mpeg_video() -> MpegBuilder {
        MpegBuilder {
            seed: 1,
            frames: 3,
            edit_rate: Rate::new(24, 1),
            timestamp: None,
            role: "mpeg".into(),
        }
    }
}

impl MpegBuilder {
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }
    pub fn role(mut self, role: impl Into<String>) -> Self {
        self.role = role.into();
        self
    }
    pub fn frames(mut self, frames: u64) -> Self {
        self.frames = frames;
        self
    }
    pub fn edit_rate(mut self, num: i32, den: i32) -> Self {
        self.edit_rate = Rate::new(num, den);
        self
    }

    pub fn build(self) -> TrackFile {
        let reg = register();
        let e = |s: &str| reg.element(s);
        let id = derived_uuid(self.seed, &format!("{}/package", self.role));
        let name = format!("mpeg_{id}");
        let (width, height) = (1920u32, 1080u32);
        // 8-bit 4:2:0, as MP@HL codes it.
        let d = LocalSet::new(reg.set_key("MPEGVideoDescriptor"))
            .with(
                e("PictureCompression"),
                val::ul(reg.label("MPEG2MPHLIFrame")),
            )
            .with(e("FrameLayout"), val::u8(0))
            .with(e("StoredWidth"), val::u32(width))
            .with(e("StoredHeight"), val::u32(height))
            .with(e("DisplayWidth"), val::u32(width))
            .with(e("DisplayHeight"), val::u32(height))
            .with(e("ImageAspectRatio"), val::rational(16, 9))
            .with(
                e("VideoLineMap"),
                val::batch(&[val::i32(42), val::i32(0)], 4),
            )
            .with(
                e("ColorPrimaries"),
                val::ul(reg.label("ColorPrimaries_ITU709")),
            )
            .with(
                e("TransferCharacteristic"),
                val::ul(reg.label("TransferCharacteristic_ITU709")),
            )
            .with(
                e("CodingEquations"),
                val::ul(reg.label("CodingEquations_ITU709")),
            )
            .with(e("ComponentDepth"), val::u32(8))
            .with(e("HorizontalSubsampling"), val::u32(2))
            .with(e("VerticalSubsampling"), val::u32(2))
            .with(e("ColorSiting"), val::u8(0))
            .with(e("BlackRefLevel"), val::u32(16))
            .with(e("WhiteRefLevel"), val::u32(235))
            .with(e("ColorRange"), val::u32(225))
            // I-frames only: a closed GOP of one picture each.
            .with(e("SingleSequence"), val::bool(true))
            .with(e("ConstantBPictureCount"), val::bool(true))
            .with(e("CodedContentScanning"), val::u8(1))
            .with(e("LowDelay"), val::bool(false))
            .with(e("ClosedGOP"), val::bool(true))
            .with(e("IdenticalGOP"), val::bool(true))
            .with(e("MaxGOP"), val::u16(1))
            .with(e("MaxBPictureCount"), val::u16(0))
            .with(e("BitRate"), val::u32(80_000_000))
            // ISO/IEC 13818-2 Table 8-3: Main profile (4), High level (4).
            .with(e("ProfileAndLevel"), val::u8(0x44));
        // ST 381-1 picture element: item 15h, element 05h (frame-wrapped).
        let track_number = 0x1501_0501;
        let container = reg.label("MXFGCFrameWrappedMPEGESVideoStream0SID");
        let stamp = self
            .timestamp
            .unwrap_or_else(|| Timestamp::from_seed(self.seed));
        let (sets, _) = Skeleton {
            seed: self.seed,
            id,
            name: &name,
            edit_rate: self.edit_rate,
            duration: self.frames,
            data_definition: "PictureEssenceTrack",
            track_number,
            essence_container: container,
            descriptor: d,
            sub_descriptors: Vec::new(),
            timestamp: stamp,
        }
        .build();
        let frame = {
            let mut f = Vec::new();
            for code in [0xb3u8, 0xb8, 0x00] {
                f.extend_from_slice(&[0, 0, 1, code]);
                f.extend_from_slice(&[0; 12]);
            }
            f
        };
        let essence = Essence {
            key: gc_element_key(track_number),
            wrapping: Wrapping::Frame,
            elements: vec![frame; self.frames as usize],
            length: BerLength::Fixed(4),
        };
        TrackFile {
            seed: self.seed,
            role: self.role.clone(),
            kind: EssenceKind::Mpeg,
            id,
            edit_rate: self.edit_rate,
            duration: self.frames,
            model: model(
                self.seed,
                id,
                sets,
                container,
                essence,
                IndexTable::Vbr {
                    flags: 0x80,
                    delta_entry: true,
                },
                self.edit_rate,
            ),
            file_name: format!("{name}.mxf"),
            klv_ops: Vec::new(),
            content: None,
        }
    }
}

// ─── Timed text Ancillary Resources ──────────────────────────────────────────

/// The BodySID of the Generic Stream partition of the first timed text
/// Ancillary Resource; the next ones follow it.
pub const TT_RESOURCE_FIRST_SID: u32 = 16;

/// The Name Space ID of the Type 5 UUID of an image resource (ST 2067-2
/// 2016, 2020 §5.4.5: the URL name space of RFC 4122).
const TT_IMAGE_NAMESPACE: [u8; 16] = [
    0x6b, 0xa7, 0xb8, 0x11, 0x9d, 0xad, 0x11, 0xd1, 0x80, 0xb4, 0x00, 0xc0, 0x4f, 0xd4, 0x30, 0xc8,
];
/// The Name Space ID of the Type 5 UUID of a font resource (§5.4.6).
const TT_FONT_NAMESPACE: [u8; 16] = [
    0xb6, 0xcc, 0x57, 0xa0, 0x87, 0xe7, 0x4e, 0x75, 0xb1, 0xc3, 0x33, 0x59, 0xf3, 0xae, 0x88, 0x17,
];

/// A Type 5 UUID (RFC 4122 §4.3) of `name` in `namespace`.
fn type5(namespace: &[u8; 16], name: &str) -> Uuid {
    use sha1::{Digest, Sha1};
    let mut h = Sha1::new();
    h.update(namespace);
    h.update(name.as_bytes());
    let d = h.finalize();
    let mut b = [0u8; 16];
    b.copy_from_slice(&d[..16]);
    b[6] = (b[6] & 0x0f) | 0x50;
    b[8] = (b[8] & 0x3f) | 0x80;
    Uuid::from_bytes(b)
}

/// A timed text Ancillary Resource: an image (a PNG) a document references
/// by URI, or a font it names by family.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimedTextResource {
    pub image: bool,
    /// The URI of an image, the family of a font.
    pub name: String,
    /// `None`: `image/png` or `font/otf`.
    pub mime: Option<String>,
}

impl TimedTextResource {
    /// `image <uri>` or `font <family>`, optionally followed by
    /// `as <MIME type>`.
    pub fn parse(v: &str) -> Option<TimedTextResource> {
        let (what, rest) = v.trim().split_once(' ')?;
        let (name, mime) = match rest.split_once(" as ") {
            Some((n, m)) => (n.trim(), Some(m.trim().to_string())),
            None => (rest.trim(), None),
        };
        let image = match what {
            "image" => true,
            "font" => false,
            _ => return None,
        };
        (!name.is_empty() && mime.as_deref() != Some("")).then(|| TimedTextResource {
            image,
            name: name.to_string(),
            mime,
        })
    }

    pub fn mime(&self) -> &str {
        self.mime
            .as_deref()
            .unwrap_or(if self.image { "image/png" } else { "font/otf" })
    }

    /// The Ancillary Resource ID: the Type 5 UUID of the URI or family.
    pub fn id(&self) -> Uuid {
        let ns = if self.image {
            &TT_IMAGE_NAMESPACE
        } else {
            &TT_FONT_NAMESPACE
        };
        type5(ns, &self.name)
    }

    /// The resource bytes: a 1x1 PNG, or the font [`FONT`] (Monoid,
    /// whatever family the document names).
    pub fn data(&self) -> Vec<u8> {
        if self.image {
            target_frame_png()
        } else {
            FONT.to_vec()
        }
    }

    /// The DCTimedTextResourceSubDescriptor of the resource, `instance` its
    /// InstanceID, carried in the Generic Stream of BodySID `sid`.
    pub fn sub_descriptor(&self, instance: Uuid, sid: u32) -> LocalSet {
        let reg = register();
        let e = |s: &str| reg.element(s);
        LocalSet::new(reg.set_key("DCTimedTextResourceSubDescriptor"))
            .with(e("InstanceID"), val::uuid(instance))
            .with(e("AncillaryResourceID"), val::uuid(self.id()))
            .with(e("MIMEType"), val::utf16(self.mime()))
            .with(e("EssenceStreamID"), val::u32(sid))
    }
}

// ─── ISXD ───────────────────────────────────────────────────────────────────

/// The NamespaceURI the ISXD documents of the builder use.
pub const ISXD_NAMESPACE: &str = "urn:imferno:isxd";

/// The ST 2067-202 Frame Wrapped ISXD Data key (Table 2) of a single data
/// element: element count `kk` 01, element number `nn` 01.
pub fn isxd_element_key() -> Ul {
    Ul([
        0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x05, 0x0e, 0x09, 0x05, 0x02, 0x01, 0x01, 0x01,
        0x01,
    ])
}

/// The ST 2067-202 §9.2 NamespaceURI item of the ISXDDataEssenceDescriptor
/// (Table 4). Not the register's first `NamespaceURI` symbol, which is the
/// ST 335 namespace prefix item.
pub fn isxd_namespace_uri_item() -> Ul {
    Ul([
        0x06, 0x0e, 0x2b, 0x34, 0x01, 0x01, 0x01, 0x05, 0x0e, 0x09, 0x04, 0x00, 0x00, 0x00, 0x00,
        0x00,
    ])
}

/// Builder of an ISXD Track File (ST 2067-202:2023): one UTF-8 XML document
/// per edit unit, frame-wrapped (§7.1), each with the same root element in
/// the descriptor's NamespaceURI as its default namespace (§5.3, §8.3).
#[derive(Debug, Clone)]
pub struct IsxdBuilder {
    pub seed: u64,
    pub frames: u64,
    pub edit_rate: Rate,
    pub namespace: String,
    /// `None`: derived from the seed.
    pub timestamp: Option<Timestamp>,
    pub role: String,
}

impl TrackFile {
    /// A frame-wrapped ISXD Track File.
    pub fn isxd() -> IsxdBuilder {
        IsxdBuilder {
            seed: 1,
            frames: 3,
            edit_rate: Rate::new(24, 1),
            namespace: ISXD_NAMESPACE.into(),
            timestamp: None,
            role: "isxd".into(),
        }
    }

    /// A clip-wrapped IAB Track File.
    pub fn iab() -> IabBuilder {
        IabBuilder {
            seed: 1,
            frames: 3,
            edit_rate: Rate::new(24, 1),
            index_with_kl: true,
            language: "en".into(),
            timestamp: None,
            role: "iab".into(),
        }
    }
}

impl IsxdBuilder {
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }
    pub fn role(mut self, role: impl Into<String>) -> Self {
        self.role = role.into();
        self
    }
    pub fn frames(mut self, frames: u64) -> Self {
        self.frames = frames;
        self
    }
    pub fn edit_rate(mut self, num: i32, den: i32) -> Self {
        self.edit_rate = Rate::new(num, den);
        self
    }

    /// The document of edit unit `i`.
    pub fn document(&self, i: u64) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Frame xmlns=\"{}\"><Index>{i}</Index></Frame>\n",
            self.namespace
        )
    }

    pub fn build(self) -> TrackFile {
        let reg = register();
        let e = |s: &str| reg.element(s);
        let id = derived_uuid(self.seed, &format!("{}/package", self.role));
        let name = format!("isxd_{id}");
        let d = LocalSet::new(reg.set_key("ISXDDataEssenceDescriptor"))
            .with(
                e("DataEssenceCoding"),
                val::ul(reg.label("UTF8TextDataEssenceCoding")),
            )
            // §9.2 Table 5: UTF8String.
            .with(
                isxd_namespace_uri_item(),
                self.namespace.as_bytes().to_vec(),
            );
        // ST 379-2 §7 (§7.1): the ContainerConstraintsSubDescriptor.
        let constraints = LocalSet::new(reg.set_key("ContainerConstraintsSubDescriptor")).with(
            e("InstanceID"),
            val::uuid(derived_uuid(self.seed, &format!("{id}/constraints"))),
        );
        let key = isxd_element_key();
        let track_number = u32::from_be_bytes(key.0[12..].try_into().expect("4 bytes"));
        let container = reg.label("FrameWrappedISXDContainer");
        let stamp = self
            .timestamp
            .unwrap_or_else(|| Timestamp::from_seed(self.seed));
        let (sets, _) = Skeleton {
            seed: self.seed,
            id,
            name: &name,
            edit_rate: self.edit_rate,
            duration: self.frames,
            data_definition: "DataEssenceTrack",
            track_number,
            essence_container: container,
            descriptor: d,
            sub_descriptors: vec![constraints],
            timestamp: stamp,
        }
        .build();
        let essence = Essence {
            key,
            wrapping: Wrapping::Frame,
            elements: (0..self.frames)
                .map(|i| self.document(i).into_bytes())
                .collect(),
            length: BerLength::Fixed(4),
        };
        TrackFile {
            seed: self.seed,
            role: self.role.clone(),
            kind: EssenceKind::Isxd,
            id,
            edit_rate: self.edit_rate,
            duration: self.frames,
            model: model(
                self.seed,
                id,
                sets,
                container,
                essence,
                IndexTable::Vbr {
                    flags: 0x80,
                    delta_entry: true,
                },
                self.edit_rate,
            ),
            file_name: format!("{name}.mxf"),
            klv_ops: Vec::new(),
            content: None,
        }
    }
}

// ─── IAB ────────────────────────────────────────────────────────────────────

/// Builder of an IAB Track File (ST 2067-201): one Immersive Audio
/// Bitstream, clip-wrapped in a single Sound Element (§5.5), one IA frame
/// per edit unit (§5.4), indexed frame by frame.
///
/// The frames are minimal: an empty Preamble and an IAFrame element with no
/// sub-elements, coded 48 kHz, 24 bits and the edit rate (ST 2098-2:2019
/// and :2022 §7, §9.1, §10.2); imferno reads only the frame headers.
#[derive(Debug, Clone)]
pub struct IabBuilder {
    pub seed: u64,
    pub frames: u64,
    pub edit_rate: Rate,
    /// The Stream Offset of each edit unit counts the key and length of the
    /// essence element (ST 2067-201:2026 §5.7.2); otherwise it does not
    /// (ST 377-1 §11.1.4, the 2019 and 2021 editions).
    pub index_with_kl: bool,
    pub language: String,
    /// `None`: derived from the seed.
    pub timestamp: Option<Timestamp>,
    pub role: String,
}

/// A header code of an IAFrame (ST 2098-2 §10.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IabField {
    /// SampleRate, 2 bits.
    SampleRate,
    /// BitDepth, 2 bits.
    BitDepth,
    /// FrameRate, 4 bits.
    FrameRate,
}

impl IabField {
    /// The largest code the field holds.
    pub fn max(self) -> u8 {
        match self {
            IabField::SampleRate | IabField::BitDepth => 3,
            IabField::FrameRate => 15,
        }
    }

    /// Where the field sits in the byte after Version: its shift and mask.
    fn bits(self) -> (u8, u8) {
        match self {
            IabField::SampleRate => (6, 0xc0),
            IabField::BitDepth => (4, 0x30),
            IabField::FrameRate => (0, 0x0f),
        }
    }
}

/// Sets `field` to `code` in each IA frame of the bitstream `bytes` (only
/// frame `only` when given), walking the frames by their Preamble and
/// IAFrame lengths. The IAFrame ElementID and ElementSize are taken to be
/// one byte each, as [`IabBuilder`] writes them. Returns how many frames
/// were walked; the walk ends at a frame that does not fit.
pub fn set_iab_frame_code(
    bytes: &mut [u8],
    only: Option<usize>,
    field: IabField,
    code: u8,
) -> usize {
    let (shift, mask) = field.bits();
    let len = |b: &[u8], at: usize| -> Option<usize> {
        Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
    };
    let mut pos = 0usize;
    let mut n = 0usize;
    while pos < bytes.len() {
        let Some(frame) = len(bytes, pos + 1).map(|p| pos + 5 + p) else {
            break;
        };
        let Some(next) = len(bytes, frame + 1).map(|f| frame + 5 + f) else {
            break;
        };
        // Tag 02h, length, ElementID, ElementSize, Version, the codes.
        if next > bytes.len() {
            break;
        }
        let mut k = frame + 5;
        if plex8(bytes, &mut k).is_none() || plex8(bytes, &mut k).is_none() {
            break;
        }
        let codes = k + 1;
        if codes >= next {
            break;
        }
        if only.is_none_or(|k| k == n) {
            bytes[codes] = (bytes[codes] & !mask) | (code << shift);
        }
        n += 1;
        pos = next;
    }
    n
}

/// Plex(8) (ST 2098-2 §5.2) from `b` at `*i`: 8 bits, widened to 16 and
/// then 32 by an all-ones escape code.
fn plex8(b: &[u8], i: &mut usize) -> Option<u32> {
    let v = *b.get(*i)?;
    *i += 1;
    if v != 0xff {
        return Some(u32::from(v));
    }
    let v = u16::from_be_bytes(b.get(*i..*i + 2)?.try_into().ok()?);
    *i += 2;
    if v != 0xffff {
        return Some(u32::from(v));
    }
    let v = u32::from_be_bytes(b.get(*i..*i + 4)?.try_into().ok()?);
    *i += 4;
    Some(v)
}

/// `v` coded Plex(8), in its shortest form.
fn plex8_bytes(v: u32) -> Vec<u8> {
    match v {
        0..=0xfe => vec![v as u8],
        0xff..=0xfffe => {
            let mut b = vec![0xff];
            b.extend((v as u16).to_be_bytes());
            b
        }
        _ => {
            let mut b = vec![0xff, 0xff, 0xff];
            b.extend(v.to_be_bytes());
            b
        }
    }
}

/// Writes bits most significant first (ST 2098-2 §5.1).
#[derive(Default)]
struct BitWriter {
    b: Vec<u8>,
    /// Bits written.
    n: usize,
}

impl BitWriter {
    /// The low `bits` bits of `v`.
    fn u(&mut self, bits: u32, v: u32) {
        for i in (0..bits).rev() {
            if self.n.is_multiple_of(8) {
                self.b.push(0);
            }
            let bit = ((u64::from(v) >> i) & 1) as u8;
            if let Some(last) = self.b.last_mut() {
                *last |= bit << (7 - self.n % 8);
            }
            self.n += 1;
        }
    }

    /// `v` coded Plex(`bits`) (§5.2), in its shortest form.
    fn plex(&mut self, mut bits: u32, v: u32) {
        while bits < 32 && u64::from(v) >= (1u64 << bits) - 1 {
            self.u(bits, (1 << bits) - 1);
            bits *= 2;
        }
        self.u(bits, v);
    }

    /// AlignBits: zeros up to the next byte.
    fn align(&mut self) {
        self.n = self.n.div_ceil(8) * 8;
    }
}

/// The number of pan sub-blocks at a FrameRate code (ST 2098-2 §10.5.3
/// Table 23); 8 for a reserved code.
fn pan_sub_blocks(frame_rate: u8) -> u32 {
    match frame_rate {
        3..=5 => 4,
        6..=8 => 2,
        _ => 8,
    }
}

/// An element the builder nests in a BedDefinition or ObjectDefinition
/// (ST 2098-2 §9.2 to §9.5, Table 4; ST 2067-201 allows none).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IabChild {
    /// A BedDefinition with this MetaID, no channels, conditional with
    /// this UseCase when given.
    Bed(u32, Option<u8>),
    /// An ObjectDefinition with this MetaID, conditional with this UseCase
    /// when given.
    Object(u32, Option<u8>),
    /// A BedRemap with this MetaID, RemapUseCase Always Use, no
    /// destination channels.
    Remap(u32),
    /// An ObjectZoneDefinition19, every zone gain 0.
    Zone19,
    /// A UserData element (ElementID 101h), which ST 2098-2 does not allow
    /// in a definition.
    UserData,
}

impl IabChild {
    /// `bed:<MetaID>[@<UseCase>]`, `object:<MetaID>[@<UseCase>]`,
    /// `remap:<MetaID>`, `zone19` or `user`.
    fn parse(s: &str) -> Option<Self> {
        match s {
            "zone19" => return Some(IabChild::Zone19),
            "user" => return Some(IabChild::UserData),
            _ => {}
        }
        let (kind, rest) = s.split_once(':')?;
        let (meta, use_case) = match rest.split_once('@') {
            Some((m, u)) => (m, Some(number(u).and_then(|u| u8::try_from(u).ok())?)),
            None => (rest, None),
        };
        let meta = number(meta).filter(|n| *n < 0xffff_ffff)?;
        Some(match (kind, use_case) {
            ("bed", u) => IabChild::Bed(meta, u),
            ("object", u) => IabChild::Object(meta, u),
            ("remap", None) => IabChild::Remap(meta),
            _ => return None,
        })
    }

    /// The child: ElementID, ElementSize and value, in a frame coded
    /// `codes`, in a bed of `channels` channels.
    fn bytes(self, codes: u8, channels: u32) -> Vec<u8> {
        let (id, value) = match self {
            IabChild::Bed(m, u) => (
                0x10,
                IabDefinition {
                    meta_id: m,
                    use_case: u,
                    ..Default::default()
                }
                .bed_value(codes),
            ),
            IabChild::Object(m, u) => (
                0x40,
                IabDefinition {
                    meta_id: m,
                    use_case: u,
                    ..Default::default()
                }
                .object_value(codes),
            ),
            IabChild::Remap(m) => (0x20, remap_value(m, codes, channels)),
            IabChild::Zone19 => {
                // Sub-block 1: 19 ZoneGainPrefix 0; the others no
                // ZoneInfoExists.
                let mut w = BitWriter::default();
                w.u(38, 0);
                w.u(pan_sub_blocks(codes & 0x0f) - 1, 0);
                w.align();
                (0x80, w.b)
            }
            IabChild::UserData => (0x101, vec![0x00; 4]),
        };
        let mut b = plex8_bytes(id);
        b.extend(plex8_bytes(value.len() as u32));
        b.extend(value);
        b
    }

    fn describe(self) -> String {
        let cond = |u: Option<u8>| match u {
            Some(u) => format!(", conditional with UseCase {u:02X}h"),
            None => String::new(),
        };
        match self {
            IabChild::Bed(m, u) => format!("a BedDefinition with MetaID {m}{}", cond(u)),
            IabChild::Object(m, u) => format!("an ObjectDefinition with MetaID {m}{}", cond(u)),
            IabChild::Remap(m) => format!("a BedRemap with MetaID {m}"),
            IabChild::Zone19 => "an ObjectZoneDefinition19".to_string(),
            IabChild::UserData => "a UserData element".to_string(),
        }
    }
}

/// The value of a BedRemap (ST 2098-2 §9.3 Table 7) with MetaID `meta`,
/// RemapUseCase Always Use, `channels` source channels and no destination
/// channel, in a frame coded `codes`.
fn remap_value(meta: u32, codes: u8, channels: u32) -> Vec<u8> {
    let mut w = BitWriter::default();
    w.plex(8, meta);
    w.u(8, 0xff);
    w.plex(4, channels);
    w.plex(4, 0);
    // RemapInfoExists 0 for the sub-blocks after the first.
    w.u(pan_sub_blocks(codes & 0x0f) - 1, 0);
    w.align();
    // Reserved, Plex(8).
    w.plex(8, 0);
    w.b
}

/// A number, decimal or `0x` hexadecimal.
fn number(s: &str) -> Option<u32> {
    match s.strip_prefix("0x") {
        Some(h) => u32::from_str_radix(h, 16).ok(),
        None => s.parse().ok(),
    }
}

/// The fields of a BedDefinition or ObjectDefinition the builder writes
/// (ST 2098-2 §9.2 Table 6, §9.4 Table 8).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IabDefinition {
    pub meta_id: u32,
    /// ConditionalBed (ConditionalObject) 1 with this UseCase; `None`: 0.
    pub use_case: Option<u8>,
    /// The ChannelIDs of a bed, in order; channel n plays AudioDataID n+1.
    pub channels: Vec<u32>,
    /// AudioDescription, without bit 80h (set when there is a text).
    pub audio_description: u8,
    /// AudioDescriptionText (ASCII).
    pub audio_description_text: Option<String>,
    /// The elements nested in it, in order.
    pub children: Vec<IabChild>,
}

impl IabDefinition {
    /// `<MetaID>[,<option>…]`, the options `use_case=<n>`,
    /// `channels=<id>+<id>…` (a bed), `ad=<n>`, `text=<ASCII>` and
    /// `child=<child>` (repeatable; see [`IabChild::parse`]). Numbers are
    /// decimal or `0x` hexadecimal.
    fn parse(s: &str, bed: bool) -> Option<Self> {
        let mut parts = s.split(',');
        let meta_id = number(parts.next()?).filter(|n| *n < 0xffff_ffff)?;
        let mut d = IabDefinition {
            meta_id,
            ..Default::default()
        };
        for p in parts {
            let (k, v) = p.split_once('=')?;
            match k {
                "use_case" => d.use_case = Some(u8::try_from(number(v)?).ok()?),
                "channels" if bed => {
                    d.channels = v
                        .split('+')
                        .map(|c| number(c).filter(|n| *n < 0xffff_ffff))
                        .collect::<Option<_>>()?;
                }
                "ad" => {
                    d.audio_description = u8::try_from(number(v)?).ok().filter(|a| *a < 0x80)?
                }
                "text" if v.is_ascii() && !v.contains('\0') => {
                    d.audio_description_text = Some(v.to_string());
                }
                "child" => d.children.push(IabChild::parse(v)?),
                _ => return None,
            }
        }
        Some(d)
    }

    /// AudioDescription and AudioDescriptionText, then SubElementCount and
    /// the children (byte-aligned).
    fn tail(&self, w: BitWriter, codes: u8) -> Vec<u8> {
        let mut v = w.b;
        let text = self.audio_description_text.as_deref();
        v.push(self.audio_description | if text.is_some() { 0x80 } else { 0 });
        if let Some(t) = text {
            v.extend(t.bytes());
            v.push(0);
        }
        v.extend(plex8_bytes(self.children.len() as u32));
        for c in &self.children {
            v.extend(c.bytes(codes, self.channels.len() as u32));
        }
        v
    }

    /// The value of a BedDefinition: every channel at gain 1.0 with no
    /// decorrelation, Reserved 180h.
    fn bed_value(&self, codes: u8) -> Vec<u8> {
        let mut w = BitWriter::default();
        w.plex(8, self.meta_id);
        w.u(1, u32::from(self.use_case.is_some()));
        if let Some(u) = self.use_case {
            w.u(8, u32::from(u));
        }
        w.plex(4, self.channels.len() as u32);
        for (n, c) in self.channels.iter().enumerate() {
            w.plex(4, *c);
            w.plex(8, n as u32 + 1);
            // ChannelGainPrefix 1 (gain 1.0), ChannelDecorInfoExists 0.
            w.u(2, 1);
            w.u(1, 0);
        }
        w.u(10, 0x180);
        w.align();
        self.tail(w, codes)
    }

    /// The value of an ObjectDefinition: AudioDataID 0, gain 1.0 at the
    /// centre of the room (ObjectPos 8000h each), no snap, no zones, a
    /// point source, no decorrelation, given in the first pan sub-block
    /// only.
    fn object_value(&self, codes: u8) -> Vec<u8> {
        let mut w = BitWriter::default();
        w.plex(8, self.meta_id);
        w.plex(8, 0);
        w.u(1, u32::from(self.use_case.is_some()));
        if let Some(u) = self.use_case {
            w.u(1, 1);
            w.u(8, u32::from(u));
        }
        w.u(1, 0);
        // Sub-block 1: ObjectGainPrefix 1, Reserved 001b, the position,
        // ObjectSnap 0, ObjectZoneControl 0, ObjectSpreadMode 1 (none),
        // Reserved 0, ObjectDecorCoefPrefix 0.
        w.u(2, 1);
        w.u(3, 1);
        for _ in 0..3 {
            w.u(16, 0x8000);
        }
        w.u(1, 0);
        w.u(1, 0);
        w.u(2, 1);
        w.u(4, 0);
        w.u(2, 0);
        // PanInfoExists 0 for the others.
        w.u(pan_sub_blocks(codes & 0x0f) - 1, 0);
        w.align();
        self.tail(w, codes)
    }

    fn describe(&self, kind: &str) -> String {
        let mut parts = Vec::new();
        if let Some(u) = self.use_case {
            parts.push(format!("conditional with UseCase {u:02X}h"));
        }
        if !self.channels.is_empty() {
            let ids: Vec<String> = self.channels.iter().map(|c| c.to_string()).collect();
            parts.push(format!("ChannelIDs {}", ids.join(", ")));
        }
        if self.audio_description != 0 || self.audio_description_text.is_some() {
            let mut ad = format!(
                "AudioDescription {:02X}h",
                self.audio_description
                    | if self.audio_description_text.is_some() {
                        0x80
                    } else {
                        0
                    }
            );
            if let Some(t) = &self.audio_description_text {
                ad.push_str(&format!(" with the text \"{t}\""));
            }
            parts.push(ad);
        }
        for c in &self.children {
            parts.push(format!("holding {}", c.describe()));
        }
        let what = format!("{kind} with MetaID {}", self.meta_id);
        if parts.is_empty() {
            what
        } else {
            format!("{what} ({})", parts.join("; "))
        }
    }
}

/// A sub-element of an IAFrame (ST 2098-2:2019 and :2022 §9, ElementIDs
/// of §10.1.1 Table 14) as the builder writes it: definitions with their
/// fields, audio data silent or opaque.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IabElement {
    /// A BedDefinition (10h) (§9.2 Table 6).
    Bed(IabDefinition),
    /// An ObjectDefinition (40h) (§9.4 Table 8).
    Object(IabDefinition),
    /// A BedRemap (20h) with this MetaID, as a sub-element of the IAFrame
    /// itself, where ST 2098-2 does not allow it (§9.3); in a bed of no
    /// channels.
    Remap(u32),
    /// An AudioDataPCM (400h) with this AudioDataID: silence, as many
    /// samples as the frame's SampleRate and FrameRate give (§9.7, §10.2.4
    /// Table 18), of its BitDepth.
    Pcm(u32),
    /// An AudioDataDLC (200h) with this AudioDataID, the rest 4 zero
    /// bytes: opaque (§9.6).
    Dlc(u32),
}

impl IabElement {
    /// A BedDefinition with this MetaID and nothing else: not
    /// conditional, no channels, AudioDescription 0, no sub-elements.
    pub fn bed(meta_id: u32) -> Self {
        IabElement::Bed(IabDefinition {
            meta_id,
            ..Default::default()
        })
    }

    /// An ObjectDefinition with this MetaID and nothing else.
    pub fn object(meta_id: u32) -> Self {
        IabElement::Object(IabDefinition {
            meta_id,
            ..Default::default()
        })
    }

    /// `bed:<MetaID>[,<option>…]`, `object:<MetaID>[,<option>…]` (see
    /// [`IabDefinition::parse`]), `remap:<MetaID>`, `pcm:<AudioDataID>` or
    /// `dlc:<AudioDataID>`.
    pub fn parse(s: &str) -> Option<Self> {
        let (kind, rest) = s.split_once(':')?;
        let n = || number(rest).filter(|n| *n < 0xffff_ffff);
        Some(match kind {
            "bed" => IabElement::Bed(IabDefinition::parse(rest, true)?),
            "object" => IabElement::Object(IabDefinition::parse(rest, false)?),
            "remap" => IabElement::Remap(n()?),
            "pcm" => IabElement::Pcm(n()?),
            "dlc" => IabElement::Dlc(n()?),
            _ => return None,
        })
    }

    /// What it is, for a recipe's description ("a BedDefinition with
    /// MetaID 1 (ChannelIDs 1, 2)").
    pub fn describe(&self) -> String {
        match self {
            IabElement::Bed(d) => d.describe("a BedDefinition"),
            IabElement::Object(d) => d.describe("an ObjectDefinition"),
            IabElement::Remap(n) => format!("a BedRemap with MetaID {n}"),
            IabElement::Pcm(n) => format!("an AudioDataPCM element with AudioDataID {n}"),
            IabElement::Dlc(n) => format!("an AudioDataDLC element with AudioDataID {n}"),
        }
    }

    fn element_id(&self) -> u32 {
        match self {
            IabElement::Bed(_) => 0x10,
            IabElement::Remap(_) => 0x20,
            IabElement::Object(_) => 0x40,
            IabElement::Dlc(_) => 0x200,
            IabElement::Pcm(_) => 0x400,
        }
    }

    /// The MetaID or AudioDataID.
    fn id(&self) -> u32 {
        match self {
            IabElement::Bed(d) | IabElement::Object(d) => d.meta_id,
            IabElement::Remap(n) | IabElement::Pcm(n) | IabElement::Dlc(n) => *n,
        }
    }

    /// Its value, in a frame coded `codes` (SampleRate, BitDepth,
    /// FrameRate in one byte).
    fn value(&self, codes: u8) -> Vec<u8> {
        match self {
            IabElement::Bed(d) => d.bed_value(codes),
            IabElement::Object(d) => d.object_value(codes),
            IabElement::Remap(n) => remap_value(*n, codes, 0),
            IabElement::Pcm(n) => {
                let mut v = plex8_bytes(*n);
                // Table 18, SampleCount48; twice as many at 96 kHz.
                let at48: usize = match codes & 0x0f {
                    0 => 2000,
                    1 => 1920,
                    2 => 1600,
                    3 => 1000,
                    4 => 960,
                    5 => 800,
                    6 => 500,
                    7 => 480,
                    8 => 400,
                    9 => 2002,
                    _ => 2000,
                };
                let samples = if codes >> 6 == 1 { 2 * at48 } else { at48 };
                let bytes = if (codes >> 4) & 0x03 == 0 { 2 } else { 3 };
                v.extend(vec![0u8; samples * bytes]);
                v
            }
            IabElement::Dlc(n) => {
                let mut v = plex8_bytes(*n);
                v.extend([0x00; 4]);
                v
            }
        }
    }
}

/// A change to the sub-elements of an IAFrame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IabSubEdit {
    /// Adds the element after the others.
    Insert(IabElement),
    /// Removes the first sub-element of that kind with that MetaID or
    /// AudioDataID (its other fields are not compared).
    Remove(IabElement),
}

/// Applies `edit` to the IAFrame of each IA frame of the bitstream `bytes`
/// (only frame `only` when given), walking the frames by their lengths.
/// SubElementCount, the IAFrame ElementSize and IAFrameLength follow, and
/// MaxRendered becomes the number of ObjectDefinitions (bed channels are
/// not counted in it; imferno does not check MaxRendered). Returns how many bytes each frame walked grew
/// by (negative: shrank). `Err` names a frame that cannot be edited: not
/// one the builder can read, or with no such element to remove.
pub fn edit_iab_sub_elements(
    bytes: &mut Vec<u8>,
    only: Option<usize>,
    edit: IabSubEdit,
) -> Result<Vec<i64>, String> {
    let len = |b: &[u8], at: usize| -> Option<usize> {
        Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
    };
    let mut out = Vec::new();
    let mut pos = 0usize;
    let mut n = 0usize;
    while pos < bytes.len() {
        let bad = |why: &str| format!("IA frame {n}: {why}");
        let frame = len(bytes, pos + 1)
            .map(|p| pos + 5 + p)
            .ok_or_else(|| bad("no Preamble"))?;
        let next = len(bytes, frame + 1)
            .map(|f| frame + 5 + f)
            .filter(|next| *next <= bytes.len())
            .ok_or_else(|| bad("no IAFrame segment"))?;
        if only.is_some_and(|k| k != n) {
            out.push(0);
            n += 1;
            pos = next;
            continue;
        }
        // The IAFrame element: ElementID, ElementSize, Version, the codes,
        // MaxRendered, SubElementCount, the sub-elements.
        let seg = &bytes[frame + 5..next];
        let mut k = 0;
        let fields = (|| {
            (plex8(seg, &mut k)? == 0x08).then_some(())?;
            plex8(seg, &mut k)?;
            let (version, codes) = (*seg.get(k)?, *seg.get(k + 1)?);
            k += 2;
            plex8(seg, &mut k)?;
            let count = plex8(seg, &mut k)?;
            let mut subs = Vec::new();
            for _ in 0..count {
                let id = plex8(seg, &mut k)?;
                let size = plex8(seg, &mut k)? as usize;
                subs.push((id, seg.get(k..k + size)?.to_vec()));
                k += size;
            }
            Some((version, codes, subs))
        })();
        let (version, codes, mut subs) =
            fields.ok_or_else(|| bad("not an IAFrame the builder can read"))?;
        match &edit {
            IabSubEdit::Insert(e) => subs.push((e.element_id(), e.value(codes))),
            IabSubEdit::Remove(e) => {
                let at = subs
                    .iter()
                    .position(|(id, v)| {
                        let mut m = 0;
                        *id == e.element_id() && plex8(v, &mut m) == Some(e.id())
                    })
                    .ok_or_else(|| bad(&format!("no {e:?} to remove")))?;
                subs.remove(at);
            }
        }
        let objects = subs.iter().filter(|(id, _)| *id == 0x40).count() as u32;
        let mut value = vec![version, codes];
        value.extend(plex8_bytes(objects));
        value.extend(plex8_bytes(subs.len() as u32));
        for (id, v) in &subs {
            value.extend(plex8_bytes(*id));
            value.extend(plex8_bytes(v.len() as u32));
            value.extend(v);
        }
        let mut segment = vec![0x02];
        let mut element = plex8_bytes(0x08);
        element.extend(plex8_bytes(value.len() as u32));
        element.extend(value);
        segment.extend((element.len() as u32).to_be_bytes());
        segment.extend(element);
        let grew = segment.len() as i64 - (next - frame) as i64;
        bytes.splice(frame..next, segment);
        out.push(grew);
        n += 1;
        pos = (next as i64 + grew) as usize;
    }
    if only.is_some_and(|k| k >= n) || n == 0 {
        return Err(format!(
            "the IAB element has no frame {}",
            only.unwrap_or_default()
        ));
    }
    Ok(out)
}

/// The BER length form of the IAB essence element.
const IAB_LENGTH: BerLength = BerLength::Fixed(8);

impl IabBuilder {
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }
    pub fn role(mut self, role: impl Into<String>) -> Self {
        self.role = role.into();
        self
    }
    pub fn frames(mut self, frames: u64) -> Self {
        self.frames = frames;
        self
    }
    pub fn edit_rate(mut self, num: i32, den: i32) -> Self {
        self.edit_rate = Rate::new(num, den);
        self
    }
    pub fn index_with_kl(mut self, with_kl: bool) -> Self {
        self.index_with_kl = with_kl;
        self
    }
    /// The index of the ST 2067-201 edition imferno applies under the Core
    /// Constraints edition of `app`: 2026, with the KL, under
    /// ST 2067-2:2020; 2019 under earlier ones.
    pub fn for_app(self, app: App) -> Self {
        let with_kl = app.core() == Core::V2020;
        self.index_with_kl(with_kl)
    }

    /// An IA frame: Preamble tag 01h, length 0; IAFrame tag 02h, its
    /// length, then the IAFrame element (ElementID 08h, ElementSize 4,
    /// Version 1, SampleRate 0 (48 kHz) / BitDepth 1 (24 bits) / FrameRate,
    /// MaxRendered 0, SubElementCount 0).
    fn frame(&self) -> Vec<u8> {
        let rate_code = match (self.edit_rate.num, self.edit_rate.den) {
            (24, 1) => 0,
            (25, 1) => 1,
            (30, 1) => 2,
            (48, 1) => 3,
            (50, 1) => 4,
            (60, 1) => 5,
            (24000, 1001) => 9,
            _ => 0x0f,
        };
        let element = [0x08, 4, 0x01, 0x10 | rate_code, 0x00, 0x00];
        let mut f = vec![0x01, 0, 0, 0, 0, 0x02];
        f.extend((element.len() as u32).to_be_bytes());
        f.extend(element);
        f
    }

    pub fn build(self) -> TrackFile {
        let reg = register();
        let e = |s: &str| reg.element(s);
        let id = derived_uuid(self.seed, &format!("{}/package", self.role));
        let name = format!("iab_{id}");
        let r = self.edit_rate;
        let d = LocalSet::new(reg.set_key("IABEssenceDescriptor"))
            .with(e("AudioSampleRate"), val::rational(48_000, 1))
            .with(e("Locked"), val::bool(false))
            // ST 2067-201 §5.9: the distinguished value 0.
            .with(e("ChannelCount"), val::u32(0))
            .with(e("QuantizationBits"), val::u32(24))
            .with(
                e("SoundCompression"),
                val::ul(reg.label("ImmersiveAudioCoding")),
            )
            .with(e("ReferenceImageEditRate"), val::rational(r.num, r.den))
            .with(e("ReferenceAudioAlignmentLevel"), vec![-20i8 as u8]);
        let u = |label: &str| derived_uuid(self.seed, &format!("{id}/{label}"));
        // §5.10: the one IAB Soundfield Label SubDescriptor, with the items
        // §5.10.3 recommends in 2019 and 2021 (Audio Content and Element
        // Kind) and in 2026 (Content and Use Class).
        let label = LocalSet::new(reg.set_key("IABSoundfieldLabelSubDescriptor"))
            .with(e("InstanceID"), val::uuid(u("soundfield")))
            .with(
                e("MCALabelDictionaryID"),
                val::ul(reg.label("IABSoundfield")),
            )
            .with(e("MCALinkID"), val::uuid(u("soundfield-link")))
            .with(e("MCATagSymbol"), val::utf16("IAB"))
            .with(e("MCATagName"), val::utf16("IAB"))
            .with(
                e("RFC5646SpokenLanguage"),
                self.language.as_bytes().to_vec(),
            )
            .with(e("MCATitle"), val::utf16("imferno-builder"))
            .with(e("MCATitleVersion"), val::utf16("1"))
            .with(e("MCAAudioContentKind"), val::utf16("PRM"))
            .with(e("MCAAudioElementKind"), val::utf16("FCMP"))
            .with(e("MCAContent"), val::utf16("PRM"))
            .with(e("MCAUseClass"), val::utf16("FCMP"));
        // §5.5 Table 2: IMF IAB Essence Clip-Wrapped Element, item 16h,
        // element 0Dh.
        let track_number = 0x1601_0d01;
        let container = reg.label("IMF_IABEssenceClipWrappedContainer");
        let stamp = self
            .timestamp
            .unwrap_or_else(|| Timestamp::from_seed(self.seed));
        let (mut sets, _) = Skeleton {
            seed: self.seed,
            id,
            name: &name,
            edit_rate: r,
            duration: self.frames,
            data_definition: "SoundEssenceTrack",
            track_number,
            essence_container: container,
            descriptor: d,
            sub_descriptors: vec![label],
            timestamp: stamp,
        }
        .build();
        // §5.2: ConformsToSpecifications with the IMF IAB Track File
        // Level 0 label.
        let preface = reg.set_key("Preface");
        for s in sets.iter_mut().filter(|s| s.key == preface) {
            s.set(
                e("ConformsToSpecifications"),
                val::ul_batch(&[reg.label("IMF_IABTrackFileLevel0")]),
            );
        }
        let frames: Vec<Vec<u8>> = (0..self.frames).map(|_| self.frame()).collect();
        let kl = if self.index_with_kl {
            16 + crate::klv::ber(0, IAB_LENGTH).len() as u64
        } else {
            0
        };
        let mut offsets = Vec::with_capacity(frames.len());
        let mut at = kl;
        for f in &frames {
            offsets.push(at);
            at += f.len() as u64;
        }
        let essence = Essence {
            key: gc_element_key(track_number),
            wrapping: Wrapping::Clip,
            elements: vec![frames.concat()],
            length: IAB_LENGTH,
        };
        TrackFile {
            seed: self.seed,
            role: self.role.clone(),
            kind: EssenceKind::Iab,
            id,
            edit_rate: r,
            duration: self.frames,
            model: model(
                self.seed,
                id,
                sets,
                container,
                essence,
                IndexTable::VbrUnits {
                    flags: 0x80,
                    offsets,
                },
                r,
            ),
            file_name: format!("{name}.mxf"),
            klv_ops: Vec::new(),
            content: None,
        }
    }
}

// ─── MGA S-ADM ──────────────────────────────────────────────────────────────

/// Builder of an MGA S-ADM Track File (ST 2067-203:2023 with ST 2127-1:2022
/// and ST 2127-10:2022): one MGA S-ADM Signal clip-wrapped in a single MGA
/// Sound Element (§5.4), indexed per edit unit with every entry a random
/// access point (§5.2); an MGA Sound Essence Descriptor (§5.5.1) with a
/// ContainerConstraintsSubDescriptor (ST 2127-1 §4.2, ST 379-2 §7), one
/// MGA Audio Metadata SubDescriptor for the S-ADM section (index 1, Audio
/// Metadata Payload, the S-ADM payload UL: §4.2), its S-ADM Audio Metadata
/// SubDescriptor (ST 2127-10 §8) and one MGA Soundfield Group Label
/// SubDescriptor (§5.6, with the ADMAudioProgrammeID of Operational Mode
/// A, §7.2.2).
///
/// The MGA frames are dummies of the right size (silence, no S-ADM
/// document): imferno does not decode them. The SADMProfileLevelULBatch
/// is present but empty: ST 2127-10 §10.5 leaves the profile ULs to other
/// documents and the SMPTE registers imferno embeds define none.
#[derive(Debug, Clone)]
pub struct SadmBuilder {
    pub seed: u64,
    pub frames: u64,
    pub edit_rate: Rate,
    pub channels: u16,
    /// `None`: derived from the seed.
    pub timestamp: Option<Timestamp>,
    pub role: String,
}

/// The ADMAudioProgrammeID of the builder's MGA soundfield.
pub const SADM_PROGRAMME_ID: &str = "APR_1001";

impl TrackFile {
    /// A clip-wrapped MGA S-ADM Track File.
    pub fn sadm() -> SadmBuilder {
        SadmBuilder {
            seed: 1,
            frames: 3,
            edit_rate: Rate::new(24, 1),
            channels: 2,
            timestamp: None,
            role: "sadm".into(),
        }
    }

    /// The MCALinkIDs of the MGA Soundfield Group Label SubDescriptors of
    /// the Track File, in header metadata order.
    pub fn mga_soundfield_link_ids(&self) -> Vec<Uuid> {
        let e = register().element("MCALinkID");
        self.model
            .sets("MGASoundfieldGroupLabelSubDescriptor")
            .filter_map(|s| Uuid::from_slice(s.get(&e)?).ok())
            .collect()
    }
}

impl SadmBuilder {
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }
    pub fn role(mut self, role: impl Into<String>) -> Self {
        self.role = role.into();
        self
    }
    pub fn frames(mut self, frames: u64) -> Self {
        self.frames = frames;
        self
    }
    pub fn edit_rate(mut self, num: i32, den: i32) -> Self {
        self.edit_rate = Rate::new(num, den);
        self
    }

    pub fn build(self) -> TrackFile {
        let reg = register();
        let e = |s: &str| reg.element(s);
        let id = derived_uuid(self.seed, &format!("{}/package", self.role));
        let name = format!("sadm_{id}");
        let r = self.edit_rate;
        let u = |label: &str| derived_uuid(self.seed, &format!("{id}/{label}"));
        // 48 kHz, 24 bits (§5.5.1 Table 1).
        let block_align = self.channels * 3;
        let d = LocalSet::new(reg.set_key("MGASoundEssenceDescriptor"))
            .with(e("AudioSampleRate"), val::rational(48_000, 1))
            .with(e("Locked"), val::bool(false))
            .with(e("ChannelCount"), val::u32(u32::from(self.channels)))
            .with(e("QuantizationBits"), val::u32(24))
            .with(
                e("SoundCompression"),
                val::ul(reg.label("MGAAudioEssenceUncompressedSoundCoding")),
            )
            .with(e("ReferenceImageEditRate"), val::rational(r.num, r.den))
            .with(e("ReferenceAudioAlignmentLevel"), vec![-20i8 as u8])
            // ST 2127-1 §8.2 Table 6.
            .with(e("MGASoundEssenceBlockAlign"), val::u16(block_align))
            .with(
                e("MGASoundEssenceAverageBytesPerSecond"),
                val::u32(48_000 * u32::from(block_align)),
            );
        let section = u("sadm-section");
        let constraints = LocalSet::new(reg.set_key("ContainerConstraintsSubDescriptor"))
            .with(e("InstanceID"), val::uuid(u("constraints")));
        // ST 2127-1 §8.3 Table 8; MGAAudioMetadataPayloadULArray an array
        // of ULs (count, size, items).
        let metadata = LocalSet::new(reg.set_key("MGAAudioMetadataSubDescriptor"))
            .with(e("InstanceID"), val::uuid(u("metadata")))
            .with(e("MGALinkID"), val::uuid(section))
            .with(e("MGAAudioMetadataIndex"), val::u8(1))
            .with(e("MGAAudioMetadataIdentifier"), val::u8(2))
            .with(
                e("MGAAudioMetadataPayloadULArray"),
                val::ul_batch(&[reg.label("SerialAudioDefinitionModelMetadataPayload")]),
            );
        let sadm = LocalSet::new(reg.set_key("SADMAudioMetadataSubDescriptor"))
            .with(e("InstanceID"), val::uuid(u("sadm")))
            .with(e("SADMMetadataSectionLinkID"), val::uuid(section))
            .with(e("SADMProfileLevelULBatch"), val::ul_batch(&[]));
        // §5.6.2 Table 3, §7.2.2 Table 8.
        let label = LocalSet::new(reg.set_key("MGASoundfieldGroupLabelSubDescriptor"))
            .with(e("InstanceID"), val::uuid(u("soundfield")))
            .with(
                e("MCALabelDictionaryID"),
                val::ul(reg.label("MGASoundfield")),
            )
            .with(e("MCALinkID"), val::uuid(u("soundfield-link")))
            .with(e("MCATagSymbol"), val::utf16("MGASf"))
            .with(e("MCATagName"), val::utf16("MGA Soundfield"))
            .with(e("RFC5646SpokenLanguage"), b"en".to_vec())
            .with(e("MCATitle"), val::utf16("imferno-builder"))
            .with(e("MCATitleVersion"), val::utf16("1"))
            .with(e("MCAContent"), val::utf16("PRM"))
            .with(e("MCAUseClass"), val::utf16("FCMP"))
            .with(e("MGAMetadataSectionLinkID"), val::uuid(section))
            .with(e("ADMAudioProgrammeID"), val::utf16(SADM_PROGRAMME_ID));
        // ST 2127-1 §5.1 Table 3: GC Sound Item 16h, one element, Clip-
        // wrapped MGA Sound Element 0Fh, element 1.
        let track_number = 0x1601_0f01;
        let container = reg.label("MXFGCClipWrappedMGA");
        let stamp = self
            .timestamp
            .unwrap_or_else(|| Timestamp::from_seed(self.seed));
        let (sets, _) = Skeleton {
            seed: self.seed,
            id,
            name: &name,
            edit_rate: r,
            duration: self.frames,
            data_definition: "SoundEssenceTrack",
            track_number,
            essence_container: container,
            descriptor: d,
            sub_descriptors: vec![constraints, metadata, sadm, label],
            timestamp: stamp,
        }
        .build();
        // One MGA frame per edit unit (ST 2127-1 §4.3): the samples of one
        // edit unit, in silence.
        let per_frame = 48_000 * r.den as u64 / r.num.max(1) as u64 * u64::from(block_align);
        let offsets: Vec<u64> = (0..self.frames).map(|i| i * per_frame).collect();
        let essence = Essence {
            key: gc_element_key(track_number),
            wrapping: Wrapping::Clip,
            elements: vec![vec![0u8; (per_frame * self.frames) as usize]],
            length: BerLength::Fixed(8),
        };
        TrackFile {
            seed: self.seed,
            role: self.role.clone(),
            kind: EssenceKind::Sadm,
            id,
            edit_rate: r,
            duration: self.frames,
            model: model(
                self.seed,
                id,
                sets,
                container,
                essence,
                IndexTable::VbrUnits {
                    flags: 0x80,
                    offsets,
                },
                r,
            ),
            file_name: format!("{name}.mxf"),
            klv_ops: Vec::new(),
            content: None,
        }
    }
}

// ─── ACES ───────────────────────────────────────────────────────────────────

/// The Type 5 UUID Name Space ID of the Ancillary Resource ID of a Target
/// Frame (ST 2067-50:2018 §8.2.5.4).
const TARGET_FRAME_NAMESPACE: [u8; 16] = [
    0xbb, 0xa4, 0x15, 0x61, 0xc5, 0x05, 0x4c, 0x9c, 0xab, 0x5a, 0x71, 0xc6, 0x8c, 0x2d, 0x70, 0xea,
];

/// The Ancillary Resource ID of a Target Frame (ST 2067-50:2018 §8.2.5.4):
/// a version 5 UUID (RFC 4122 §4.3) of the SHA-1 hash of the resource, in
/// the name space of §8.2.5.4.
pub fn ancillary_resource_id(resource: &[u8]) -> Uuid {
    use sha1::{Digest, Sha1};
    let name = Sha1::digest(resource);
    let mut h = Sha1::new();
    h.update(TARGET_FRAME_NAMESPACE);
    h.update(name);
    let d = h.finalize();
    let mut b = [0u8; 16];
    b.copy_from_slice(&d[..16]);
    b[6] = (b[6] & 0x0f) | 0x50;
    b[8] = (b[8] & 0x3f) | 0x80;
    Uuid::from_bytes(b)
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in bytes {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    !c
}

/// A 1×1 black PNG of 16-bit RGB (ST 2067-50:2018 Annex B: bit depth 16,
/// colour type 2, no interlace, no PLTE, gAMA, iCCP or sRGB chunk), its
/// image data one stored deflate block.
pub fn target_frame_png() -> Vec<u8> {
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        out.extend((data.len() as u32).to_be_bytes());
        let mut crc_in = kind.to_vec();
        crc_in.extend_from_slice(data);
        out.extend_from_slice(&crc_in);
        out.extend(crc32(&crc_in).to_be_bytes());
    };
    chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 16, 2, 0, 0, 0]);
    // One scanline: filter type 0, then R, G and B of 16 bits.
    let raw = [0u8; 7];
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + u32::from(x)) % 65521;
        b = (b + a) % 65521;
    }
    let mut z = vec![0x78, 0x01, 0x01];
    z.extend((raw.len() as u16).to_le_bytes());
    z.extend((!(raw.len() as u16)).to_le_bytes());
    z.extend_from_slice(&raw);
    z.extend(((b << 16) | a).to_be_bytes());
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    out
}

/// Builder of an ACES Image Track File for Application #5 (ST 2067-50:2018
/// with ST 2065-5:2016): ACES images frame-wrapped (§8.2.1) with the ACES
/// picture element key (ST 2065-5 §7.1), an RGBA Picture Essence
/// Descriptor filled in as ST 2065-5 Tables 10 and 16 ask, a
/// ContainerConstraintsSubDescriptor (ST 379-2 §7), an ACES Picture
/// SubDescriptor with all four Mastering Display items (§8.2.4) and one
/// Target Frame: a PNG in a Generic Stream partition of its own (§8.2.1)
/// with its Target Frame SubDescriptor (§8.2.5).
///
/// The images are dummies of constant size that start with the ST 2065-4
/// magic number: imferno does not decode them.
#[derive(Debug, Clone)]
pub struct AcesBuilder {
    pub seed: u64,
    pub frames: u64,
    pub width: u32,
    pub height: u32,
    pub edit_rate: Rate,
    /// Bytes of each image.
    pub image_size: usize,
    /// `None`: derived from the seed.
    pub timestamp: Option<Timestamp>,
    pub role: String,
}

/// The BodySID of the Generic Stream partition of the Target Frame.
pub const TARGET_FRAME_SID: u32 = 3;

impl TrackFile {
    /// A frame-wrapped ACES Image Track File.
    pub fn aces() -> AcesBuilder {
        AcesBuilder {
            seed: 1,
            frames: 3,
            width: 1920,
            height: 1080,
            edit_rate: Rate::new(24, 1),
            image_size: 64,
            timestamp: None,
            role: "picture".into(),
        }
    }
}

impl AcesBuilder {
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }
    pub fn role(mut self, role: impl Into<String>) -> Self {
        self.role = role.into();
        self
    }
    pub fn frames(mut self, frames: u64) -> Self {
        self.frames = frames;
        self
    }
    pub fn width(mut self, width: u32) -> Self {
        self.width = width;
        self
    }
    pub fn height(mut self, height: u32) -> Self {
        self.height = height;
        self
    }
    pub fn edit_rate(mut self, num: i32, den: i32) -> Self {
        self.edit_rate = Rate::new(num, den);
        self
    }

    pub fn build(self) -> TrackFile {
        let reg = register();
        let e = |s: &str| reg.element(s);
        let id = derived_uuid(self.seed, &format!("{}/package", self.role));
        let name = format!("aces_{id}");
        let u = |label: &str| derived_uuid(self.seed, &format!("{id}/{label}"));
        let gcd = {
            let (mut a, mut b) = (self.width, self.height);
            while b != 0 {
                (a, b) = (b, a % b);
            }
            a.max(1)
        };
        // ST 2065-5:2016 §10.3.1: B, G and R of 16-bit half floats (253).
        let mut layout = vec![b'B', 253, b'G', 253, b'R', 253];
        layout.resize(16, 0);
        let d = LocalSet::new(reg.set_key("RGBADescriptor"))
            .with(
                e("PictureCompression"),
                val::ul(reg.label("ACESUncompressedMonoscopicWithoutAlpha")),
            )
            .with(e("FrameLayout"), val::u8(0))
            .with(e("StoredWidth"), val::u32(self.width))
            .with(e("StoredHeight"), val::u32(self.height))
            .with(e("DisplayWidth"), val::u32(self.width))
            .with(e("DisplayHeight"), val::u32(self.height))
            .with(e("DisplayXOffset"), val::i32(0))
            .with(e("DisplayYOffset"), val::i32(0))
            .with(
                e("ImageAspectRatio"),
                val::rational((self.width / gcd) as i32, (self.height / gcd) as i32),
            )
            .with(
                e("VideoLineMap"),
                val::batch(&[val::i32(0), val::i32(0)], 4),
            )
            .with(
                e("TransferCharacteristic"),
                val::ul(reg.label("TransferCharacteristic_linear")),
            )
            .with(
                e("ColorPrimaries"),
                val::ul(reg.label("ColorPrimaries_ACES")),
            )
            .with(e("ScanningDirection"), val::u8(0))
            .with(e("PixelLayout"), layout);
        let constraints = LocalSet::new(reg.set_key("ContainerConstraintsSubDescriptor"))
            .with(e("InstanceID"), val::uuid(u("constraints")));
        // §8.2.4: the Mastering Display items of a display with the
        // primaries and white point of ITU-R BT.709, 100 cd/m².
        let chroma = |x: u16, y: u16| [val::u16(x), val::u16(y)].concat();
        let aces_id = u("aces-picture");
        let aces = LocalSet::new(reg.set_key("ACESPictureSubDescriptor"))
            .with(e("InstanceID"), val::uuid(aces_id))
            .with(e("ACESAuthoringInformation"), val::utf16("imferno-builder"))
            .with(
                e("ACESMasteringDisplayPrimaries"),
                [
                    chroma(32000, 16500),
                    chroma(15000, 30000),
                    chroma(7500, 3000),
                ]
                .concat(),
            )
            .with(
                e("ACESMasteringDisplayWhitePointChromaticity"),
                chroma(15635, 16450),
            )
            .with(
                e("ACESMasteringDisplayMaximumLuminance"),
                val::u32(1_000_000),
            )
            .with(e("ACESMasteringDisplayMinimumLuminance"), val::u32(500));
        let png = target_frame_png();
        let target = LocalSet::new(reg.set_key("TargetFrameSubDescriptor"))
            .with(e("InstanceID"), val::uuid(u("target-frame")))
            .with(
                e("TargetFrameAncillaryResourceID"),
                val::uuid(ancillary_resource_id(&png)),
            )
            .with(e("MediaType"), val::utf16("image/png"))
            .with(e("TargetFrameIndex"), val::u64(0))
            .with(
                e("TargetFrameTransferCharacteristic"),
                val::ul(reg.label("TransferCharacteristic_ITU709")),
            )
            .with(
                e("TargetFrameColorPrimaries"),
                val::ul(reg.label("ColorPrimaries_ITU709")),
            )
            .with(e("TargetFrameComponentMaxRef"), val::u32(65535))
            .with(e("TargetFrameComponentMinRef"), val::u32(0))
            .with(e("TargetFrameEssenceStreamID"), val::u32(TARGET_FRAME_SID))
            .with(e("ACESPictureSubDescriptorInstanceID"), val::uuid(aces_id))
            .with(
                e("TargetFrameViewingEnvironment"),
                val::ul(reg.label("HDTVReferenceViewingEnvironment")),
            );
        // ST 2065-5 §7.1 Table 2: picture item 15h, one element,
        // frame-wrapped ACES 12h, element 1.
        let track_number = 0x1501_1201;
        let container = reg.label("MXFGCFrameWrappedACESPictures");
        let stamp = self
            .timestamp
            .unwrap_or_else(|| Timestamp::from_seed(self.seed));
        let (sets, _) = Skeleton {
            seed: self.seed,
            id,
            name: &name,
            edit_rate: self.edit_rate,
            duration: self.frames,
            data_definition: "PictureEssenceTrack",
            track_number,
            essence_container: container,
            descriptor: d,
            sub_descriptors: vec![constraints, aces, target],
            timestamp: stamp,
        }
        .build();
        // ST 2065-4: the magic number 76 2f 31 01 and version 2, then the
        // rest of the image as zeros.
        let image = |i: u64| {
            let mut v = vec![0x76, 0x2f, 0x31, 0x01, 2, 0, 0, 0];
            v.push((i & 0xff) as u8);
            v.resize(self.image_size.max(9), 0);
            v
        };
        let essence = Essence {
            key: gc_element_key(track_number),
            wrapping: Wrapping::Frame,
            elements: (0..self.frames).map(image).collect(),
            length: BerLength::Fixed(4),
        };
        let mut m = model(
            self.seed,
            id,
            sets,
            container,
            essence,
            IndexTable::Vbr {
                flags: 0x80,
                delta_entry: true,
            },
            self.edit_rate,
        );
        m.generic_streams.push(crate::mxf::GenericStream {
            body_sid: TARGET_FRAME_SID,
            data: png,
        });
        TrackFile {
            seed: self.seed,
            role: self.role.clone(),
            kind: EssenceKind::Picture,
            id,
            edit_rate: self.edit_rate,
            duration: self.frames,
            model: m,
            file_name: format!("{name}.mxf"),
            klv_ops: Vec::new(),
            content: None,
        }
    }
}

#[cfg(test)]
mod plugin_tests {
    use super::*;

    fn contains(hay: &[u8], needle: &str) -> bool {
        hay.windows(needle.len()).any(|w| w == needle.as_bytes())
    }

    /// Every built Track File names its supplier, the picture codestreams
    /// and the timed text document carry the provenance of the Track File.
    #[test]
    fn essence_says_where_it_comes_from() {
        let line = crate::readme::essence_provenance("trackfile/picture/x");
        assert!(line.starts_with("Imferno testing materials. (C) JP Wesselink. MIT License. "));
        let picture = TrackFile::picture_j2k(App::App2E(crate::edition::App2E::V2020))
            .role("trackfile/picture/x")
            .build()
            .bytes();
        assert!(contains(&picture, &line));
        let supplier: Vec<u8> = "JP Wesselink"
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        assert!(picture.windows(supplier.len()).any(|w| w == supplier));

        let tt = TrackFile::timed_text().role("trackfile/timed-text/y");
        let doc = tt.default_document();
        let line = crate::readme::essence_provenance("trackfile/timed-text/y");
        assert!(doc.contains(&format!("<ttm:desc>{line}</ttm:desc>")));
        assert!(doc.contains(&format!(
            "<ttm:copyright>{}</ttm:copyright>",
            crate::readme::essence_copyright()
        )));
        assert!(doc.contains(
            "<span tts:color=\"#f97316\">Imferno testing materials.</span> (C) JP Wesselink. \
MIT License.<br/>https://github.com/jpwesselink/imferno</p>"
        ));
        assert!(FONT.starts_with(&[0, 1, 0, 0]));
    }

    /// An interlaced picture: two field codestreams of half the frame
    /// height per edit unit, ST 422 I1, the descriptor of a field.
    #[test]
    fn an_interlaced_picture_has_two_fields_a_frame() {
        let reg = register();
        let tf = TrackFile::picture_j2k(App::App2E(crate::edition::App2E::V2020))
            .color(ColorModel::YCbCr422)
            .edit_rate(25, 1)
            .frames(3)
            .interlaced(true)
            .build();
        assert_eq!(tf.model.essence.wrapping, Wrapping::Interlaced);
        assert_eq!(tf.model.essence.elements.len(), 6);
        assert_eq!(tf.model.duration(), 3);
        assert_eq!(
            tf.model.essence.key,
            gc_element_key(0x1502_0801),
            "two elements of number 1"
        );
        let d = tf
            .model
            .sets("CDCIDescriptor")
            .next()
            .expect("a CDCI descriptor");
        assert_eq!(d.get(&reg.element("FrameLayout")), Some(&[1u8][..]));
        assert_eq!(d.get(&reg.element("FieldDominance")), Some(&[1u8][..]));
        assert_eq!(
            d.get(&reg.element("StoredHeight")),
            Some(&540u32.to_be_bytes()[..])
        );
        assert_eq!(
            d.get(&reg.element("ContainerFormat")),
            Some(&reg.label("MXFGCI1InterlacedFrame1FieldKLV").0[..])
        );
        let sub = tf
            .model
            .sets("JPEG2000SubDescriptor")
            .next()
            .expect("a sub-descriptor");
        assert_eq!(
            sub.get(&reg.element("Ysiz")),
            Some(&540u32.to_be_bytes()[..])
        );
    }

    #[test]
    fn target_frame_png_chunks_carry_their_crc() {
        let png = target_frame_png();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
        // The CRC of an empty IEND chunk (ISO/IEC 15948).
        assert!(png.ends_with(&[b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82]));
        // IHDR: 1×1, 16 bits, colour type 2.
        assert_eq!(&png[16..26], &[0, 0, 0, 1, 0, 0, 0, 1, 16, 2]);
    }

    #[test]
    fn ancillary_resource_id_is_a_version_5_uuid() {
        let id = ancillary_resource_id(&target_frame_png());
        assert_eq!(id.get_version_num(), 5);
        assert_ne!(id, ancillary_resource_id(b"other"));
    }

    #[test]
    fn plugin_track_files_have_their_descriptors() {
        let sadm = TrackFile::sadm().build();
        assert_eq!(sadm.kind, EssenceKind::Sadm);
        assert_eq!(sadm.mga_soundfield_link_ids().len(), 1);
        let adm = TrackFile::audio_pcm(48_000, 2).adm(true).build();
        assert_eq!(adm.kind, EssenceKind::Adm);
        assert!(adm
            .model
            .sets("AudioChannelLabelSubDescriptor")
            .next()
            .is_none());
        let aces = TrackFile::aces().build();
        assert_eq!(aces.model.generic_streams.len(), 1);
        assert!(aces.model.sets("TargetFrameSubDescriptor").next().is_some());
    }

    fn iab_frames(n: usize) -> Vec<u8> {
        let b = TrackFile::iab();
        (0..n).flat_map(|_| b.frame()).collect()
    }

    /// The sub-elements of IAFrame `n` (ElementID, first field), walking
    /// the frames by their lengths and the sub-elements by their sizes.
    fn sub_elements(bytes: &[u8], n: usize) -> Vec<(u32, u32)> {
        let len = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let mut pos = 0;
        for _ in 0..n {
            let p = len(pos + 1);
            pos += 10 + p + len(pos + 6 + p);
        }
        let mut k = pos + 10;
        assert_eq!(plex8(bytes, &mut k), Some(0x08));
        plex8(bytes, &mut k).unwrap();
        k += 2;
        plex8(bytes, &mut k).unwrap();
        let count = plex8(bytes, &mut k).unwrap();
        (0..count)
            .map(|_| {
                let id = plex8(bytes, &mut k).unwrap();
                let size = plex8(bytes, &mut k).unwrap() as usize;
                let mut m = k;
                let first = plex8(bytes, &mut m).unwrap();
                k += size;
                (id, first)
            })
            .collect()
    }

    #[test]
    fn iab_sub_elements_are_inserted_and_removed() {
        let mut b = iab_frames(3);
        // A minimal IAFrame element: ElementSize 4, the four fields.
        assert_eq!(&b[10..16], [0x08, 4, 0x01, 0x10, 0x00, 0x00]);
        let grew =
            edit_iab_sub_elements(&mut b, None, IabSubEdit::Insert(IabElement::Pcm(1))).unwrap();
        // 6000 bytes of silence (2000 24-bit samples at 24 fps), the
        // AudioDataID, a 3-byte ElementID and ElementSize, and the IAFrame
        // ElementSize widened from 1 to 3 bytes.
        assert_eq!(grew, [6000 + 1 + 3 + 3 + 2; 3]);
        edit_iab_sub_elements(&mut b, Some(1), IabSubEdit::Insert(IabElement::bed(300))).unwrap();
        edit_iab_sub_elements(&mut b, Some(1), IabSubEdit::Insert(IabElement::Dlc(2))).unwrap();
        assert_eq!(sub_elements(&b, 0), [(0x400, 1)]);
        assert_eq!(sub_elements(&b, 1), [(0x400, 1), (0x10, 300), (0x200, 2)]);
        assert_eq!(sub_elements(&b, 2), [(0x400, 1)]);
        let grew = edit_iab_sub_elements(&mut b, Some(1), IabSubEdit::Remove(IabElement::bed(300)))
            .unwrap();
        assert_eq!(grew[0], 0);
        assert!(grew[1] < 0);
        assert_eq!(sub_elements(&b, 1), [(0x400, 1), (0x200, 2)]);
        // Nothing to remove, or no such frame.
        assert!(
            edit_iab_sub_elements(&mut b, None, IabSubEdit::Remove(IabElement::bed(1))).is_err()
        );
        assert!(
            edit_iab_sub_elements(&mut b, Some(3), IabSubEdit::Insert(IabElement::bed(1))).is_err()
        );
        // The header codes are found behind a wide ElementSize.
        assert_eq!(
            set_iab_frame_code(&mut b, Some(2), IabField::FrameRate, 1),
            3
        );
        assert_eq!(sub_elements(&b, 2), [(0x400, 1)]);
        // An object counts in MaxRendered.
        let mut b = iab_frames(1);
        edit_iab_sub_elements(&mut b, None, IabSubEdit::Insert(IabElement::object(5))).unwrap();
        assert_eq!(b[14], 1);
        assert_eq!(sub_elements(&b, 0), [(0x40, 5)]);
    }

    #[test]
    fn iab_elements_parse_from_recipe_values() {
        assert_eq!(IabElement::parse("bed:3"), Some(IabElement::bed(3)));
        assert_eq!(IabElement::parse("object:0"), Some(IabElement::object(0)));
        assert_eq!(IabElement::parse("pcm:1"), Some(IabElement::Pcm(1)));
        assert_eq!(IabElement::parse("dlc:2"), Some(IabElement::Dlc(2)));
        assert_eq!(IabElement::parse("remap:1"), Some(IabElement::Remap(1)));
        assert_eq!(IabElement::parse("bed"), None);
        assert_eq!(
            IabElement::parse(
                "bed:1,use_case=0xff,channels=1+2,ad=2,text=FX,child=remap:3,child=bed:4@1"
            ),
            Some(IabElement::Bed(IabDefinition {
                meta_id: 1,
                use_case: Some(0xff),
                channels: vec![1, 2],
                audio_description: 2,
                audio_description_text: Some("FX".into()),
                children: vec![IabChild::Remap(3), IabChild::Bed(4, Some(1))],
            }))
        );
        assert_eq!(
            IabElement::parse("object:5,child=zone19,child=user,child=object:6"),
            Some(IabElement::Object(IabDefinition {
                meta_id: 5,
                children: vec![
                    IabChild::Zone19,
                    IabChild::UserData,
                    IabChild::Object(6, None)
                ],
                ..Default::default()
            }))
        );
        // Channels are a bed's; an unknown option or child is refused.
        assert_eq!(IabElement::parse("object:5,channels=1"), None);
        assert_eq!(IabElement::parse("bed:1,size=3"), None);
        assert_eq!(IabElement::parse("bed:1,child=remap:2@1"), None);
        assert_eq!(IabElement::parse("bed:1,ad=0x80"), None);
        assert_eq!(
            IabElement::parse("bed:1,use_case=0xff,channels=1+2,ad=2,text=FX,child=remap:3")
                .unwrap()
                .describe(),
            "a BedDefinition with MetaID 1 (conditional with UseCase FFh; ChannelIDs 1, 2; \
             AudioDescription 82h with the text \"FX\"; holding a BedRemap with MetaID 3)"
        );
    }

    /// The builder's beds keep the bytes they had before they took fields.
    #[test]
    fn a_plain_bed_is_written_as_before() {
        assert_eq!(
            IabElement::bed(1).value(0x10),
            [0x01, 0x03, 0x00, 0x00, 0x00]
        );
    }
}
