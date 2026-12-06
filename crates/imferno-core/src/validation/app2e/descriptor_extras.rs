//! Image descriptor checks that read more than the descriptor model
//! carries:
//!
//! - StoredWidth and StoredHeight against the image size of the JPEG 2000
//!   sub-descriptor (ST 2067-20 §6.1.2.1.2 Table 8; ST 2067-21:2020/2023
//!   §6.2.1.1 Table 9, 2026 §7.2.1.2 Table 8);
//! - DisplayF2Offset on a progressive image (2023 §6.2.1, 2026 §7.2.1.1:
//!   "should not be present");
//! - the Mastering Display Color Volume items (2016 §6.1.5 and Annex C,
//!   2020 and 2023 §6.2.7 and Annex B, 2026 §7.2.7 and Annex B), read from
//!   the CPL source because the descriptor model does not carry them;
//! - which image descriptors a stereoscopic Resource uses, for the
//!   stereoscopy row of the image characteristics tables.

use std::collections::{HashMap, HashSet};

use super::{frame_structure, image_frame, App2E, App2EEdition, FrameStructure, MaybeIssue};
use crate::catalogue::imferno::{self, ImfernoEdition};
use crate::catalogue::st2067_21;
use crate::cpl::{CompositionPlaylist, EssenceDescriptor, SequenceAccess};
use crate::diagnostics::{Location, ValidationIssue};
use crate::validation::ColorSystem;

/// The four items of the Mastering Display Color Volume table, by their
/// RegXML element names.
const ITEMS: [&str; 4] = [
    "MasteringDisplayPrimaries",
    "MasteringDisplayWhitePointChromaticity",
    "MasteringDisplayMaximumLuminance",
    "MasteringDisplayMinimumLuminance",
];

/// The mastering display items of one essence descriptor, as written.
#[derive(Debug, Default, Clone, PartialEq)]
pub(super) struct MasteringDisplay {
    /// Which of [`ITEMS`] are present.
    pub(super) present: [bool; 4],
    /// How often each of [`ITEMS`] appears; an item appears once.
    pub(super) count: [usize; 4],
    /// The ColorPrimary values of the first MasteringDisplayPrimaries
    /// (X, Y text); a repeated item is counted in `count` only.
    pub(super) primaries: Vec<(Option<String>, Option<String>)>,
    /// The X and Y of the first MasteringDisplayWhitePointChromaticity.
    pub(super) white_point: Option<(Option<String>, Option<String>)>,
}

/// `urn:uuid:` and case removed, for comparing identifiers.
fn norm_id(s: &str) -> String {
    let s = s.trim();
    s.strip_prefix("urn:uuid:")
        .unwrap_or(s)
        .to_ascii_lowercase()
}

/// The mastering display items of each EssenceDescriptor of a CPL source,
/// by descriptor Id. `None` when the XML cannot be read to its end.
pub(super) fn mastering_display_items(xml: &str) -> Option<HashMap<String, MasteringDisplay>> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut path: Vec<String> = Vec::new();
    let mut text = String::new();
    let mut out: HashMap<String, MasteringDisplay> = HashMap::new();
    // The descriptor being read: its Id (once seen) and its items.
    let mut current: Option<(Option<String>, MasteringDisplay)> = None;
    loop {
        let event = reader.read_event().ok()?;
        match event {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let local = e.local_name().as_ref().to_string();
                let empty = matches!(event, Event::Empty(_));
                let parent = path.last().map(String::as_str);
                if local == "EssenceDescriptor" && parent == Some("EssenceDescriptorList") {
                    current = Some((None, MasteringDisplay::default()));
                } else if let Some((_, md)) = current.as_mut() {
                    if let Some(i) = ITEMS.iter().position(|n| *n == local) {
                        md.present[i] = true;
                        md.count[i] += 1;
                        if i == 1 && md.count[1] == 1 {
                            md.white_point = Some((None, None));
                        }
                    } else if local == "ColorPrimary"
                        && parent == Some(ITEMS[0])
                        && md.count[0] == 1
                    {
                        md.primaries.push((None, None));
                    }
                }
                text.clear();
                if !empty {
                    path.push(local);
                } else if let Some((_, md)) = current.as_mut() {
                    record_xy(md, &path, &local, "");
                }
            }
            Event::End(_) => {
                let Some(local) = path.pop() else {
                    continue;
                };
                let value = std::mem::take(&mut text);
                let parent = path.last().map(String::as_str);
                if local == "EssenceDescriptor" && parent == Some("EssenceDescriptorList") {
                    if let Some((Some(id), md)) = current.take() {
                        out.insert(norm_id(&id), md);
                    }
                } else if let Some((id, md)) = current.as_mut() {
                    if local == "Id" && parent == Some("EssenceDescriptor") {
                        *id = Some(value);
                    } else {
                        record_xy(md, &path, &local, &value);
                    }
                }
            }
            Event::Text(t) => {
                if let Ok(v) = quick_xml::escape::unescape(&t) {
                    text.push_str(&v);
                }
            }
            Event::Eof => return Some(out),
            _ => {}
        }
    }
}

/// Record the X or Y of a ColorPrimary or of the white point.
fn record_xy(md: &mut MasteringDisplay, path: &[String], local: &str, value: &str) {
    let parent = path.last().map(String::as_str);
    let grand = path.len().checked_sub(2).map(|i| path[i].as_str());
    let slot = match (parent, grand) {
        (Some("ColorPrimary"), Some(p)) if p == ITEMS[0] && md.count[0] == 1 => {
            md.primaries.last_mut()
        }
        (Some(p), _) if p == ITEMS[1] && md.count[1] == 1 => md.white_point.as_mut(),
        _ => None,
    };
    if let Some((x, y)) = slot {
        match local {
            "X" => *x = Some(value.trim().to_string()),
            "Y" => *y = Some(value.trim().to_string()),
            _ => {}
        }
    }
}

/// A ColorPrimary value: X and Y as UInt16.
fn uint16_pair(xy: &(Option<String>, Option<String>)) -> Option<(u16, u16)> {
    let x = xy.0.as_deref()?.parse::<u16>().ok()?;
    let y = xy.1.as_deref()?.parse::<u16>().ok()?;
    Some((x, y))
}

impl App2EEdition {
    /// The COLOR systems with which the mastering display items may be
    /// present: the systems the sentence "If neither ... is used, then no
    /// item specified in Annex B shall be present" leaves out. 2016 §6.1.5;
    /// 2020 §6.2.7 as Amendment 1 words it ("neither COLOR.5, COLOR.6,
    /// COLOR.7 nor COLOR.8"), which, unlike the all-or-none sentence before
    /// it, does not name COLOR.3; 2023 §6.2.7 and 2026 §7.2.7, which add
    /// COLOR.3. `None` for 2014, which has no such items.
    ///
    /// Whatever the system, the items are all present or none are: with a
    /// system the all-or-none sentence names that is that sentence, with
    /// any other no item is allowed at all.
    fn mastering_display_systems(&self) -> Option<&'static [ColorSystem]> {
        use ColorSystem::*;
        match self {
            Self::V2014 => None,
            Self::V2016 => Some(&[Color5, Color6, Color7]),
            Self::V2020 => Some(&[Color5, Color6, Color7, Color8]),
            Self::V2023 | Self::V2026 => Some(&[Color3, Color5, Color6, Color7, Color8]),
        }
    }
}

/// The descriptor Ids that a stereoscopic Resource of a Main Image
/// Sequence uses (by its LeftEye or RightEye SourceEncoding).
pub(super) fn stereoscopic_descriptors(cpl: &CompositionPlaylist) -> HashSet<String> {
    let mut out = HashSet::new();
    for segment in &cpl.segment_list.segments {
        for seq in &segment.sequence_list.main_image_sequences {
            for r in &seq.resource_list().resources {
                for eye in [r.left_eye.as_ref(), r.right_eye.as_ref()]
                    .into_iter()
                    .flatten()
                {
                    if let Some(se) = &eye.source_encoding {
                        out.insert(norm_id(&se.to_string()));
                    }
                }
            }
        }
    }
    out
}

/// The descriptor Ids that a Resource of a Main Image Sequence uses (by its
/// SourceEncoding, or that of its LeftEye or RightEye).
pub(super) fn main_image_descriptors(cpl: &CompositionPlaylist) -> HashSet<String> {
    let mut out = stereoscopic_descriptors(cpl);
    for segment in &cpl.segment_list.segments {
        for seq in &segment.sequence_list.main_image_sequences {
            for r in &seq.resource_list().resources {
                if let Some(se) = &r.source_encoding {
                    out.insert(norm_id(&se.to_string()));
                }
            }
        }
    }
    out
}

/// The class (element name, without its prefix) of each essence
/// descriptor of the CPL source, by descriptor Id: the first element of
/// the EssenceDescriptor after its Id, or, for a MultipleDescriptor with
/// one File Descriptor, the class of that one (as the Track File's
/// descriptor is read). `None` when the XML cannot be read to its end.
pub(super) fn descriptor_classes(xml: &str) -> Option<HashMap<String, String>> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut path: Vec<String> = Vec::new();
    let mut text = String::new();
    let mut out = HashMap::new();
    // The descriptor being read: its Id, its class, and the classes of the
    // File Descriptors of a MultipleDescriptor.
    let mut current: Option<(Option<String>, Option<String>, Vec<String>)> = None;
    loop {
        let event = reader.read_event().ok()?;
        match event {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let local = e.local_name().as_ref().to_string();
                let parent = path.last().map(String::as_str);
                let depth = path.len();
                if local == "EssenceDescriptor" && parent == Some("EssenceDescriptorList") {
                    current = Some((None, None, Vec::new()));
                } else if let Some((_, class, inner)) = current.as_mut() {
                    if parent == Some("EssenceDescriptor") && local != "Id" && class.is_none() {
                        *class = Some(local.clone());
                    } else if parent == Some("FileDescriptors")
                        && depth >= 3
                        && path[depth - 2] == "MultipleDescriptor"
                        && path[depth - 3] == "EssenceDescriptor"
                    {
                        inner.push(local.clone());
                    }
                }
                text.clear();
                if matches!(event, Event::Start(_)) {
                    path.push(local);
                }
            }
            Event::End(_) => {
                let Some(local) = path.pop() else {
                    continue;
                };
                let value = std::mem::take(&mut text);
                let parent = path.last().map(String::as_str);
                if local == "EssenceDescriptor" && parent == Some("EssenceDescriptorList") {
                    if let Some((Some(id), Some(class), inner)) = current.take() {
                        let class = match inner.as_slice() {
                            [one] if class == "MultipleDescriptor" => one.clone(),
                            _ => class,
                        };
                        out.insert(norm_id(&id), class);
                    }
                } else if let (Some((id, ..)), "Id", Some("EssenceDescriptor")) =
                    (current.as_mut(), local.as_str(), parent)
                {
                    *id = Some(value);
                }
            }
            Event::Text(t) => {
                if let Ok(v) = quick_xml::escape::unescape(&t) {
                    text.push_str(&v);
                }
            }
            Event::Eof => return Some(out),
            _ => {}
        }
    }
}

/// Whether `class` is a picture essence descriptor class: the Generic
/// Picture Essence Descriptor (`PictureDescriptor` in the Groups register)
/// or one of its subclasses.
fn is_picture_class(class: &str) -> bool {
    use crate::mxf::core_track_file::{carries, Carries};
    class == "PictureDescriptor" || carries(class) == Some(Carries::Picture)
}

/// Whether a descriptor is used by a stereoscopic Resource.
pub(super) fn is_stereoscopic(stereo: &HashSet<String>, ed: &EssenceDescriptor) -> bool {
    is_listed(stereo, ed)
}

/// Whether the Id of `ed` is one of `ids` (as from [`main_image_descriptors`]).
pub(super) fn is_listed(ids: &HashSet<String>, ed: &EssenceDescriptor) -> bool {
    ids.contains(&norm_id(&ed.id.to_string()))
}

impl App2E {
    /// The CPL's copy of the descriptor of each Image Track File the Main
    /// Image Sequence plays is a CDCI or an RGBA descriptor (2020 and 2023
    /// §6.1.1, 2026 §7.1.2). A copy of another picture descriptor class is
    /// reported; one that is no picture descriptor is not an Image Track
    /// File's, which other rules report.
    pub(super) fn check_descriptor_classes(
        &self,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let Some(edl) = &cpl.essence_descriptor_list else {
            return;
        };
        let Some(classes) = cpl.source_xml.as_deref().and_then(descriptor_classes) else {
            return;
        };
        let used = main_image_descriptors(cpl);
        for ed in &edl.essence_descriptors {
            let id = norm_id(&ed.id.to_string());
            if ed.rgba_descriptor.is_some() || ed.cdci_descriptor.is_some() || !used.contains(&id) {
                continue;
            }
            let Some(class) = classes.get(&id) else {
                continue;
            };
            if matches!(class.as_str(), "CDCIDescriptor" | "RGBADescriptor")
                || !is_picture_class(class)
            {
                continue;
            }
            issues.extend(
                self.issue(
                    &st2067_21::DescriptorNotCdciOrRgba,
                    "The main image is described by neither a CDCI nor an RGBA descriptor.",
                )
                .with_detail(format!(
                    "EssenceDescriptor {} used by a Main Image Resource is a {class}; an Image \
                     Track File references a CDCI Picture Essence Descriptor (Y'C'BC'R) or an \
                     RGBA Picture Essence Descriptor (R'G'B'), and the CPL carries a copy of it.",
                    ed.id
                ))
                .with_location(Location::new().with_cpl(cpl.id).with_path(format!(
                    "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]/{class}",
                    ed.id
                ))),
            );
        }
    }

    /// StoredWidth / StoredHeight against the JPEG 2000 image size, and
    /// DisplayF2Offset on a progressive image, for one picture descriptor.
    pub(super) fn check_descriptor_sizes(
        &self,
        cpl: &CompositionPlaylist,
        ed: &EssenceDescriptor,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let (kind, stored_w, stored_h, layout, f2, subs) = if let Some(r) = &ed.rgba_descriptor {
            (
                "RGBADescriptor",
                r.stored_width,
                r.stored_height,
                r.frame_layout.as_deref(),
                r.display_f2_offset,
                r.sub_descriptors.as_ref(),
            )
        } else if let Some(c) = &ed.cdci_descriptor {
            (
                "CDCIDescriptor",
                c.stored_width,
                c.stored_height,
                c.frame_layout.as_deref(),
                c.display_f2_offset,
                c.sub_descriptors.as_ref(),
            )
        } else {
            return;
        };
        let loc = Location::new().with_cpl(cpl.id).with_path(format!(
            "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]/{}",
            ed.id, kind
        ));

        let j2k = subs.and_then(|s| s.jpeg2000_sub_descriptor.as_ref());
        let size = j2k.and_then(|j| {
            Some((
                j.xsiz?.checked_sub(j.xo_siz.unwrap_or(0))?,
                j.ysiz?.checked_sub(j.yo_siz.unwrap_or(0))?,
            ))
        });
        if let (Some((w, h)), Some(sw), Some(sh)) = (size, stored_w, stored_h) {
            if (sw, sh) != (w, h) {
                let what = match frame_structure(layout) {
                    Some(FrameStructure::Interlaced) => "field",
                    _ => "frame",
                };
                issues.extend(
                    self.issue(
                        &st2067_21::StoredSize,
                        format!(
                            "StoredWidth x StoredHeight is {sw}x{sh}, but the JPEG 2000 image \
                             ({what}) is {w}x{h}."
                        ),
                    )
                    .with_detail(format!(
                        "{kind} {}: StoredWidth {sw}, StoredHeight {sh}; JPEG 2000 \
                         sub-descriptor Xsiz - XOsiz = {w}, Ysiz - YOsiz = {h}",
                        ed.id
                    ))
                    .with_location(loc.clone()),
                );
            }
        }

        if f2.is_some() && frame_structure(layout) == Some(FrameStructure::Progressive) {
            issues.extend(
                self.issue(
                    &st2067_21::DisplayF2OffsetProgressive,
                    "This progressive image has a DisplayF2Offset, which it should not have.",
                )
                .with_location(loc),
            );
        }
    }

    /// The Mastering Display Color Volume items of every picture
    /// descriptor of the CPL.
    pub(super) fn validate_mastering_display(
        &self,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let Some(systems) = self.edition.mastering_display_systems() else {
            return;
        };
        let Some(edl) = &cpl.essence_descriptor_list else {
            return;
        };
        let Some(xml) = cpl.source_xml.as_deref() else {
            return;
        };
        let Some(items) = mastering_display_items(xml) else {
            issues.push(
                ValidationIssue::from_rule(
                    &imferno::ApplicationNotFullyValidated,
                    ImfernoEdition::Current,
                    "The mastering display items were not checked: the CPL XML could not be \
                     read to its end.",
                )
                .with_detail(format!(
                    "{}: mastering display items (all or none, allowed COLOR systems, \
                     ColorPrimary values) not validated",
                    self.edition.name()
                ))
                .with_location(Location::new().with_cpl(cpl.id)),
            );
            return;
        };
        for ed in &edl.essence_descriptors {
            let Some(md) = items.get(&norm_id(&ed.id.to_string())) else {
                continue;
            };
            if !md.present.iter().any(|p| *p) {
                continue;
            }
            let kind = if ed.rgba_descriptor.is_some() {
                "RGBADescriptor"
            } else if ed.cdci_descriptor.is_some() {
                "CDCIDescriptor"
            } else {
                continue;
            };
            let loc = Location::new().with_cpl(cpl.id).with_path(format!(
                "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]/{}",
                ed.id, kind
            ));
            let present: Vec<&str> = ITEMS
                .iter()
                .zip(md.present)
                .filter(|(_, p)| *p)
                .map(|(n, _)| *n)
                .collect();
            let missing: Vec<&str> = ITEMS
                .iter()
                .zip(md.present)
                .filter(|(_, p)| !*p)
                .map(|(n, _)| *n)
                .collect();
            let system = image_frame(ed).and_then(|(f, _)| f.colorimetry);
            match system {
                Some(s) if !systems.contains(&s) => {
                    issues.extend(
                        self.issue(
                            &st2067_21::MasteringDisplayNotAllowed,
                            format!(
                                "This {} image has mastering display items, which {} allows \
                                 only with {}.",
                                s.designator(),
                                self.edition.name(),
                                systems
                                    .iter()
                                    .map(|c| c.designator())
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            ),
                        )
                        .with_detail(format!("Present: {}", present.join(", ")))
                        .with_location(loc.clone()),
                    );
                }
                // Partial presence is wrong with every system, so it is
                // reported also when the system cannot be determined.
                _ if !missing.is_empty() => {
                    issues.extend(
                        self.issue(
                            &st2067_21::MasteringDisplayAllOrNone,
                            "The image has some of the mastering display items but not all.",
                        )
                        .with_detail(format!(
                            "Present: {}; missing: {}{}",
                            present.join(", "),
                            missing.join(", "),
                            if system.is_none() {
                                "; the COLOR system could not be determined"
                            } else {
                                ""
                            }
                        ))
                        .with_location(loc.clone()),
                    );
                }
                _ => {}
            }

            if md.count[0] > 1 {
                issues.extend(
                    self.issue(
                        &st2067_21::ThreeColorPrimariesCount,
                        format!(
                            "MasteringDisplayPrimaries appears {} times; it is one item of three \
                             ColorPrimary values. Only the first is checked.",
                            md.count[0]
                        ),
                    )
                    .with_location(loc.clone()),
                );
            }
            if md.present[0] && md.primaries.len() != 3 {
                issues.extend(
                    self.issue(
                        &st2067_21::ThreeColorPrimariesCount,
                        format!(
                            "MasteringDisplayPrimaries holds {} ColorPrimary values instead of 3.",
                            md.primaries.len()
                        ),
                    )
                    .with_location(loc.clone()),
                );
            }
            let bad: Vec<String> = md
                .primaries
                .iter()
                .map(|xy| ("MasteringDisplayPrimaries", xy))
                .chain(
                    md.white_point
                        .iter()
                        .map(|xy| ("MasteringDisplayWhitePointChromaticity", xy)),
                )
                .filter(|(_, xy)| uint16_pair(xy).is_none())
                .map(|(name, (x, y))| {
                    format!(
                        "{name}: X {}, Y {}",
                        x.as_deref().unwrap_or("absent"),
                        y.as_deref().unwrap_or("absent")
                    )
                })
                .collect();
            if !bad.is_empty() {
                issues.extend(
                    self.issue(
                        &st2067_21::ColorPrimaryValue,
                        "A mastering display ColorPrimary is not two integers from 0 to 65535.",
                    )
                    .with_detail(bad.join("; "))
                    .with_location(loc.clone()),
                );
            }
            let values: Vec<(u16, u16)> = md.primaries.iter().filter_map(uint16_pair).collect();
            if values.len() == 3 {
                let max_x = values.iter().map(|v| v.0).max().unwrap_or(0);
                let max_y = values.iter().map(|v| v.1).max().unwrap_or(0);
                if values[0].0 != max_x || values[1].1 != max_y {
                    issues.extend(
                        self.issue(
                            &st2067_21::MasteringDisplayPrimariesOrder,
                            "The mastering display primaries are not ordered largest x, largest y, then the other.",
                        )
                        .with_detail(format!(
                            "ColorPrimary values in order: {}",
                            values
                                .iter()
                                .map(|(x, y)| format!("({x}, {y})"))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ))
                        .with_location(loc.clone()),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cpl::parse_cpl;
    use crate::validation::App2E;

    const FIXTURE: &str =
        "../../test-data/Application2Extended/CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml";

    fn source() -> String {
        std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE))
            .unwrap()
    }

    fn reported(edition: App2EEdition, xml: &str, rule: &str) -> Vec<String> {
        let cpl = parse_cpl(xml).unwrap();
        App2E::new(edition)
            .validate(&cpl)
            .into_iter()
            .filter(|i| i.code.ends_with(&format!("/{rule}")))
            .map(|i| i.code)
            .collect()
    }

    /// The fixture is COLOR.3 with all four mastering display items.
    fn with_transfer(xml: &str, ul: &str) -> String {
        xml.replace("urn:smpte:ul:060e2b34.04010101.04010101.01020000", ul)
    }

    #[test]
    fn items_are_read_per_descriptor() {
        let items = mastering_display_items(&source()).unwrap();
        let md = items.values().find(|m| m.present[0]).unwrap();
        assert_eq!(md.present, [true; 4]);
        assert_eq!(md.primaries.len(), 3);
        assert_eq!(
            uint16_pair(md.white_point.as_ref().unwrap()),
            Some((15635, 16450))
        );
    }

    /// 2016 allows the items with COLOR.5 to COLOR.7 only. 2020 (with
    /// Amendment 1) names COLOR.3 for all-or-none but not among the systems
    /// its prohibition leaves out, so the items are reported with COLOR.3
    /// as written; 2023 and 2026 allow them with COLOR.3.
    #[test]
    fn color_3_may_carry_the_items_from_2023_but_not_in_2016_or_2020() {
        let xml = source();
        assert_eq!(
            reported(App2EEdition::V2016, &xml, "MasteringDisplayNotAllowed"),
            ["ST2067-21:2016:6.1.5/MasteringDisplayNotAllowed"]
        );
        assert_eq!(
            reported(App2EEdition::V2020, &xml, "MasteringDisplayNotAllowed"),
            ["ST2067-21:2020:6.2.7/MasteringDisplayNotAllowed"]
        );
        let found = App2E::new(App2EEdition::V2020).validate(&parse_cpl(&xml).unwrap());
        let issue = found
            .iter()
            .find(|i| i.code.ends_with("/MasteringDisplayNotAllowed"))
            .unwrap();
        assert_eq!(issue.severity, crate::diagnostics::Severity::Error);
        for ed in [App2EEdition::V2023, App2EEdition::V2026] {
            assert!(
                reported(ed, &xml, "MasteringDisplayNotAllowed").is_empty(),
                "{ed:?}"
            );
            assert!(
                reported(ed, &xml, "MasteringDisplayAllOrNone").is_empty(),
                "{ed:?}"
            );
        }
        assert!(reported(App2EEdition::V2014, &xml, "MasteringDisplayNotAllowed").is_empty());
    }

    /// Some but not all items are wrong whatever the system, so they are
    /// reported also when the system cannot be determined.
    #[test]
    fn some_items_with_an_unknown_system_are_reported() {
        let xml = with_transfer(
            &source(),
            "urn:smpte:ul:060e2b34.0401010d.04010101.017f0000",
        )
        .replace(
            "<r1:MasteringDisplayMinimumLuminance>50</r1:MasteringDisplayMinimumLuminance>",
            "",
        );
        let cpl = parse_cpl(&xml).unwrap();
        let found = App2E::new(App2EEdition::V2023).validate(&cpl);
        let partial: Vec<_> = found
            .iter()
            .filter(|i| i.code.ends_with("/MasteringDisplayAllOrNone"))
            .collect();
        assert_eq!(partial.len(), 1, "{found:?}");
        assert!(partial[0]
            .detail
            .as_deref()
            .is_some_and(|d| d.contains("could not be determined")));
        assert!(!found
            .iter()
            .any(|i| i.code.ends_with("/MasteringDisplayNotAllowed")));
    }

    /// A repeated MasteringDisplayPrimaries is reported as such; its
    /// values are not added to those of the first.
    #[test]
    fn repeated_primaries_are_reported_once() {
        let xml = source();
        let start = xml.find("<r1:MasteringDisplayPrimaries>").unwrap();
        let end = xml.find("</r1:MasteringDisplayPrimaries>").unwrap()
            + "</r1:MasteringDisplayPrimaries>".len();
        let twice = format!("{}{}{}", &xml[..end], &xml[start..end], &xml[end..]);
        let cpl = parse_cpl(&twice).unwrap();
        let found: Vec<_> = App2E::new(App2EEdition::V2023)
            .validate(&cpl)
            .into_iter()
            .filter(|i| i.code.ends_with("/ThreeColorPrimariesCount"))
            .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].message.contains("appears 2 times"));
        let items = mastering_display_items(&twice).unwrap();
        let md = items.values().find(|m| m.present[0]).unwrap();
        assert_eq!(md.primaries.len(), 3);
        assert_eq!(md.count[0], 2);
    }

    /// CPL XML that cannot be read to its end leaves the items unchecked,
    /// and the report says so.
    #[test]
    fn unreadable_xml_is_reported_as_not_fully_validated() {
        let mut cpl = parse_cpl(&source()).unwrap();
        cpl.source_xml = Some("<a><b></a>".to_string());
        let found = App2E::new(App2EEdition::V2023).validate(&cpl);
        assert!(
            found
                .iter()
                .any(|i| i.code == "IMFERNO:Cpl/ApplicationNotFullyValidated"),
            "{found:?}"
        );
        assert!(App2E::new(App2EEdition::V2014)
            .validate(&cpl)
            .iter()
            .all(|i| !i.code.ends_with("/ApplicationNotFullyValidated")));
    }

    #[test]
    fn some_but_not_all_items_are_reported() {
        let xml = source().replace(
            "<r1:MasteringDisplayMinimumLuminance>50</r1:MasteringDisplayMinimumLuminance>",
            "",
        );
        assert_eq!(
            reported(App2EEdition::V2023, &xml, "MasteringDisplayAllOrNone"),
            ["ST2067-21:2023:6.2.7/MasteringDisplayAllOrNone"]
        );
    }

    #[test]
    fn items_with_another_system_are_reported() {
        // COLOR.4: xvYCC transfer with BT.709 primaries.
        let xml = with_transfer(
            &source(),
            "urn:smpte:ul:060e2b34.0401010d.04010101.01080000",
        );
        let found = reported(App2EEdition::V2026, &xml, "MasteringDisplayNotAllowed");
        assert_eq!(found, ["ST2067-21:2026:7.2.7/MasteringDisplayNotAllowed"]);
    }

    #[test]
    fn primaries_count_values_and_order() {
        let xml = source();
        let two = xml.replacen(
            "<r2:ColorPrimary>\n   <r2:X>7500</r2:X>\n   <r2:Y>3000</r2:Y>\n  </r2:ColorPrimary>",
            "",
            1,
        );
        assert_ne!(two, xml, "fixture layout changed");
        assert_eq!(
            reported(App2EEdition::V2023, &two, "ThreeColorPrimariesCount"),
            ["ST2067-21:2023:B.2/ThreeColorPrimariesCount"]
        );
        let big = xml.replace("<r2:X>34000</r2:X>", "<r2:X>70000</r2:X>");
        assert_eq!(
            reported(App2EEdition::V2016, &big, "ColorPrimaryValue"),
            ["ST2067-21:2016:C.2/ColorPrimaryValue"]
        );
        assert!(reported(App2EEdition::V2023, &xml, "MasteringDisplayPrimariesOrder").is_empty());
        let swapped = xml
            .replace("<r2:X>34000</r2:X>", "<r2:X>TMP</r2:X>")
            .replace("<r2:X>7500</r2:X>", "<r2:X>34000</r2:X>")
            .replace("<r2:X>TMP</r2:X>", "<r2:X>7500</r2:X>")
            .replace("<r2:Y>16000</r2:Y>", "<r2:Y>TMP</r2:Y>")
            .replace("<r2:Y>3000</r2:Y>", "<r2:Y>16000</r2:Y>")
            .replace("<r2:Y>TMP</r2:Y>", "<r2:Y>3000</r2:Y>");
        assert_eq!(
            reported(
                App2EEdition::V2026,
                &swapped,
                "MasteringDisplayPrimariesOrder"
            ),
            ["ST2067-21:2026:B.2/MasteringDisplayPrimariesOrder"]
        );
    }
}
