//! Application #5 ACES — SMPTE ST 2067-50:2018.
//!
//! | Edition | ApplicationIdentification (§9.1 Table 15)    | Validator    |
//! |---------|----------------------------------------------|--------------|
//! | 2018    | `http://www.smpte-ra.org/ns/2067-50/2017`    | [`App5_2018`] |
//!
//! Findings are reported per rule of [`crate::catalogue::st2067_50`]. The
//! checks run on the CPL: ApplicationIdentification, the image essence
//! descriptors the Main Image Resources use (ST 2065-5:2016, which §5.2
//! applies, through the CPL copy ST 2067-2:2016 §6.8 requires), the ACES
//! Picture and Target Frame SubDescriptors, homogeneity (§9.2), frame rate
//! (§6.3.3) and Segment duration (§9.4). The ACES images and Target Frame
//! files inside the Track Files are not read; every Application #5 CPL gets
//! an `IMFERNO:Cpl/ApplicationNotFullyValidated` notice that says so.

use std::collections::BTreeMap;

use super::app2e::application_identification_includes;
use super::ConstraintsValidator;
use crate::assetmap::ImfUuid;
use crate::assetmap::SmpteUl;
use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::catalogue::st2067_50::{self, St2067_50Edition};
use crate::cpl::{
    ColorPrimaries, CompositionPlaylist, EditRate, EssenceDescriptor, RGBADescriptor,
    TransferCharacteristic, VideoCodec,
};
use crate::diagnostics::rule::Rule;
use crate::diagnostics::{Location, ValidationIssue};

/// MXF-GC Frame-wrapped ACES Pictures (ST 2065-5:2016 Table 5).
const FRAME_WRAPPED_ACES: &str = "urn:smpte:ul:060e2b34.0401010d.0d010301.02190100";
/// MXF-GC Clip-wrapped ACES Pictures (ST 2065-5:2016 Table 6).
const CLIP_WRAPPED_ACES: &str = "urn:smpte:ul:060e2b34.0401010d.0d010301.02190200";
/// Viewing Environment labels (ST 2067-50:2018 Tables 12, 13, 14).
const VIEWING_ENVIRONMENTS: [&str; 3] = [
    "urn:smpte:ul:060e2b34.0401010d.04100101.01010000",
    "urn:smpte:ul:060e2b34.0401010d.04100101.01020000",
    "urn:smpte:ul:060e2b34.0401010d.04100101.01030000",
];
/// Added to the detail of a finding about an absent descriptor item.
const ABSENT_IN_CPL: &str = "The item is absent in the CPL copy of the descriptor: either it is \
     missing in the Track File or it was left out of the CPL (ST 2067-2:2016 §6.8).";
/// §8.2.1: no more than 500 Target Frames per Image Track File.
const MAX_TARGET_FRAMES: usize = 500;

/// What the notice says was not validated when only the CPL was read.
const NOT_CHECKED: &str = "the ACES images in the Image Track Files (ST 2065-4 \
     image layout, half-float pixels, the identical image header attributes and \
     image size of ST 2065-5:2016 Clause 6, the picture element keys and \
     one-image-per-partition rule of ST 2065-5:2016 §7 and §9.2, the descriptor \
     values derived from the ACES header: Stored and Display size and offsets, \
     Aspect Ratio, and whether PixelLayout and the alpha of the picture coding \
     label match the image channels), the Target Frames (the Generic Stream \
     partitions and Ancillary Resource wrapping of §8.2.1, the SHA-1 \
     derivation of the Ancillary Resource ID of §8.2.5.4, the TIFF and PNG \
     constraints of Annexes B and C), the syntax of the ACES Mastering Display \
     values (§8.2.4.5 to §8.2.4.8), the Target Frame Transfer Characteristic \
     and Color Primaries values (§8.2.5.7, §8.2.5.8), whether the RGBA \
     descriptor strongly references as many Target Frame SubDescriptors as the \
     file has Target Frame Ancillary Resources (§8.2.5.1), the Segment duration \
     against audio sample rates other than those of WAVE PCM and IAB \
     descriptors in the CPL (§9.4), the shim parameters of §5.3, and whether the \
     Track File header metadata matches the CPL copy of its descriptor";

/// What stays not validated once the Image Track Files were read too
/// (picture element keys, image sizes, Target Frame partitions, count,
/// format and the TIFF and PNG constraints are then checked).
const NOT_CHECKED_TRACK_FILES_READ: &str = "the ACES image content (ST 2065-4 \
     image layout, half-float pixels, the identical image header attributes of \
     ST 2065-5:2016 Clause 6, the descriptor values derived from the ACES \
     header: Stored and Display size and offsets, Aspect Ratio, and whether \
     PixelLayout and the alpha of the picture coding label match the image \
     channels), the ST 429-5 wrapping of the Target Frames (§8.2.1) and the \
     SHA-1 derivation of their Ancillary Resource IDs (§8.2.5.4), the syntax of \
     the ACES Mastering Display values (§8.2.4.5 to §8.2.4.8), the Target Frame \
     Transfer Characteristic and Color Primaries values (§8.2.5.7, §8.2.5.8), \
     the Segment duration against audio sample rates other than those of WAVE \
     PCM and IAB descriptors in the CPL (§9.4), the shim parameters of §5.3, and \
     whether the Track File header metadata matches the CPL copy of its \
     descriptor";

/// The start of the detail of the Application #5 coverage notice.
const NOTICE_MARK: &str = "validated on the CPL; not validated: ";

/// Narrow the Application #5 coverage notice of a CPL once its Image Track
/// Files were read: `all` when every Image Track File of its Main Image
/// Resources was read, otherwise only some were. Other notices are left
/// alone.
pub(crate) fn narrow_notice_track_files_read(issue: &mut ValidationIssue, all: bool) {
    let Some(detail) = issue.detail.as_deref() else {
        return;
    };
    let Some(at) = detail.find(NOTICE_MARK) else {
        return;
    };
    if !issue.is(&imferno::ApplicationNotFullyValidated) || !detail.contains(NOT_CHECKED) {
        return;
    }
    let edition = detail[..at].trim_end().to_string();
    if all {
        issue.message = "Checked the ACES application rules on the CPL and the image track \
                         files; the ACES image content was not decoded."
            .into();
        issue.detail = Some(format!(
            "{edition} validated on the CPL and the Image Track Files; not validated: \
             {NOT_CHECKED_TRACK_FILES_READ}"
        ));
    } else {
        issue.message = "Checked the ACES application rules on the CPL and some image track \
                         files; the others were not read."
            .into();
        issue.detail = Some(format!(
            "{edition} validated on the CPL and the Image Track Files that were read; not \
             validated: {NOT_CHECKED_TRACK_FILES_READ}; and, for the Image Track Files that \
             were not read, {NOT_CHECKED}"
        ));
    }
}

/// The Track File Ids of the Main Image Resources of `cpl`.
pub(crate) fn main_image_track_files(cpl: &CompositionPlaylist) -> Vec<ImfUuid> {
    let mut ids = Vec::new();
    for segment in &cpl.segment_list.segments {
        for seq in &segment.sequence_list.main_image_sequences {
            for r in &seq.resource_list.resources {
                if let Some(id) = r.track_file_id {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
            }
        }
    }
    ids
}

/// The Application #5 checks of one edition.
pub struct App5 {
    edition: St2067_50Edition,
}

/// How an image descriptor is used by the Main Image Resources.
#[derive(Default)]
struct Use {
    /// Longest IntrinsicDuration of a Resource using it: the essence length.
    duration: Option<u64>,
}

impl App5 {
    /// A validator for `edition`.
    pub fn new(edition: St2067_50Edition) -> Self {
        Self { edition }
    }

    fn issue(
        &self,
        rule: &'static Rule<St2067_50Edition>,
        message: impl Into<String>,
    ) -> ValidationIssue {
        ValidationIssue::from_rule(rule, self.edition, message)
    }

    /// Run every check of the edition.
    pub fn validate(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();
        self.validate_application_identification(cpl, &mut issues);
        let (uses, stereo, mono) = self.image_resources(cpl, &mut issues);
        let descriptors: Vec<(&EssenceDescriptor, Use)> = uses
            .into_iter()
            .filter_map(|(id, u)| find_descriptor(cpl, &id).map(|d| (d, u)))
            .collect();
        for (ed, u) in &descriptors {
            self.validate_descriptor(cpl, ed, u, &mut issues);
        }
        self.validate_homogeneity(cpl, &descriptors, stereo, mono, &mut issues);
        self.validate_segment_duration(cpl, &mut issues);
        issues.push(
            ValidationIssue::from_rule(
                &imferno::ApplicationNotFullyValidated,
                ImfernoEdition::Current,
                "Checked the ACES application rules on the CPL only: the ACES images and Target \
                 Frames in the track files were not read.",
            )
            .with_detail(format!(
                "{} validated on the CPL; not validated: {NOT_CHECKED}",
                self.edition.name()
            ))
            .with_location(Location::new().with_cpl(cpl.id)),
        );
        issues
    }

    /// §9.1: ApplicationIdentification shall include the Table 15 value.
    fn validate_application_identification(
        &self,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let uri = self.edition.application_identification_uri();
        let app_id = cpl
            .extension_properties
            .as_ref()
            .and_then(|ext| ext.application_identification.as_deref());
        if app_id.is_some_and(|ids| application_identification_includes(ids, uri)) {
            return;
        }
        issues.push(
            self.issue(
                &st2067_50::ApplicationIdentification,
                "The CPL does not declare Application #5 (ACES) in its ApplicationIdentification.",
            )
            .with_detail(match app_id {
                Some(ids) => format!("ApplicationIdentification '{ids}' does not include '{uri}'"),
                None => format!("ApplicationIdentification is absent; §9.1 requires '{uri}'"),
            })
            .with_location(Location::new().with_cpl(cpl.id)),
        );
    }

    /// The image descriptors the Main Image Resources use, in order of first
    /// use, whether stereoscopic and monoscopic Resources occur, and the
    /// §6.3.3 check of each Resource's Edit Rate.
    fn image_resources(
        &self,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) -> (Vec<(String, Use)>, bool, bool) {
        let mut order: Vec<String> = Vec::new();
        let mut uses: BTreeMap<String, Use> = BTreeMap::new();
        let (mut stereo, mut mono) = (false, false);
        for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
            for seq in &segment.sequence_list.main_image_sequences {
                for r in &seq.resource_list.resources {
                    if let Some(er) = r.edit_rate.or(cpl.edit_rate) {
                        if er.numerator == 0 || er.denominator == 0 {
                            issues.push(
                                self.issue(
                                    &st2067_50::FrameRate,
                                    "An image Resource's edit rate is not a positive frame rate.",
                                )
                                .with_detail(format!(
                                    "Resource {} edit rate {}/{}; §6.3.3: n and d shall both be \
                                     greater than zero",
                                    r.id, er.numerator, er.denominator
                                ))
                                .with_location(
                                    Location::new().with_cpl(cpl.id).with_segment(seg_idx),
                                ),
                            );
                        }
                    }
                    let eyes = r.stereo_eyes();
                    let encodings: Vec<String> = if eyes.is_empty() {
                        mono = true;
                        r.source_encoding.iter().map(|e| e.to_string()).collect()
                    } else {
                        stereo = true;
                        eyes.iter()
                            .filter_map(|(_, e)| e.source_encoding.as_ref())
                            .map(|e| e.to_string())
                            .collect()
                    };
                    for id in encodings {
                        if !uses.contains_key(&id) {
                            order.push(id.clone());
                        }
                        let u = uses.entry(id).or_default();
                        u.duration = Some(u.duration.unwrap_or(0).max(r.intrinsic_duration));
                    }
                }
            }
        }
        let list = order
            .into_iter()
            .map(|id| {
                let u = uses.remove(&id).unwrap_or_default();
                (id, u)
            })
            .collect();
        (list, stereo, mono)
    }

    fn validate_descriptor(
        &self,
        cpl: &CompositionPlaylist,
        ed: &EssenceDescriptor,
        u: &Use,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let Some(rgba) = &ed.rgba_descriptor else {
            let (kind, container, coding) = match &ed.cdci_descriptor {
                Some(cdci) => (
                    "CDCIDescriptor",
                    cdci.container_format.as_deref(),
                    cdci.picture_compression.as_ref(),
                ),
                None => ("descriptor", None, None),
            };
            let loc = Location::new().with_cpl(cpl.id).with_path(format!(
                "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]/{kind}",
                ed.id
            ));
            issues.push(
                self.issue(
                    &st2067_50::ImageDescriptorNotRgba,
                    "The image track file is not described by an RGBA descriptor, as ACES requires.",
                )
                .with_detail(format!(
                    "EssenceDescriptor {} used by a Main Image Resource is a {kind}; §8.2.1 \
                     requires an RGBA Picture Essence Descriptor",
                    ed.id
                ))
                .with_location(loc.clone()),
            );
            if let Some(cdci) = &ed.cdci_descriptor {
                self.check_container(container, &loc, issues);
                self.check_coding(coding, &loc, issues);
                self.check_colorimetry(
                    cdci.transfer_characteristic.as_ref(),
                    cdci.color_primaries.as_ref(),
                    &loc,
                    issues,
                );
            }
            return;
        };
        let loc = Location::new().with_cpl(cpl.id).with_path(format!(
            "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]/RGBADescriptor",
            ed.id
        ));
        self.check_container(rgba.container_format.as_deref(), &loc, issues);
        self.check_coding(rgba.picture_compression.as_ref(), &loc, issues);
        self.check_colorimetry(
            rgba.transfer_characteristic.as_ref(),
            rgba.color_primaries.as_ref(),
            &loc,
            issues,
        );
        self.check_items(rgba, &loc, issues);
        self.check_pixel_layout(rgba, &loc, issues);
        if let Some(er) = rgba.sample_rate {
            if er.numerator == 0 || er.denominator == 0 {
                issues.push(
                    self.issue(
                        &st2067_50::FrameRate,
                        "The image sample rate is not a positive frame rate.",
                    )
                    .with_detail(format!(
                        "SampleRate {}/{}; §6.3.3: n and d shall both be greater than zero",
                        er.numerator, er.denominator
                    ))
                    .with_location(loc.clone()),
                );
            }
        }
        self.check_sub_descriptors(rgba, u, &loc, issues);
    }

    /// §8.2.1 and ST 2065-5:2016 §8.1: frame-wrapped ACES container label.
    fn check_container(
        &self,
        container: Option<&str>,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let (message, detail) = match container {
            Some(c) if ul_eq(c, FRAME_WRAPPED_ACES) => return,
            Some(c) if ul_eq(c, CLIP_WRAPPED_ACES) => (
                "The ACES image essence is clip-wrapped; Application #5 requires frame wrapping.",
                format!("ContainerFormat {c}; §8.2.1 requires {FRAME_WRAPPED_ACES}"),
            ),
            Some(c) => (
                "The image essence container is not frame-wrapped ACES.",
                format!(
                    "ContainerFormat {c}; §8.2.1 and ST 2065-5:2016 Table 5 require {FRAME_WRAPPED_ACES}"
                ),
            ),
            None => (
                "The image descriptor does not name its essence container.",
                format!(
                    "ContainerFormat is absent; §8.2.1 requires {FRAME_WRAPPED_ACES}. {ABSENT_IN_CPL}"
                ),
            ),
        };
        issues.push(
            self.issue(&st2067_50::EssenceContainer, message)
                .with_detail(detail)
                .with_location(loc.clone()),
        );
    }

    /// ST 2065-5:2016 §8.2, Table 10: an ACES picture coding label.
    fn check_coding(
        &self,
        coding: Option<&VideoCodec>,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let (message, detail) = match coding {
            Some(VideoCodec::Aces) => return,
            Some(c) => (
                "The image is not coded as ACES.",
                format!(
                    "PictureCompression {c}; ST 2065-5:2016 §8.2 requires \
                     060e2b34.0401010d.04010202.03040100 or .03040200"
                ),
            ),
            None => (
                "The image descriptor has no Picture Essence Coding.",
                "PictureCompression is absent; ST 2065-5:2016 Table 10: shall be present".into(),
            ),
        };
        issues.push(
            self.issue(&st2067_50::PictureEssenceCoding, message)
                .with_detail(detail)
                .with_location(loc.clone()),
        );
    }

    /// ST 2065-5:2016 §10.2.5 and §10.2.6.
    fn check_colorimetry(
        &self,
        tc: Option<&TransferCharacteristic>,
        cp: Option<&ColorPrimaries>,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let tc = match tc {
            Some(TransferCharacteristic::Linear) => None,
            Some(tc) => Some((
                "The image transfer characteristic is not linear, as ACES requires.",
                format!(
                    "TransferCharacteristic {tc}; ST 2065-5:2016 §10.2.5 requires \
                     060e2b34.04010106.04010101.01060000 (linear)"
                ),
            )),
            None => Some((
                "The image descriptor has no Transfer Characteristic.",
                "TransferCharacteristic is absent; ST 2065-5:2016 Table 10: shall be present"
                    .into(),
            )),
        };
        if let Some((message, detail)) = tc {
            issues.push(
                self.issue(&st2067_50::TransferCharacteristic, message)
                    .with_detail(detail)
                    .with_location(loc.clone()),
            );
        }
        let cp = match cp {
            Some(ColorPrimaries::Aces) => None,
            Some(cp) => Some((
                "The image color primaries are not the ACES primaries.",
                format!(
                    "ColorPrimaries {cp}; ST 2065-5:2016 §10.2.6 requires \
                     060e2b34.0401010d.04010101.03070000 (ACES)"
                ),
            )),
            None => Some((
                "The image descriptor has no Color Primaries.",
                "ColorPrimaries is absent; ST 2065-5:2016 Table 10: shall be present".into(),
            )),
        };
        if let Some((message, detail)) = cp {
            issues.push(
                self.issue(&st2067_50::ColorPrimaries, message)
                    .with_detail(detail)
                    .with_location(loc.clone()),
            );
        }
    }

    /// ST 2065-5:2016 Tables 10 and 16: items that shall not be present,
    /// Frame Layout, sampled area, Video Line Map, Scanning Direction.
    fn check_items(
        &self,
        rgba: &RGBADescriptor,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let present: Vec<&str> = [
            ("SignalStandard", rgba.signal_standard.is_some()),
            ("StoredF2Offset", rgba.stored_f2_offset.is_some()),
            ("DisplayF2Offset", rgba.display_f2_offset.is_some()),
            (
                "ActiveFormatDescriptor",
                rgba.active_format_descriptor.is_some(),
            ),
            ("AlphaTransparency", rgba.alpha_transparency.is_some()),
            (
                "ImageAlignmentOffset",
                rgba.image_alignment_offset.is_some(),
            ),
            ("ImageStartOffset", rgba.image_start_offset.is_some()),
            ("ImageEndOffset", rgba.image_end_offset.is_some()),
            ("FieldDominance", rgba.field_dominance.is_some()),
            ("CodingEquations", rgba.coding_equations.is_some()),
            ("ComponentMaxRef", rgba.component_max_ref.is_some()),
            ("ComponentMinRef", rgba.component_min_ref.is_some()),
            ("AlphaMaxRef", rgba.alpha_max_ref.is_some()),
            ("AlphaMinRef", rgba.alpha_min_ref.is_some()),
            ("Palette", rgba.palette.is_some()),
            ("PaletteLayout", rgba.palette_layout.is_some()),
        ]
        .into_iter()
        .filter_map(|(name, p)| p.then_some(name))
        .collect();
        if !present.is_empty() {
            issues.push(
                self.issue(
                    &st2067_50::DescriptorItemNotAllowed,
                    format!(
                        "The image descriptor has {} that an ACES track file must not carry.",
                        if present.len() == 1 {
                            "an item"
                        } else {
                            "items"
                        }
                    ),
                )
                .with_detail(format!(
                    "Present: {}; ST 2065-5:2016 Tables 10 and 16: shall not be present",
                    present.join(", ")
                ))
                .with_location(loc.clone()),
            );
        }

        match rgba.frame_layout.as_deref() {
            Some("FullFrame") => {}
            other => issues.push(
                self.issue(
                    &st2067_50::FrameLayout,
                    match other {
                        Some(_) => "The image frame layout is not full frame, as ACES requires.",
                        None => "The image descriptor has no Frame Layout.",
                    },
                )
                .with_detail(format!(
                    "FrameLayout {}; ST 2065-5:2016 Table 10: shall be 00h (FullFrame){}",
                    other.unwrap_or("absent"),
                    absent_note(other.is_none())
                ))
                .with_location(loc.clone()),
            ),
        }

        let mut sampled = Vec::new();
        if let (Some(s), Some(st)) = (rgba.sampled_width, rgba.stored_width) {
            if s != st {
                sampled.push(format!("SampledWidth {s} differs from StoredWidth {st}"));
            }
        }
        if let (Some(s), Some(st)) = (rgba.sampled_height, rgba.stored_height) {
            if s != st {
                sampled.push(format!("SampledHeight {s} differs from StoredHeight {st}"));
            }
        }
        for (name, v) in [
            ("SampledXOffset", rgba.sampled_x_offset),
            ("SampledYOffset", rgba.sampled_y_offset),
        ] {
            if let Some(v) = v.filter(|v| *v != 0) {
                sampled.push(format!("{name} is {v}"));
            }
        }
        if !sampled.is_empty() {
            issues.push(
                self.issue(
                    &st2067_50::SampledArea,
                    "The image sampled area is not the whole stored image.",
                )
                .with_detail(format!(
                    "{}; ST 2065-5:2016 Table 10: Sampled Width and Height absent or equal to \
                     Stored Width and Height, offsets absent or 0",
                    sampled.join("; ")
                ))
                .with_location(loc.clone()),
            );
        }

        match &rgba.video_line_map {
            Some(m) if m.values == [0, 0] => {}
            Some(m) => issues.push(
                self.issue(
                    &st2067_50::VideoLineMap,
                    "The image Video Line Map is not {0, 0}, as ACES requires.",
                )
                .with_detail(format!(
                    "VideoLineMap {:?}; ST 2065-5:2016 Table 10: shall be present and equal to \
                     {{00h, 00h}}",
                    m.values
                ))
                .with_location(loc.clone()),
            ),
            None => issues.push(
                self.issue(
                    &st2067_50::VideoLineMap,
                    "The image descriptor has no Video Line Map.",
                )
                .with_detail(format!(
                    "VideoLineMap is absent; ST 2065-5:2016 Table 10: shall be present and equal \
                     to {{00h, 00h}}. {ABSENT_IN_CPL}"
                ))
                .with_location(loc.clone()),
            ),
        }

        match rgba.scanning_direction.as_deref() {
            Some("ScanningDirection_LeftToRightTopToBottom") => {}
            other => issues.push(
                self.issue(
                    &st2067_50::ScanningDirection,
                    match other {
                        Some(_) => {
                            "The image scanning direction is not left to right, top to bottom."
                        }
                        None => "The image descriptor has no ScanningDirection.",
                    },
                )
                .with_detail(format!(
                    "ScanningDirection {}; ST 2065-5:2016 Table 16: shall be present and equal to \
                     00h (LeftToRightTopToBottom){}",
                    other.unwrap_or("absent"),
                    absent_note(other.is_none())
                ))
                .with_location(loc.clone()),
            ),
        }
    }

    /// ST 2065-5:2016 §10.3.1.
    fn check_pixel_layout(
        &self,
        rgba: &RGBADescriptor,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let Some(layout) = &rgba.pixel_layout else {
            issues.push(
                self.issue(
                    &st2067_50::PixelLayout,
                    "The image descriptor has no PixelLayout.",
                )
                .with_detail(format!(
                    "PixelLayout is absent; ST 2065-5:2016 §10.3.1 requires the B, G, R or \
                     A, B, G, R layout of 16-bit half floats (size 253). {ABSENT_IN_CPL}"
                ))
                .with_location(loc.clone()),
            );
            return;
        };
        if pixel_layout_channels(layout).is_none() {
            let found: Vec<String> = layout
                .components
                .iter()
                .map(|c| format!("{} {}", c.code, c.component_size))
                .collect();
            issues.push(
                self.issue(
                    &st2067_50::PixelLayout,
                    "The image PixelLayout is not an ACES layout.",
                )
                .with_detail(format!(
                    "PixelLayout [{}]; ST 2065-5:2016 §10.3.1 requires {{'B',253,'G',253,'R',253}} \
                     or {{'A',253,'B',253,'G',253,'R',253}}, then zeros",
                    found.join(", ")
                ))
                .with_location(loc.clone()),
            );
        }
    }

    /// ST 379-2 §7 (via ST 2065-5:2016 §5), §8.2.4.1, §8.2.1, §8.2.5.
    fn check_sub_descriptors(
        &self,
        rgba: &RGBADescriptor,
        u: &Use,
        loc: &Location,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let subs = rgba.sub_descriptors.as_ref();
        if subs
            .and_then(|s| s.container_constraints_sub_descriptor.as_ref())
            .is_none()
        {
            issues.push(
                self.issue(
                    &st2067_50::ContainerConstraintsSubDescriptorMissing,
                    "The image descriptor has no ContainerConstraintsSubDescriptor.",
                )
                .with_detail(
                    "ST 2065-5:2016 §5 requires an ST 379-2 essence container, and ST 379-2 §7 a \
                     ContainerConstraintsSubDescriptor among the SubDescriptors of the File \
                     Descriptor; ST 2067-2:2016 §6.8 maps it into the CPL",
                )
                .with_location(loc.clone()),
            );
        }
        let Some(subs) = subs else {
            return;
        };
        for aces in &subs.aces_picture_sub_descriptors {
            let items = [
                ("Primaries", aces.mastering_display_primaries.is_some()),
                (
                    "WhitePointChromaticity",
                    aces.mastering_display_white_point_chromaticity.is_some(),
                ),
                (
                    "MaximumLuminance",
                    aces.mastering_display_maximum_luminance.is_some(),
                ),
                (
                    "MinimumLuminance",
                    aces.mastering_display_minimum_luminance.is_some(),
                ),
            ];
            let present = items.iter().filter(|(_, p)| *p).count();
            if present != 0 && present != items.len() {
                let missing: Vec<String> = items
                    .iter()
                    .filter(|(_, p)| !*p)
                    .map(|(n, _)| format!("ACESMasteringDisplay{n}"))
                    .collect();
                issues.push(
                    self.issue(
                        &st2067_50::MasteringDisplayItems,
                        "An ACES Picture SubDescriptor has some, but not all, mastering display items.",
                    )
                    .with_detail(format!(
                        "ACES Picture SubDescriptor {} lacks {}; §8.2.4.1: all or none of the four \
                         items",
                        aces.instance_id.as_deref().unwrap_or("(no InstanceID)"),
                        missing.join(", ")
                    ))
                    .with_location(loc.clone()),
                );
            }
        }

        let frames = &subs.target_frame_sub_descriptors;
        if frames.len() > MAX_TARGET_FRAMES {
            issues.push(
                self.issue(
                    &st2067_50::TargetFrameCount,
                    "The image track file has more than 500 Target Frames.",
                )
                .with_detail(format!(
                    "{} TargetFrameSubDescriptors; §8.2.1: no more than {MAX_TARGET_FRAMES}",
                    frames.len()
                ))
                .with_location(loc.clone()),
            );
        }
        let aces_ids: Vec<String> = subs
            .aces_picture_sub_descriptors
            .iter()
            .filter_map(|a| a.instance_id.as_deref().map(uuid_key))
            .collect();
        for tf in frames {
            let who = tf.instance_id.as_deref().unwrap_or("(no InstanceID)");
            let missing: Vec<&str> = [
                (
                    "TargetFrameAncillaryResourceID",
                    tf.ancillary_resource_id.is_some(),
                ),
                ("MediaType", tf.media_type.is_some()),
                ("TargetFrameIndex", tf.index.is_some()),
                (
                    "TargetFrameTransferCharacteristic",
                    tf.transfer_characteristic.is_some(),
                ),
                ("TargetFrameColorPrimaries", tf.color_primaries.is_some()),
                ("TargetFrameComponentMaxRef", tf.component_max_ref.is_some()),
                ("TargetFrameComponentMinRef", tf.component_min_ref.is_some()),
                ("TargetFrameEssenceStreamID", tf.essence_stream_id.is_some()),
            ]
            .into_iter()
            .filter_map(|(n, p)| (!p).then_some(n))
            .collect();
            if !missing.is_empty() {
                issues.push(
                    self.issue(
                        &st2067_50::TargetFrameItemsMissing,
                        "A Target Frame SubDescriptor lacks required items.",
                    )
                    .with_detail(format!(
                        "Target Frame SubDescriptor {who} lacks {}; §8.2.5.3 Table 7",
                        missing.join(", ")
                    ))
                    .with_location(loc.clone()),
                );
            }
            if let Some(id) = tf.ancillary_resource_id.as_deref() {
                if uuid_version(id) != Some('5') {
                    issues.push(
                        self.issue(
                            &st2067_50::TargetFrameAncillaryResourceId,
                            "A Target Frame's Ancillary Resource ID is not a version 5 UUID.",
                        )
                        .with_detail(format!(
                            "Target Frame SubDescriptor {who}: TargetFrameAncillaryResourceID \
                             {id}; §8.2.5.4: a version 5 (SHA-1 name-based) UUID"
                        ))
                        .with_location(loc.clone()),
                    );
                }
            }
            if let Some(mt) = tf.media_type.as_deref() {
                let mt = mt.trim();
                if !mt.eq_ignore_ascii_case("image/tiff") && !mt.eq_ignore_ascii_case("image/png") {
                    issues.push(
                        self.issue(
                            &st2067_50::TargetFrameMediaType,
                            "A Target Frame is neither TIFF nor PNG.",
                        )
                        .with_detail(format!(
                            "Target Frame SubDescriptor {who}: MediaType '{mt}'; §8.2.5.5 Table 8: \
                             image/tiff or image/png"
                        ))
                        .with_location(loc.clone()),
                    );
                }
            }
            if let Some(raw) = tf.index.as_deref() {
                let problem = match (raw.trim().parse::<u64>(), u.duration) {
                    (Err(_), _) => Some(format!("TargetFrameIndex '{raw}' is not a number")),
                    (Ok(i), Some(d)) if i >= d => Some(format!(
                        "TargetFrameIndex {i}, but the image essence has {d} frames (0 to {})",
                        d.saturating_sub(1)
                    )),
                    _ => None,
                };
                if let Some(p) = problem {
                    issues.push(
                        self.issue(
                            &st2067_50::TargetFrameIndex,
                            "A Target Frame points at a frame the image essence does not have.",
                        )
                        .with_detail(format!(
                            "Target Frame SubDescriptor {who}: {p}; §8.2.5.6: the index of a frame \
                             of the image essence, counted from zero"
                        ))
                        .with_location(loc.clone()),
                    );
                }
            }
            if let Some(r) = tf.aces_picture_sub_descriptor_instance_id.as_deref() {
                if !aces_ids.contains(&uuid_key(r)) {
                    issues.push(
                        self.issue(
                            &st2067_50::TargetFrameAcesReference,
                            "A Target Frame names an ACES Picture SubDescriptor that is not there.",
                        )
                        .with_detail(format!(
                            "Target Frame SubDescriptor {who}: ACESPictureSubDescriptorInstanceID \
                             {r} is the InstanceID of no ACES Picture SubDescriptor of this \
                             descriptor; §8.2.5.9"
                        ))
                        .with_location(loc.clone()),
                    );
                }
            }
            if let Some(v) = tf.viewing_environment.as_deref() {
                if !VIEWING_ENVIRONMENTS.iter().any(|e| ul_eq(v, e)) {
                    issues.push(
                        self.issue(
                            &st2067_50::TargetFrameViewingEnvironment,
                            "A Target Frame names a viewing environment Application #5 does not define.",
                        )
                        .with_detail(format!(
                            "Target Frame SubDescriptor {who}: TargetFrameViewingEnvironment {v}; \
                             §8.2.5.10: one of the labels of Tables 12, 13 and 14"
                        ))
                        .with_location(loc.clone()),
                    );
                }
            }
        }
    }

    /// §9.2: the §6.2 characteristics stay constant within the composition.
    fn validate_homogeneity(
        &self,
        cpl: &CompositionPlaylist,
        descriptors: &[(&EssenceDescriptor, Use)],
        stereo: bool,
        mono: bool,
        issues: &mut Vec<ValidationIssue>,
    ) {
        if stereo && mono {
            issues.push(
                self.issue(
                    &st2067_50::HomogeneousImageEssence,
                    "The composition mixes stereoscopic and monoscopic images.",
                )
                .with_detail(
                    "MainImageSequence Resources are both stereoscopic and monoscopic; §9.2 with \
                     §6.2 Table 2 (Stereoscopy)",
                )
                .with_location(Location::new().with_cpl(cpl.id)),
            );
        }
        let traits: Vec<(&EssenceDescriptor, Vec<(&str, String)>)> = descriptors
            .iter()
            .filter_map(|(ed, _)| {
                ed.rgba_descriptor
                    .as_ref()
                    .map(|r| (*ed, characteristics(r)))
            })
            .collect();
        let Some((first_ed, first)) = traits.first() else {
            return;
        };
        for (ed, t) in traits.iter().skip(1) {
            let differ: Vec<String> = first
                .iter()
                .zip(t)
                .filter(|(a, b)| a.1 != b.1)
                .map(|(a, b)| format!("{} {} vs {}", a.0, a.1, b.1))
                .collect();
            if !differ.is_empty() {
                issues.push(
                    self.issue(
                        &st2067_50::HomogeneousImageEssence,
                        "The image characteristics change within the composition.",
                    )
                    .with_detail(format!(
                        "EssenceDescriptor {} differs from {}: {}; §9.2",
                        ed.id,
                        first_ed.id,
                        differ.join("; ")
                    ))
                    .with_location(
                        Location::new()
                            .with_cpl(cpl.id)
                            .with_path(format!("CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]/RGBADescriptor", ed.id)),
                    ),
                );
            }
        }
    }

    /// §9.4: with a non-integer average of audio samples per Composition
    /// Edit Unit, each Segment holds a whole number of audio samples.
    fn validate_segment_duration(
        &self,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let Some(er) = cpl
            .edit_rate
            .filter(|e| e.numerator > 0 && e.denominator > 0)
        else {
            return;
        };
        let rates: Vec<EditRate> = cpl
            .essence_descriptor_list
            .iter()
            .flat_map(|l| &l.essence_descriptors)
            .filter_map(|d| {
                d.wave_pcm_descriptor
                    .as_ref()
                    .and_then(|w| w.audio_sample_rate)
                    .or_else(|| d.iab_essence_descriptor.as_ref()?.audio_sample_rate)
            })
            .filter(|a| a.numerator > 0 && a.denominator > 0)
            .filter(|a| {
                !(a.numerator as u128 * er.denominator as u128)
                    .is_multiple_of(a.denominator as u128 * er.numerator as u128)
            })
            .collect();
        for (seg_idx, segment) in cpl.segment_list.segments.iter().enumerate() {
            let Some(seq) = segment.sequence_list.main_image_sequences.first() else {
                continue;
            };
            let duration: u64 = seq
                .resource_list
                .resources
                .iter()
                .map(|r| {
                    r.source_duration
                        .unwrap_or_else(|| {
                            r.intrinsic_duration
                                .saturating_sub(r.entry_point.unwrap_or(0))
                        })
                        .saturating_mul(r.repeat_count.unwrap_or(1))
                })
                .fold(0, u64::saturating_add);
            for a in &rates {
                let samples = duration as u128 * a.numerator as u128 * er.denominator as u128;
                let per = a.denominator as u128 * er.numerator as u128;
                if !samples.is_multiple_of(per) {
                    issues.push(
                        self.issue(
                            &st2067_50::SegmentDuration,
                            format!(
                                "Segment {} does not hold a whole number of audio samples.",
                                seg_idx + 1
                            ),
                        )
                        .with_detail(format!(
                            "Segment {} lasts {duration} edit units at {}/{}; audio at {}/{} Hz \
                             gives {:.3} samples; §9.4",
                            seg_idx + 1,
                            er.numerator,
                            er.denominator,
                            a.numerator,
                            a.denominator,
                            samples as f64 / per as f64
                        ))
                        .with_location(Location::new().with_cpl(cpl.id).with_segment(seg_idx)),
                    );
                    break;
                }
            }
        }
    }
}

/// `ABSENT_IN_CPL` after a detail, when the item is absent.
fn absent_note(absent: bool) -> String {
    if absent {
        format!(". {ABSENT_IN_CPL}")
    } else {
        String::new()
    }
}

/// `n/d` reduced to lowest terms, so 48/2 and 24/1 compare equal.
fn reduced(n: u32, d: u32) -> String {
    let (mut a, mut b) = (n, d);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    // a is 0 only for 0/0, which is left as it is.
    format!(
        "{}/{}",
        n.checked_div(a).unwrap_or(n),
        d.checked_div(a).unwrap_or(d)
    )
}

/// The §6.2 characteristics of an RGBA descriptor that the CPL shows.
fn characteristics(r: &RGBADescriptor) -> Vec<(&'static str, String)> {
    let show = |v: Option<String>| v.unwrap_or_else(|| "absent".into());
    vec![
        ("StoredWidth", show(r.stored_width.map(|v| v.to_string()))),
        ("StoredHeight", show(r.stored_height.map(|v| v.to_string()))),
        ("FrameLayout", show(r.frame_layout.clone())),
        (
            "SampleRate",
            show(r.sample_rate.map(|e| reduced(e.numerator, e.denominator))),
        ),
        (
            "PixelLayout",
            show(r.pixel_layout.as_ref().map(|l| {
                l.components
                    .iter()
                    .filter(|c| c.code != "CompNull")
                    .map(|c| format!("{}:{}", c.code, c.component_size))
                    .collect::<Vec<_>>()
                    .join(",")
            })),
        ),
        (
            "PictureCompression",
            show(r.picture_compression.as_ref().map(|c| c.to_string())),
        ),
        (
            "TransferCharacteristic",
            show(r.transfer_characteristic.as_ref().map(|c| c.to_string())),
        ),
        (
            "ColorPrimaries",
            show(r.color_primaries.as_ref().map(|c| c.to_string())),
        ),
    ]
}

/// `Some(true)` for A, B, G, R; `Some(false)` for B, G, R (each of size 253,
/// half float), followed only by zero entries; `None` otherwise.
fn pixel_layout_channels(layout: &crate::cpl::J2CLayout) -> Option<bool> {
    let comps = &layout.components;
    let used = comps
        .iter()
        .rposition(|c| !(c.code == "CompNull" && c.component_size == 0))
        .map_or(0, |i| i + 1);
    let codes: Vec<(&str, u32)> = comps[..used]
        .iter()
        .map(|c| (c.code.as_str(), c.component_size))
        .collect();
    match codes.as_slice() {
        [("CompBlue", 253), ("CompGreen", 253), ("CompRed", 253)] => Some(false),
        [("CompAlpha", 253), ("CompBlue", 253), ("CompGreen", 253), ("CompRed", 253)] => Some(true),
        _ => None,
    }
}

fn find_descriptor<'a>(cpl: &'a CompositionPlaylist, id: &str) -> Option<&'a EssenceDescriptor> {
    cpl.essence_descriptor_list
        .as_ref()?
        .essence_descriptors
        .iter()
        .find(|d| d.id.to_string() == id)
}

/// Two ULs are the same label, byte 8 (registry version) aside.
fn ul_eq(a: &str, b: &str) -> bool {
    match (SmpteUl::parse(a.trim()), SmpteUl::parse(b)) {
        (Ok(a), Ok(b)) => a.normalized().0 == b.normalized().0,
        _ => false,
    }
}

/// A UUID in lower case without its `urn:uuid:` prefix.
fn uuid_key(s: &str) -> String {
    let s = s.trim();
    s.strip_prefix("urn:uuid:")
        .unwrap_or(s)
        .to_ascii_lowercase()
}

/// The version digit of a UUID (RFC 4122 §4.1.3), if it is one.
fn uuid_version(s: &str) -> Option<char> {
    let k = uuid_key(s);
    let ok = k.len() == 36
        && k.chars().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        });
    ok.then(|| k.chars().nth(14)).flatten()
}

macro_rules! app5_validator {
    ($(#[$meta:meta])* $name:ident, $edition:expr, $spec_id:literal) => {
        $(#[$meta])*
        pub struct $name;

        impl ConstraintsValidator for $name {
            fn spec_id(&self) -> &str {
                $spec_id
            }

            fn validate_cpl(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
                App5::new($edition).validate(cpl)
            }
        }
    };
}

app5_validator!(
    /// ST 2067-50:2018 Application #5 (ACES) validator.
    App5_2018,
    St2067_50Edition::V2018,
    "ST 2067-50:2018 (App5)"
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cpl::parse_cpl;

    const CLEAN: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/app5/CPL_app5_clean.xml"
    ));

    fn codes(xml: &str) -> Vec<String> {
        App5::new(St2067_50Edition::V2018)
            .validate(&parse_cpl(xml).expect("fixture parses"))
            .into_iter()
            .map(|i| i.code)
            .filter(|c| c.starts_with("ST2067-50"))
            .collect()
    }

    fn edit(from: &str, to: &str) -> String {
        assert!(CLEAN.contains(from), "fixture lacks {from}");
        CLEAN.replacen(from, to, 1)
    }

    /// The finding codes of `xml`, which must be exactly `code` (once).
    fn only(xml: &str, code: &str) {
        assert_eq!(codes(xml), vec![format!("ST2067-50:2018:{code}")]);
    }

    #[test]
    fn clean_fixture_passes_with_a_not_fully_validated_notice() {
        assert_eq!(codes(CLEAN), Vec::<String>::new());
        let all = App5::new(St2067_50Edition::V2018).validate(&parse_cpl(CLEAN).unwrap());
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].code, "IMFERNO:Cpl/ApplicationNotFullyValidated");
        assert!(crate::diagnostics::marks_not_validated(&all[0]));
    }

    #[test]
    fn application_identification() {
        only(
            &edit("ns/2067-50/2017", "schemas/2067-20/2016"),
            "9.1/ApplicationIdentification",
        );
        // A list that includes the value passes.
        assert!(codes(&edit(
            "http://www.smpte-ra.org/ns/2067-50/2017",
            "http://example.org/x http://www.smpte-ra.org/ns/2067-50/2017"
        ))
        .is_empty());
    }

    #[test]
    fn essence_container() {
        only(
            &edit("0d010301.02190100", "0d010301.02190200"),
            "8.2.1/EssenceContainer",
        );
        // Byte 8 (registry version) is not compared.
        assert!(codes(&edit(
            "0401010d.0d010301.02190100",
            "04010101.0d010301.02190100"
        ))
        .is_empty());
    }

    #[test]
    fn picture_essence_coding() {
        only(
            &edit("04010202.03040200", "04010202.03040000"),
            "5.2/PictureEssenceCoding",
        );
        assert!(codes(&edit("04010202.03040200", "04010202.03040100")).is_empty());
    }

    #[test]
    fn transfer_characteristic() {
        only(
            &edit("04010101.01060000", "04010101.01020000"),
            "5.2/TransferCharacteristic",
        );
    }

    #[test]
    fn color_primaries() {
        only(
            &edit("04010101.03070000", "04010101.03030000"),
            "5.2/ColorPrimaries",
        );
    }

    #[test]
    fn descriptor_item_not_allowed() {
        only(
            &edit(
                "<r1:FrameLayout>",
                "<r1:AlphaTransparency>MinValueTransparent</r1:AlphaTransparency><r1:FrameLayout>",
            ),
            "5.2/DescriptorItemNotAllowed",
        );
    }

    #[test]
    fn frame_layout() {
        only(&edit(">FullFrame<", ">SeparateFields<"), "5.2/FrameLayout");
    }

    #[test]
    fn sampled_area() {
        only(
            &edit(
                "<r1:StoredHeight>",
                "<r1:SampledWidth>3820</r1:SampledWidth><r1:StoredHeight>",
            ),
            "5.2/SampledArea",
        );
        assert!(codes(&edit(
            "<r1:StoredHeight>",
            "<r1:SampledWidth>3840</r1:SampledWidth><r1:SampledXOffset>0</r1:SampledXOffset><r1:StoredHeight>"
        ))
        .is_empty());
    }

    #[test]
    fn video_line_map() {
        only(
            &edit("<r2:Int32>0</r2:Int32>", "<r2:Int32>1</r2:Int32>"),
            "5.2/VideoLineMap",
        );
        let at = CLEAN.find("<r1:VideoLineMap>").unwrap();
        let end = CLEAN.find("</r1:VideoLineMap>").unwrap() + "</r1:VideoLineMap>".len();
        let without = format!("{}{}", &CLEAN[..at], &CLEAN[end..]);
        only(&without, "5.2/VideoLineMap");
    }

    #[test]
    fn scanning_direction() {
        only(
            &edit(
                "<r1:ScanningDirection>ScanningDirection_LeftToRightTopToBottom</r1:ScanningDirection>",
                "",
            ),
            "5.2/ScanningDirection",
        );
    }

    #[test]
    fn pixel_layout() {
        only(
            &edit(
                "<r2:Code>CompAlpha</r2:Code><r2:ComponentSize>253</r2:ComponentSize>",
                "<r2:Code>CompAlpha</r2:Code><r2:ComponentSize>16</r2:ComponentSize>",
            ),
            "5.2/PixelLayout",
        );
        // B, G, R without alpha passes.
        assert!(codes(&edit(
            "<r2:RGBAComponent><r2:Code>CompAlpha</r2:Code><r2:ComponentSize>253</r2:ComponentSize></r2:RGBAComponent>",
            ""
        ))
        .is_empty());
        // R, G, B order does not.
        only(
            &edit("<r2:Code>CompBlue</r2:Code>", "<r2:Code>CompRed</r2:Code>"),
            "5.2/PixelLayout",
        );
    }

    #[test]
    fn container_constraints_sub_descriptor() {
        let at = CLEAN
            .find("<r0:ContainerConstraintsSubDescriptor>")
            .unwrap();
        let end = CLEAN
            .find("</r0:ContainerConstraintsSubDescriptor>")
            .unwrap()
            + "</r0:ContainerConstraintsSubDescriptor>".len();
        let without = format!("{}{}", &CLEAN[..at], &CLEAN[end..]);
        only(&without, "5.2/ContainerConstraintsSubDescriptorMissing");
    }

    #[test]
    fn mastering_display_items() {
        only(
            &edit(
                "<r1:ACESMasteringDisplayMinimumLuminance>500</r1:ACESMasteringDisplayMinimumLuminance>",
                "",
            ),
            "8.2.4.1/MasteringDisplayItems",
        );
    }

    /// The clean fixture with a second Resource using a copy of the
    /// descriptor that `change` edits.
    fn with_second_descriptor(change: impl Fn(&str) -> String) -> String {
        let d_at = CLEAN.find("<EssenceDescriptor>").unwrap();
        let d_end = CLEAN.find("</EssenceDescriptor>").unwrap() + "</EssenceDescriptor>".len();
        let second = change(&CLEAN[d_at..d_end].replace("0000000000e1", "0000000000e2"));
        let r_at = CLEAN.find("<Resource ").unwrap();
        let r_end = CLEAN.find("</Resource>").unwrap() + "</Resource>".len();
        let second_res = CLEAN[r_at..r_end]
            .replace("000000000033", "000000000035")
            .replace("0000000000e1", "0000000000e2");
        format!(
            "{}{second}{}{second_res}{}",
            &CLEAN[..d_end],
            &CLEAN[d_end..r_end],
            &CLEAN[r_end..]
        )
    }

    #[test]
    fn homogeneous_image_essence() {
        let xml = with_second_descriptor(|d| {
            d.replace(">3840</r1:StoredWidth>", ">4096</r1:StoredWidth>")
        });
        // 20 frames at 30000/1001 with 48 kHz audio: 32032 samples, whole.
        only(&xml, "9.2/HomogeneousImageEssence");
    }

    #[test]
    fn sample_rate_written_differently_is_not_a_change() {
        let xml = with_second_descriptor(|d| {
            d.replace(">30000/1001</r1:SampleRate>", ">60000/2002</r1:SampleRate>")
        });
        assert_eq!(codes(&xml), Vec::<String>::new());
    }

    #[test]
    fn reduced_sample_rates() {
        assert_eq!(reduced(48, 2), reduced(24, 1));
        assert_eq!(reduced(60000, 2002), "30000/1001");
        assert_eq!(reduced(0, 0), "0/0");
    }

    /// The image Resource plays 7 of its 10 frames.
    const SHORT_FROM: &str = "<IntrinsicDuration>10</IntrinsicDuration>";
    const SHORT_TO: &str =
        "<IntrinsicDuration>10</IntrinsicDuration><SourceDuration>7</SourceDuration>";

    #[test]
    fn segment_duration() {
        only(&edit(SHORT_FROM, SHORT_TO), "9.4/SegmentDuration");
        // At an integer number of samples per edit unit any length passes.
        let xml = edit(
            "<EditRate>30000 1001</EditRate>",
            "<EditRate>24 1</EditRate>",
        )
        .replace(SHORT_FROM, SHORT_TO)
        .replace(">30000/1001</r1:SampleRate>", ">24/1</r1:SampleRate>");
        assert!(codes(&xml).is_empty(), "{:?}", codes(&xml));
    }

    #[test]
    fn target_frame_items_missing() {
        only(
            &edit(
                "<r1:TargetFrameEssenceStreamID>10</r1:TargetFrameEssenceStreamID>",
                "",
            ),
            "8.2.5.3/TargetFrameItemsMissing",
        );
    }

    #[test]
    fn target_frame_ancillary_resource_id() {
        only(
            &edit("d5033bde-00b4-5c17", "d5033bde-00b4-4c17"),
            "8.2.5.4/TargetFrameAncillaryResourceId",
        );
    }

    #[test]
    fn target_frame_media_type() {
        only(
            &edit(">image/tiff<", ">image/jpeg<"),
            "8.2.5.5/TargetFrameMediaType",
        );
        assert!(codes(&edit(">image/tiff<", ">image/png<")).is_empty());
    }

    #[test]
    fn target_frame_index() {
        only(
            &edit(">9</r1:TargetFrameIndex>", ">10</r1:TargetFrameIndex>"),
            "8.2.5.6/TargetFrameIndex",
        );
        only(
            &edit(">9</r1:TargetFrameIndex>", ">nine</r1:TargetFrameIndex>"),
            "8.2.5.6/TargetFrameIndex",
        );
    }

    #[test]
    fn target_frame_aces_reference() {
        only(
            &edit(
                ">urn:uuid:5a6b0c1d-0000-4000-8000-000000000012</r1:ACESPictureSubDescriptorInstanceID>",
                ">urn:uuid:5a6b0c1d-0000-4000-8000-000000000099</r1:ACESPictureSubDescriptorInstanceID>",
            ),
            "8.2.5.9/TargetFrameAcesReference",
        );
    }

    #[test]
    fn target_frame_viewing_environment() {
        only(
            &edit("04100101.01020000", "04100101.01000000"),
            "8.2.5.10/TargetFrameViewingEnvironment",
        );
    }

    #[test]
    fn target_frame_count() {
        let at = CLEAN.find("<r0:TargetFrameSubDescriptor>").unwrap();
        let end = CLEAN.find("</r0:TargetFrameSubDescriptor>").unwrap()
            + "</r0:TargetFrameSubDescriptor>".len();
        let many = CLEAN[at..end].repeat(MAX_TARGET_FRAMES + 1);
        let xml = format!("{}{many}{}", &CLEAN[..at], &CLEAN[end..]);
        only(&xml, "8.2.1/TargetFrameCount");
    }

    #[test]
    fn cdci_descriptor_is_not_rgba() {
        let xml = CLEAN
            .replace("<r0:RGBADescriptor", "<r0:CDCIDescriptor")
            .replace("</r0:RGBADescriptor>", "</r0:CDCIDescriptor>");
        // The descriptor kind is reported; its container and coding (ACES
        // here) are checked, the RGBA items are not.
        only(&xml, "8.2.1/ImageDescriptorNotRgba");
    }

    #[test]
    fn uuid_versions() {
        assert_eq!(
            uuid_version("urn:uuid:d5033bde-00b4-5c17-87a8-3b97dc9d2047"),
            Some('5')
        );
        assert_eq!(
            uuid_version("d5033bde-00b4-4c17-87a8-3b97dc9d2047"),
            Some('4')
        );
        assert_eq!(uuid_version("not-a-uuid"), None);
    }
}
