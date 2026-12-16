//! ST 2067-2 rules that relate the Resources of the core Sequences of a
//! Composition (MainImageSequence, MainAudioSequence and the timed text
//! sequences of Table 14) to the Track Files they reference:
//!
//! - **§6.3.1, §6.3.2, §6.3.3**: the Track File is of the kind the
//!   Sequence requires (image, audio, timed text).
//! - **§6.3.3**: the native duration of a timed text Resource reaches the
//!   time after which no element of its document is active, and no
//!   element of it is active without end.
//! - **2013, 2016 Annex E; 2020 Annex D**: a timed text Sequence that
//!   plays no content in a Segment holds one Resource there (see
//!   [`crate::validation::core_cpl::sparse_timed_text_issues`]).
//! - **§6.8**: the EssenceDescriptor a Resource references carries the File
//!   Descriptor of its Track File, and a Sample Rate.
//! - **§6.2.1**: without the Audio Track Files, the audio EssenceDescriptors
//!   of the CPL agree on the audio sampling rate and quantization.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::assetmap::ImfUuid;
use crate::catalogue::st2067_2::{self, St2067_2Edition};
use crate::cpl::CompositionPlaylist;
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::descriptor_compare::{canon, capped, compare, Comparison, Difference};
use crate::mxf::sadm_track_file::{cpl_descriptors, TrackFileHeader};
use crate::mxf::ttml_timing::{TimeBase, Timing};
use crate::validation::core_cpl::{CoreKind, CoreRef};

/// What a Track File carries, from the name of its essence descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Carries {
    Picture,
    Sound,
    TimedText,
    OtherData,
}

/// The kind of essence a File Descriptor names; `None` for a name that
/// says none (e.g. an unknown descriptor).
pub(crate) fn carries(descriptor: &str) -> Option<Carries> {
    match descriptor {
        "RGBADescriptor"
        | "CDCIDescriptor"
        | "GenericPictureEssenceDescriptor"
        | "MPEGVideoDescriptor"
        | "AVCDescriptor"
        | "VC2Descriptor" => Some(Carries::Picture),
        "WAVEPCMDescriptor"
        | "AES3PCMDescriptor"
        | "GenericSoundEssenceDescriptor"
        | "MGASoundEssenceDescriptor"
        | "IABEssenceDescriptor" => Some(Carries::Sound),
        "DCTimedTextDescriptor" | "TimedTextDescriptor" => Some(Carries::TimedText),
        "ANCDataDescriptor"
        | "VBIDataDescriptor"
        | "GenericDataEssenceDescriptor"
        | "ISXDDataEssenceDescriptor" => Some(Carries::OtherData),
        n if n.ends_with("PictureEssenceDescriptor") => Some(Carries::Picture),
        n if n.ends_with("SoundEssenceDescriptor") => Some(Carries::Sound),
        n if n.ends_with("DataEssenceDescriptor") => Some(Carries::OtherData),
        _ => None,
    }
}

/// A Track File of the package whose header metadata was read.
#[derive(Debug, Clone)]
pub(crate) struct CoreFile {
    pub path: PathBuf,
    pub header: TrackFileHeader,
    /// For a Timed Text Track File: the active intervals of its document,
    /// or why they were not read.
    pub timing: Option<Result<Timing, String>>,
}

/// The timing of `f`'s document when it applies in `ed`: a document of the
/// media time base always; of the smpte or clock time base only under
/// 2013, as 2016 and 2020 prohibit them through IMSC 1 (and without a
/// ttp:markerMode, smpte is continuous only in TTML 1.0, which 2013 cites).
fn timing_in(f: &CoreFile, ed: St2067_2Edition) -> Option<&Timing> {
    let t = f.timing.as_ref()?.as_ref().ok()?;
    (t.time_base == TimeBase::Media || ed == St2067_2Edition::V2013).then_some(t)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// The Resource `r` in its CPL (found by its Id after validation).
fn loc(cpl: &CompositionPlaylist, r: &CoreRef) -> Location {
    Location::new()
        .with_cpl(cpl.id)
        .with_segment(r.segment)
        .with_resource_id(r.resource_id.clone())
}

/// §6.3.1 to §6.3.3: the Track File `r` references is of the kind its
/// Sequence requires.
fn kind_issue(
    cpl: &CompositionPlaylist,
    r: &CoreRef,
    f: &CoreFile,
    ed: St2067_2Edition,
) -> Option<ValidationIssue> {
    let found = carries(&f.header.descriptor.name)?;
    let (rule, fits, what) = match r.kind {
        CoreKind::Image => (
            &st2067_2::MainImageResourceNotImageTrackFile,
            found == Carries::Picture,
            "The main image track of the CPL uses a track file that is not an image track file.",
        ),
        CoreKind::Audio => (
            &st2067_2::AudioResourceNotAudioTrackFile,
            found == Carries::Sound,
            "An audio track of the CPL uses a track file that is not an audio track file.",
        ),
        CoreKind::TimedText => (
            &st2067_2::TimedTextResourceNotTimedTextTrackFile,
            found == Carries::TimedText,
            "A timed text track of the CPL uses a track file that is not a timed text track file.",
        ),
    };
    if fits || !rule.in_edition(ed) {
        return None;
    }
    Some(
        ValidationIssue::from_rule(rule, ed, what)
            .with_detail(format!(
                "{} Resource {} references MXF {}, whose top-level File Package references a {}",
                r.sequence,
                r.resource_id,
                file_name(&f.path),
                f.header.descriptor.name
            ))
            .with_location(loc(cpl, r)),
    )
}

/// §6.3.1 and Annex C (2013, 2016 Annex D): an image Track File that
/// declares stereoscopic essence (a StereoscopicPictureSubDescriptor: both
/// eyes in one file) played by a monoscopic Resource, or as one eye of a
/// stereoscopic Resource.
fn stereo_essence_issue(
    cpl: &CompositionPlaylist,
    r: &CoreRef,
    f: &CoreFile,
    ed: St2067_2Edition,
) -> Option<ValidationIssue> {
    if r.kind != CoreKind::Image {
        return None;
    }
    let stereo = f
        .header
        .descriptor
        .child("SubDescriptors")
        .is_some_and(|s| {
            s.children
                .iter()
                .any(|c| c.name == "StereoscopicPictureSubDescriptor")
        });
    if !stereo {
        return None;
    }
    let (rule, what) = if r.eye {
        (
            &st2067_2::StereoEyeNotMonoscopic,
            "An eye of a stereoscopic Resource uses a track file that holds both eyes.",
        )
    } else {
        (
            &st2067_2::StereoscopicTrackFileInMonoscopicResource,
            "The main image track plays a stereoscopic track file as a monoscopic Resource.",
        )
    };
    Some(
        ValidationIssue::from_rule(rule, ed, what)
            .with_detail(format!(
                "{} Resource {} references MXF {}, whose {} has a \
                 StereoscopicPictureSubDescriptor (left and right eye frames in one file)",
                r.sequence,
                r.resource_id,
                file_name(&f.path),
                f.header.descriptor.name
            ))
            .with_location(loc(cpl, r)),
    )
}

/// Times are compared to the millisecond (see the rule's interpretation).
const TOLERANCE_S: f64 = 0.001;

/// §6.3.3: the native duration of a timed text Resource reaches the time
/// after which no element of the document is active, and no element is
/// active without end.
fn duration_issues(
    cpl: &CompositionPlaylist,
    r: &CoreRef,
    f: &CoreFile,
    ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    if r.kind != CoreKind::TimedText {
        return out;
    }
    let Some(t) = timing_in(f, ed) else {
        return out;
    };
    let media = t.time_base == TimeBase::Media;
    let native = r
        .edit_rate
        .filter(|(n, d)| *n > 0 && *d > 0)
        .zip(r.intrinsic_duration)
        .map(|((n, d), units)| (n, d, units, units as f64 * d as f64 / n as f64))
        .filter(|(.., native)| native.is_finite());
    if let (Some(last), Some((n, d, units, native))) = (t.last, native) {
        if last > native + TOLERANCE_S {
            let (rule, message, base) = if media {
                (
                    &st2067_2::TimedTextResourceDurationShort,
                    "A timed text resource ends before the last subtitle or caption of its document.",
                    String::new(),
                )
            } else {
                (
                    &st2067_2::TimedTextNonMediaDurationShort,
                    "A timed text resource ends before the last subtitle or caption of its \
                     document, when the document's times count from zero.",
                    format!(
                        " (ttp:timeBase {}, read as a time coordinate from 0)",
                        t.time_base.name()
                    ),
                )
            };
            out.push(
                ValidationIssue::from_rule(rule, ed, message)
                    .with_detail(format!(
                        "{} Resource {}: IntrinsicDuration {units} at EditRate {n} {d} is \
                         {native:.3} s, but an element of the document in MXF {} is active \
                         until {last:.3} s{base}",
                        r.sequence,
                        r.resource_id,
                        file_name(&f.path)
                    ))
                    .with_location(loc(cpl, r)),
            );
        }
    }
    if let Some(o) = &t.open_ended {
        out.push(
            ValidationIssue::from_rule(
                &st2067_2::TimedTextActiveWithoutEnd,
                ed,
                "A subtitle or caption in a timed text resource never ends.",
            )
            .with_suggestion("Give the element, or one of its parents, an end or a dur.")
            .with_detail(format!(
                "{} Resource {}: in the document in MXF {}, the {} is active from {:.3} s and \
                 has no end, given or implicit, so no native duration covers the document",
                r.sequence,
                r.resource_id,
                file_name(&f.path),
                o.element,
                o.begin
            ))
            .with_location(loc(cpl, r)),
        );
    }
    out
}

/// The coverage notice for a timed text Track File whose document's timing
/// was not evaluated: the §6.3.3 duration rules and the sparse timed text
/// annex did not run on it.
fn timing_not_checked(
    cpl: &CompositionPlaylist,
    r: &CoreRef,
    f: &CoreFile,
) -> Option<ValidationIssue> {
    let Some(Err(why)) = &f.timing else {
        return None;
    };
    let name = file_name(&f.path);
    Some(
        ValidationIssue::from_rule(
            &crate::catalogue::imferno::TimedTextTimingNotChecked,
            crate::catalogue::imferno::ImfernoEdition::Current,
            // The file is in the detail; the location is the Resource.
            "Skipped the timing checks of a timed text document: its timing could not be \
             evaluated.",
        )
        .with_detail(format!(
            "The timing of the document in MXF {name}, which {} Resource {} plays, was not \
             evaluated because {why}. So imferno did not check that its timed text Resources \
             last until the last moment an element of the document is active (ST 2067-2 \
             §6.3.3), nor whether a Sequence that shows nothing in a Segment holds one Resource \
             there (the sparse timed text annex). The report is not fully validated.",
            r.sequence, r.resource_id
        ))
        .with_location(loc(cpl, r)),
    )
}

/// The most differences, and things not compared, a finding's detail
/// spells out ("and 12 more").
const DETAIL_ITEMS: usize = 20;

/// §6.8: the finding for the CPL EssenceDescriptor `se` whose comparison
/// with the File Descriptor of the Track File at `path` is `c` (see
/// [`compare`]), or `None` when they agree. `user` names the Resource that
/// references both, `kind` the Track File for a reader ("a track file").
pub(crate) fn difference_issue(
    cpl: &CompositionPlaylist,
    se: &str,
    c: &Comparison,
    user: &str,
    path: &Path,
    kind: &str,
    ed: St2067_2Edition,
) -> Option<ValidationIssue> {
    let first: &Difference = c.diffs.first()?;
    // The message names what differs (it has room for a few words); the
    // detail gives the values and where each difference is.
    let message = match c.diffs.len() {
        1 => format!(
            "The CPL's description of {kind} differs from the file in {}.",
            first.short
        ),
        n => format!(
            "The CPL's description of {kind} differs from the file in {n} places, such as {}.",
            first.short
        ),
    };
    let message = if message.chars().count() > 140 {
        match c.diffs.len() {
            1 => format!("The CPL's description of {kind} differs from the file in one place."),
            n => format!("The CPL's description of {kind} differs from the file in {n} places."),
        }
    } else {
        message
    };
    let also = if c.not_compared.is_empty() {
        String::new()
    } else {
        format!(
            "; not compared: {}",
            capped(&c.not_compared, DETAIL_ITEMS, "; ")
        )
    };
    let mut diffs = c
        .diffs
        .iter()
        .take(DETAIL_ITEMS)
        .map(|d| format!("{} (at {})", d.text, d.path))
        .collect::<Vec<_>>()
        .join("; ");
    if c.diffs.len() > DETAIL_ITEMS {
        diffs.push_str(&format!("; and {} more", c.diffs.len() - DETAIL_ITEMS));
    }
    let se = se.trim_start_matches("urn:uuid:");
    Some(
        ValidationIssue::from_rule(
            &st2067_2::EssenceDescriptorDiffersFromTrackFile,
            ed,
            message,
        )
        .with_suggestion("Copy the track file's descriptor into the CPL EssenceDescriptor.")
        .with_detail(format!(
            "EssenceDescriptor urn:uuid:{se} (SourceEncoding of {user}) against MXF {}: {}{also}",
            file_name(path),
            diffs
        ))
        .with_location(Location::cpl_element(
            cpl.id,
            format!(
                "EssenceDescriptorList/EssenceDescriptor[Id=urn:uuid:{se}]/{}",
                first.path
            ),
        )),
    )
}

/// The ST 2067-2 checks of one Composition on its core Resources (see the
/// module documentation). `files` holds the Track Files of the package that
/// were read, by lower-case UUID; `audio_read` tells whether an Audio Track
/// File was read or is in the package (its §6.2.1 check then runs on the
/// files, or is announced as not run); only when none is are the CPL's
/// copies of the descriptors compared.
pub(crate) fn check_composition(
    cpl: &CompositionPlaylist,
    refs: &[CoreRef],
    files: &HashMap<String, CoreFile>,
    audio_read: &dyn Fn(&str) -> bool,
    ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let descriptors = cpl.source_xml.as_deref().and_then(cpl_descriptors);
    let mut kinds_seen: HashSet<(String, String)> = HashSet::new();
    // Once per Track File and Sequence, and per rule (an eye or not).
    let mut stereo_seen: HashSet<(String, String, bool)> = HashSet::new();
    let mut compared: HashSet<(String, String)> = HashSet::new();
    let mut sample_rate_seen: HashSet<String> = HashSet::new();
    let mut timing_seen: HashSet<String> = HashSet::new();
    for r in refs {
        let descriptor = r
            .source_encoding
            .as_ref()
            .and_then(|se| descriptors.as_ref()?.get(se).map(|d| (se, d)));
        // §6.8: Sample Rate is a Required File Descriptor item.
        if let Some((se, d)) = descriptor {
            if d.name != "MultipleDescriptor"
                && d.value("SampleRate").is_none()
                && carries(&d.name).is_some()
                && sample_rate_seen.insert(se.clone())
            {
                out.push(
                    ValidationIssue::from_rule(
                        &st2067_2::EssenceDescriptorSampleRateMissing,
                        ed,
                        "An essence descriptor in the CPL has no sample rate.",
                    )
                    .with_detail(format!(
                        "EssenceDescriptor urn:uuid:{se} ({}), referenced by {} Resource {}, has \
                         no SampleRate; it is a Required item of every File Descriptor \
                         (ST 377-1 Annex F.2)",
                        d.name, r.sequence, r.resource_id
                    ))
                    .with_location(loc(cpl, r)),
                );
            }
        }
        let Some(f) = files.get(&r.track_file_id) else {
            continue;
        };
        if kinds_seen.insert((r.track_file_id.clone(), r.sequence.clone())) {
            out.extend(kind_issue(cpl, r, f, ed));
        }
        if stereo_seen.insert((r.track_file_id.clone(), r.sequence.clone(), r.eye)) {
            out.extend(stereo_essence_issue(cpl, r, f, ed));
        }
        out.extend(duration_issues(cpl, r, f, ed));
        if r.kind == CoreKind::TimedText && timing_seen.insert(r.track_file_id.clone()) {
            out.extend(timing_not_checked(cpl, r, f));
        }
        // §6.8 against the Track File.
        let Some((se, d)) = descriptor else { continue };
        if !compared.insert((se.clone(), r.track_file_id.clone())) {
            continue;
        }
        out.extend(difference_issue(
            cpl,
            se,
            &compare(d, &f.header.top),
            &format!("{} Resource {}", r.sequence, r.resource_id),
            &f.path,
            "a track file",
            ed,
        ));
    }
    // Annex E (2020: Annex D): sparse timed text.
    out.extend(crate::validation::core_cpl::sparse_timed_text_issues(
        cpl,
        refs,
        &|id| timing_in(files.get(id)?, ed),
        ed,
    ));
    // §6.2.1 from the CPL, when no Audio Track File of it was read.
    let audio: Vec<&CoreRef> = refs.iter().filter(|r| r.kind == CoreKind::Audio).collect();
    if !audio.is_empty() && !audio.iter().any(|r| audio_read(&r.track_file_id)) {
        if let Some(descriptors) = &descriptors {
            for (item, what) in [
                ("AudioSampleRate", "sample rates"),
                ("QuantizationBits", "bit depths"),
            ] {
                let mut values: Vec<String> = Vec::new();
                for r in &audio {
                    let Some(v) = r
                        .source_encoding
                        .as_ref()
                        .and_then(|se| descriptors.get(se))
                        .filter(|d| {
                            matches!(d.name.as_str(), "WAVEPCMDescriptor" | "AES3PCMDescriptor")
                        })
                        .and_then(|d| d.value(item))
                    else {
                        continue;
                    };
                    let v = canon(v);
                    if !values.contains(&v) {
                        values.push(v);
                    }
                }
                if values.len() > 1 {
                    out.push(
                        ValidationIssue::from_rule(
                            &st2067_2::AudioEssenceNotHomogeneous,
                            ed,
                            format!(
                                "The audio essence descriptors of this CPL have different {what}."
                            ),
                        )
                        .with_detail(format!(
                            "The WAVEPCMDescriptors that the MainAudioSequence Resources of CPL {} \
                             reference have {item} {}; the Audio Track Files are not in the \
                             package, so the CPL's copies of their descriptors (§6.8) are compared",
                            cpl.id,
                            values.join(", ")
                        ))
                        .with_location(Location::new().with_cpl(cpl.id)),
                    );
                }
            }
        }
    }
    out
}

/// The Track File of the package with UUID `id`, as [`check_composition`]
/// keys it.
pub(crate) fn key(id: &ImfUuid) -> String {
    id.to_string().to_ascii_lowercase()
}

/// Run [`check_composition`] on `xml` as a CPL, discarding the results:
/// once with each Resource's EssenceDescriptor standing in for its Track
/// File's File Descriptor (§6.8), once without Track Files (§6.2.1), in
/// every edition. For the fuzz targets: none of it may panic.
#[doc(hidden)]
pub fn fuzz(xml: &str) {
    let Ok(cpl) = crate::cpl::parse_cpl(xml) else {
        return;
    };
    let descriptors = cpl_descriptors(xml).unwrap_or_default();
    for ed in [
        St2067_2Edition::V2013,
        St2067_2Edition::V2016,
        St2067_2Edition::V2020,
    ] {
        let refs = crate::validation::core_cpl::core_track_file_refs(&cpl, ed);
        let files: HashMap<String, CoreFile> = refs
            .iter()
            .filter_map(|r| {
                let d = descriptors.get(r.source_encoding.as_ref()?)?.clone();
                let header = TrackFileHeader {
                    top: d.clone(),
                    descriptor: d,
                    edit_rate: None,
                    data_definition: None,
                    track_set: None,
                    segment_set: None,
                    duration: None,
                    index: None,
                };
                let file = CoreFile {
                    path: PathBuf::from("fuzz.mxf"),
                    header,
                    timing: None,
                };
                Some((r.track_file_id.clone(), file))
            })
            .collect();
        let _ = check_composition(&cpl, &refs, &files, &|_| true, ed);
        let _ = check_composition(&cpl, &refs, &HashMap::new(), &|_| false, ed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::rule::{Edition, Rule};
    use crate::mxf::sadm_track_file::Node;
    use crate::validation::core_cpl::core_track_file_refs;

    const ALL: [St2067_2Edition; 3] = [
        St2067_2Edition::V2013,
        St2067_2Edition::V2016,
        St2067_2Edition::V2020,
    ];
    const IMAGE_FILE: &str = "61d91654-2650-4abf-abbc-ad2c7f640bf8";
    const AUDIO_FILE: &str = "9fcb24c4-5c57-4082-a694-7470d5168aa4";
    const TEXT_FILE: &str = "aaaaaaaa-0000-4000-8000-000000000003";
    const IMAGE_ED: &str = "4c109a4a-9711-4d8f-bd89-6449a0fc6738";
    const AUDIO_ED: &str = "0a2446df-ed83-4a79-89e7-85e5c52d942f";
    const AUDIO_ED_2: &str = "0a2446df-ed83-4a79-89e7-85e5c52d9430";

    /// A CPL of `test-data/` with one Main Image and one Main Audio
    /// Resource, each with its EssenceDescriptor.
    fn cpl_xml() -> String {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-data/OPL/CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml");
        std::fs::read_to_string(path).unwrap()
    }

    fn edit(xml: &str, from: &str, to: &str) -> String {
        assert!(xml.contains(from), "{from:?} not found");
        xml.replacen(from, to, 1)
    }

    /// The part of `xml` from the start of the element `open` that
    /// contains `inner` to the end of its `close` tag.
    fn span(xml: &str, open: &str, inner: &str, close: &str) -> (usize, usize) {
        let at = xml.find(inner).unwrap();
        let start = xml[..at].rfind(open).unwrap();
        let end = start + xml[start..].find(close).unwrap() + close.len();
        (start, end)
    }

    /// `xml` with a SubtitlesSequence of one Resource: IntrinsicDuration
    /// 240 at 24 1 (10 s), referencing [`TEXT_FILE`].
    fn with_subtitles(xml: &str) -> String {
        edit(
            xml,
            "<cc:MainImageSequence",
            r#"<cc:SubtitlesSequence xmlns:cc="http://www.smpte-ra.org/schemas/2067-2/2013">
<Id>urn:uuid:aaaaaaaa-0000-4000-8000-000000000001</Id>
<TrackId>urn:uuid:aaaaaaaa-0000-4000-8000-000000000000</TrackId>
<ResourceList>
<Resource xsi:type="TrackFileResourceType">
<Id>urn:uuid:aaaaaaaa-0000-4000-8000-000000000002</Id>
<EditRate>24 1</EditRate>
<IntrinsicDuration>240</IntrinsicDuration>
<TrackFileId>urn:uuid:aaaaaaaa-0000-4000-8000-000000000003</TrackFileId>
</Resource>
</ResourceList>
</cc:SubtitlesSequence>
<cc:MainImageSequence"#,
        )
    }

    fn node(name: &str, items: &[(&str, &str)]) -> Node {
        Node {
            name: name.to_string(),
            text: String::new(),
            children: items
                .iter()
                .map(|(k, v)| Node {
                    name: k.to_string(),
                    text: v.to_string(),
                    children: Vec::new(),
                })
                .collect(),
        }
    }

    fn file(top: Node, timing: Option<Result<Timing, String>>) -> CoreFile {
        CoreFile {
            path: PathBuf::from("/t.mxf"),
            header: TrackFileHeader {
                top: top.clone(),
                descriptor: top,
                edit_rate: None,
                data_definition: None,
                track_set: None,
                segment_set: None,
                duration: None,
                index: None,
            },
            timing,
        }
    }

    /// The EssenceDescriptor `id` of `xml`, as a Track File would carry it.
    fn descriptor_of(xml: &str, id: &str) -> Node {
        cpl_descriptors(xml).unwrap().remove(id).unwrap()
    }

    fn run(
        xml: &str,
        files: &[(&str, CoreFile)],
        audio_read: bool,
        ed: St2067_2Edition,
    ) -> Vec<ValidationIssue> {
        let cpl = crate::cpl::parse_cpl(xml).expect("CPL parses");
        let refs = core_track_file_refs(&cpl, ed);
        let files: HashMap<String, CoreFile> = files
            .iter()
            .map(|(k, f)| (k.to_string(), f.clone()))
            .collect();
        check_composition(&cpl, &refs, &files, &|_| audio_read, ed)
    }

    fn hits<'a>(
        issues: &'a [ValidationIssue],
        rule: &Rule<St2067_2Edition>,
    ) -> Vec<&'a ValidationIssue> {
        issues.iter().filter(|i| i.is(rule)).collect()
    }

    #[test]
    fn track_files_of_the_kind_the_sequence_requires_are_accepted() {
        let xml = cpl_xml();
        let files = [
            (IMAGE_FILE, file(descriptor_of(&xml, IMAGE_ED), None)),
            (AUDIO_FILE, file(descriptor_of(&xml, AUDIO_ED), None)),
        ];
        for ed in ALL {
            let found = run(&xml, &files, true, ed);
            assert!(found.is_empty(), "{found:#?}");
        }
    }

    #[test]
    fn a_main_image_resource_on_an_audio_track_file_is_reported() {
        let xml = cpl_xml();
        let files = [(IMAGE_FILE, file(descriptor_of(&xml, AUDIO_ED), None))];
        for ed in ALL {
            let found = run(&xml, &files, true, ed);
            let h = hits(&found, &st2067_2::MainImageResourceNotImageTrackFile);
            assert_eq!(h.len(), 1, "{found:#?}");
            assert_eq!(
                h[0].code,
                format!(
                    "ST2067-2:{}:6.3.1/MainImageResourceNotImageTrackFile",
                    ed.label()
                )
            );
        }
    }

    /// The image descriptor of `xml` with a StereoscopicPictureSubDescriptor:
    /// a Track File holding both eyes.
    fn stereoscopic(xml: &str) -> Node {
        let mut d = descriptor_of(xml, IMAGE_ED);
        let sub = node("StereoscopicPictureSubDescriptor", &[]);
        match d.children.iter_mut().find(|c| c.name == "SubDescriptors") {
            Some(s) => s.children.push(sub),
            None => d.children.push(Node {
                name: "SubDescriptors".into(),
                text: String::new(),
                children: vec![sub],
            }),
        }
        d
    }

    /// `xml` with its Main Image Resource made the two eyes of a
    /// stereoscopic Resource.
    fn with_stereo_resource(xml: &str) -> String {
        let seq = xml.find("MainImageSequence").unwrap();
        let open = seq + xml[seq..].find("<Resource ").unwrap();
        let body = open + xml[open..].find('>').unwrap() + 1;
        let close = body + xml[body..].find("</Resource>").unwrap();
        let inner = &xml[body..close];
        let at = inner.find("<IntrinsicDuration>").unwrap();
        let duration = &inner[at..at + inner[at..].find("</IntrinsicDuration>").unwrap()];
        format!(
            "{}<Resource xsi:type=\"cc:StereoImageTrackFileResourceType\">\
             <Id>urn:uuid:bbbbbbbb-0000-4000-8000-000000000001</Id>{duration}</IntrinsicDuration>\
             <cc:LeftEye>{inner}</cc:LeftEye><cc:RightEye>{inner}</cc:RightEye></Resource>{}",
            &xml[..open],
            &xml[close + "</Resource>".len()..]
        )
    }

    #[test]
    fn a_stereoscopic_track_file_in_a_monoscopic_resource_is_reported() {
        let xml = cpl_xml();
        let mono = [(IMAGE_FILE, file(descriptor_of(&xml, IMAGE_ED), None))];
        let both = [(IMAGE_FILE, file(stereoscopic(&xml), None))];
        for ed in ALL {
            let found = run(&xml, &mono, true, ed);
            assert!(
                hits(&found, &st2067_2::StereoscopicTrackFileInMonoscopicResource).is_empty(),
                "{found:#?}"
            );
            let found = run(&xml, &both, true, ed);
            let h = hits(&found, &st2067_2::StereoscopicTrackFileInMonoscopicResource);
            assert_eq!(h.len(), 1, "{found:#?}");
            assert_eq!(
                h[0].code,
                format!(
                    "ST2067-2:{}:6.3.1/StereoscopicTrackFileInMonoscopicResource",
                    ed.label()
                )
            );
            assert!(hits(&found, &st2067_2::StereoEyeNotMonoscopic).is_empty());
        }
        // Two Resources that play the file: reported once.
        let seq = xml.find("MainImageSequence").unwrap();
        let open = seq + xml[seq..].find("<Resource ").unwrap();
        let close = open + xml[open..].find("</Resource>").unwrap() + "</Resource>".len();
        let resource = &xml[open..close];
        let id_at = resource.find("<Id>").unwrap() + "<Id>".len();
        let id_end = resource.find("</Id>").unwrap();
        let second = resource.replace(
            &resource[id_at..id_end],
            "urn:uuid:cccccccc-0000-4000-8000-000000000001",
        );
        let twice = format!("{}{second}{}", &xml[..close], &xml[close..]);
        let found = run(&twice, &both, true, St2067_2Edition::V2020);
        assert_eq!(
            hits(&found, &st2067_2::StereoscopicTrackFileInMonoscopicResource).len(),
            1,
            "{found:#?}"
        );
    }

    #[test]
    fn an_eye_on_a_stereoscopic_track_file_is_reported() {
        let xml = with_stereo_resource(&cpl_xml());
        let mono = [(IMAGE_FILE, file(descriptor_of(&xml, IMAGE_ED), None))];
        let both = [(IMAGE_FILE, file(stereoscopic(&xml), None))];
        for ed in ALL {
            let found = run(&xml, &mono, true, ed);
            assert!(
                hits(&found, &st2067_2::StereoEyeNotMonoscopic).is_empty(),
                "{found:#?}"
            );
            let found = run(&xml, &both, true, ed);
            // Both eyes play the one file: reported once.
            let h = hits(&found, &st2067_2::StereoEyeNotMonoscopic);
            assert_eq!(h.len(), 1, "{found:#?}");
            assert!(
                hits(&found, &st2067_2::StereoscopicTrackFileInMonoscopicResource).is_empty(),
                "{found:#?}"
            );
        }
    }

    #[test]
    fn a_main_audio_resource_on_an_image_track_file_is_reported() {
        let xml = cpl_xml();
        let files = [(AUDIO_FILE, file(descriptor_of(&xml, IMAGE_ED), None))];
        for ed in ALL {
            let found = run(&xml, &files, true, ed);
            let h = hits(&found, &st2067_2::AudioResourceNotAudioTrackFile);
            assert_eq!(h.len(), 1, "{found:#?}");
            assert_eq!(
                h[0].code,
                format!(
                    "ST2067-2:{}:6.3.2/AudioResourceNotAudioTrackFile",
                    ed.label()
                )
            );
        }
    }

    #[test]
    fn a_timed_text_resource_on_an_image_track_file_is_reported() {
        let xml = with_subtitles(&cpl_xml());
        let image = descriptor_of(&xml, IMAGE_ED);
        let text = node("DCTimedTextDescriptor", &[("SampleRate", "24/1")]);
        for ed in ALL {
            let found = run(&xml, &[(TEXT_FILE, file(image.clone(), None))], true, ed);
            let h = hits(&found, &st2067_2::TimedTextResourceNotTimedTextTrackFile);
            assert_eq!(h.len(), 1, "{found:#?}");
            assert_eq!(
                h[0].code,
                format!(
                    "ST2067-2:{}:6.3.3/TimedTextResourceNotTimedTextTrackFile",
                    ed.label()
                )
            );
            let found = run(&xml, &[(TEXT_FILE, file(text.clone(), None))], true, ed);
            assert!(hits(&found, &st2067_2::TimedTextResourceNotTimedTextTrackFile).is_empty());
        }
    }

    fn document(body: &str) -> Option<Result<Timing, String>> {
        document_with("", body)
    }

    fn document_with(params: &str, body: &str) -> Option<Result<Timing, String>> {
        let doc = format!(
            r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttp="http://www.w3.org/ns/ttml#parameter" {params}><head/><body>{body}</body></tt>"#
        );
        Some(crate::mxf::ttml_timing::timing(&doc).map_err(|e| e.to_string()))
    }

    #[test]
    fn a_timed_text_resource_shorter_than_its_document_is_reported() {
        let xml = with_subtitles(&cpl_xml());
        let text = node("DCTimedTextDescriptor", &[("SampleRate", "24/1")]);
        let at = |body: &str| [(TEXT_FILE, file(text.clone(), document(body)))];
        for ed in ALL {
            // The Resource is 10 s long.
            for fits in [
                r#"<p begin="1s" end="10s">a</p>"#,
                r#"<p begin="00:00:09" end="00:00:10.0005">a</p>"#,
                "<p>untimed</p>",
            ] {
                let found = run(&xml, &at(fits), true, ed);
                assert!(
                    hits(&found, &st2067_2::TimedTextResourceDurationShort).is_empty(),
                    "{fits}: {found:#?}"
                );
            }
            for long in [
                r#"<p begin="9s" end="12s">a</p>"#,
                r#"<div begin="5s"><p begin="4s" dur="2s">a</p></div>"#,
                r#"<p begin="11s">open end</p>"#,
            ] {
                let found = run(&xml, &at(long), true, ed);
                let h = hits(&found, &st2067_2::TimedTextResourceDurationShort);
                assert_eq!(h.len(), 1, "{long}: {found:#?}");
                assert_eq!(
                    h[0].code,
                    format!(
                        "ST2067-2:{}:6.3.3/TimedTextResourceDurationShort",
                        ed.label()
                    )
                );
            }
            // A document that is not evaluated is not reported.
            let found = run(
                &xml,
                &[(TEXT_FILE, file(text.clone(), Some(Err("seq".into()))))],
                true,
                ed,
            );
            assert!(hits(&found, &st2067_2::TimedTextResourceDurationShort).is_empty());
        }
    }

    #[test]
    fn an_element_without_end_is_reported() {
        let xml = with_subtitles(&cpl_xml());
        let text = node("DCTimedTextDescriptor", &[("SampleRate", "24/1")]);
        let at = |body: &str| [(TEXT_FILE, file(text.clone(), document(body)))];
        for ed in ALL {
            for open in [
                "<p>untimed</p>",
                r#"<div><p begin="1s">a</p></div>"#,
                r#"<p begin="1s" end="indefinite">a</p>"#,
            ] {
                let found = run(&xml, &at(open), true, ed);
                let h = hits(&found, &st2067_2::TimedTextActiveWithoutEnd);
                assert_eq!(h.len(), 1, "{open}: {found:#?}");
                assert_eq!(
                    h[0].code,
                    format!("ST2067-2:{}:6.3.3/TimedTextActiveWithoutEnd", ed.label())
                );
                assert!(hits(&found, &st2067_2::TimedTextResourceDurationShort).is_empty());
            }
            for closed in [
                r#"<div><p begin="1s" end="2s">a<span>b</span></p></div>"#,
                r#"<div timeContainer="seq"><p dur="1s">a</p><p dur="2s">b</p></div>"#,
                r#"<div end="3s"><p>a</p></div>"#,
            ] {
                let found = run(&xml, &at(closed), true, ed);
                assert!(
                    hits(&found, &st2067_2::TimedTextActiveWithoutEnd).is_empty(),
                    "{closed}: {found:#?}"
                );
            }
        }
    }

    #[test]
    fn a_document_whose_timing_is_not_evaluated_is_named() {
        let xml = with_subtitles(&cpl_xml());
        let text = node("DCTimedTextDescriptor", &[("SampleRate", "24/1")]);
        for ed in ALL {
            let f = [(
                TEXT_FILE,
                file(text.clone(), document(r#"<p begin="soon">a</p>"#)),
            )];
            let found = run(&xml, &f, true, ed);
            let notes: Vec<_> = found
                .iter()
                .filter(|i| i.is(&crate::catalogue::imferno::TimedTextTimingNotChecked))
                .collect();
            assert_eq!(notes.len(), 1, "{found:#?}");
            assert_eq!(notes[0].code, "IMFERNO:Mxf/TimedTextTimingNotChecked");
            assert_eq!(notes[0].severity, crate::diagnostics::Severity::Info);
            let detail = notes[0].detail.as_deref().unwrap_or_default();
            assert!(detail.contains("'soon' cannot be read"), "{detail}");
            // A document that was read: no notice.
            let f = [(
                TEXT_FILE,
                file(text.clone(), document(r#"<p begin="1s" end="2s">a</p>"#)),
            )];
            assert!(run(&xml, &f, true, ed).is_empty());
        }
    }

    #[test]
    fn sequential_timing_is_read_for_the_duration() {
        let xml = with_subtitles(&cpl_xml());
        let text = node("DCTimedTextDescriptor", &[("SampleRate", "24/1")]);
        // 4 s, 4 s and 3 s in sequence: 11 s, past the 10 s Resource.
        let body =
            r#"<div timeContainer="seq"><p dur="4s">a</p><p dur="4s">b</p><p dur="3s">c</p></div>"#;
        for ed in ALL {
            let found = run(
                &xml,
                &[(TEXT_FILE, file(text.clone(), document(body)))],
                true,
                ed,
            );
            assert_eq!(
                hits(&found, &st2067_2::TimedTextResourceDurationShort).len(),
                1,
                "{found:#?}"
            );
        }
    }

    #[test]
    fn smpte_and_clock_times_are_read_under_2013_only() {
        let xml = with_subtitles(&cpl_xml());
        let text = node("DCTimedTextDescriptor", &[("SampleRate", "24/1")]);
        let cases = [
            // Continuous by default in TTML 1.0 (2010).
            (
                r#"ttp:timeBase="smpte" ttp:frameRate="24""#,
                r#"<p begin="00:00:01:00" end="00:00:12:00">a</p>"#,
            ),
            (
                r#"ttp:timeBase="smpte" ttp:markerMode="continuous" ttp:frameRate="24""#,
                r#"<p begin="10:00:00:00" end="10:00:02:00">a</p>"#,
            ),
            (
                r#"ttp:timeBase="clock""#,
                r#"<p begin="12:00:00" end="12:00:02">a</p>"#,
            ),
        ];
        for (params, body) in cases {
            let f = [(TEXT_FILE, file(text.clone(), document_with(params, body)))];
            let found = run(&xml, &f, true, St2067_2Edition::V2013);
            let h = hits(&found, &st2067_2::TimedTextNonMediaDurationShort);
            assert_eq!(h.len(), 1, "{params}: {found:#?}");
            assert_eq!(
                h[0].code,
                "ST2067-2:2013:6.3.3/TimedTextNonMediaDurationShort"
            );
            assert!(hits(&found, &st2067_2::TimedTextResourceDurationShort).is_empty());
            // 2016 and 2020 prohibit these time bases (IMSC 1): not read.
            for ed in [St2067_2Edition::V2016, St2067_2Edition::V2020] {
                let found = run(&xml, &f, true, ed);
                assert!(
                    found.iter().all(|i| !i.code.contains("6.3.3/")),
                    "{found:#?}"
                );
            }
        }
        // Within the Resource: nothing.
        let f = [(
            TEXT_FILE,
            file(
                text.clone(),
                document_with(
                    r#"ttp:timeBase="smpte" ttp:frameRate="24""#,
                    r#"<p begin="00:00:01:00" end="00:00:09:23">a</p>"#,
                ),
            ),
        )];
        assert!(run(&xml, &f, true, St2067_2Edition::V2013).is_empty());
    }

    /// `with_subtitles` with a second Resource in the SubtitlesSequence:
    /// the first plays 0 s to 2 s of the document, the second 5 s to 7 s.
    fn with_two_subtitle_resources() -> String {
        let xml = with_subtitles(&cpl_xml());
        let xml = edit(
            &xml,
            "<EditRate>24 1</EditRate>\n<IntrinsicDuration>240</IntrinsicDuration>",
            "<EditRate>24 1</EditRate>\n<IntrinsicDuration>240</IntrinsicDuration>\n<SourceDuration>48</SourceDuration>",
        );
        edit(
            &xml,
            "</Resource>\n</ResourceList>\n</cc:SubtitlesSequence>",
            r#"</Resource>
<Resource xsi:type="TrackFileResourceType">
<Id>urn:uuid:aaaaaaaa-0000-4000-8000-000000000004</Id>
<EditRate>24 1</EditRate>
<IntrinsicDuration>240</IntrinsicDuration>
<EntryPoint>120</EntryPoint>
<SourceDuration>48</SourceDuration>
<TrackFileId>urn:uuid:aaaaaaaa-0000-4000-8000-000000000003</TrackFileId>
</Resource>
</ResourceList>
</cc:SubtitlesSequence>"#,
        )
    }

    #[test]
    fn a_segment_without_timed_text_in_several_resources_is_reported() {
        let xml = with_two_subtitle_resources();
        let text = node("DCTimedTextDescriptor", &[("SampleRate", "24/1")]);
        let at = |body: &str| [(TEXT_FILE, file(text.clone(), document(body)))];
        for ed in ALL {
            // Text only from 3 s to 4 s, which neither Resource plays.
            let found = run(
                &xml,
                &at(r#"<div><p begin="3s" end="4s">a</p></div>"#),
                true,
                ed,
            );
            let h = hits(&found, &st2067_2::SparseTimedTextNotSingleResource);
            assert_eq!(h.len(), 1, "{found:#?}");
            let annex = if ed == St2067_2Edition::V2020 {
                "D"
            } else {
                "E"
            };
            assert_eq!(
                h[0].code,
                format!(
                    "ST2067-2:{}:{annex}/SparseTimedTextNotSingleResource",
                    ed.label()
                )
            );
            assert_eq!(h[0].severity, crate::diagnostics::Severity::Warning);
            // An empty timeline: the same.
            let found = run(&xml, &at(""), true, ed);
            assert_eq!(
                hits(&found, &st2067_2::SparseTimedTextNotSingleResource).len(),
                1
            );
            // Text that the second Resource plays, or an image the first
            // plays: nothing.
            for shown in [
                r#"<p begin="6s" end="9s">a</p>"#,
                r##"<div begin="1s" dur="1s" xmlns:s="urn:x" s:backgroundImage="#i"/>"##,
            ] {
                let found = run(&xml, &at(shown), true, ed);
                assert!(
                    hits(&found, &st2067_2::SparseTimedTextNotSingleResource).is_empty(),
                    "{shown}: {found:#?}"
                );
            }
            // A document that was not read: not judged.
            let found = run(
                &xml,
                &[(TEXT_FILE, file(text.clone(), Some(Err("x".into()))))],
                true,
                ed,
            );
            assert!(hits(&found, &st2067_2::SparseTimedTextNotSingleResource).is_empty());
        }
        // One Resource with nothing to show is what the annex asks for.
        let xml = with_subtitles(&cpl_xml());
        for ed in ALL {
            let found = run(&xml, &at(""), true, ed);
            assert!(hits(&found, &st2067_2::SparseTimedTextNotSingleResource).is_empty());
        }
    }

    #[test]
    fn a_descriptor_that_differs_from_the_track_file_is_reported() {
        let xml = cpl_xml();
        let mut image = descriptor_of(&xml, IMAGE_ED);
        for c in image
            .children
            .iter_mut()
            .filter(|c| c.name == "StoredWidth")
        {
            c.text = "1920".into();
        }
        let mut audio = descriptor_of(&xml, AUDIO_ED);
        audio.children.retain(|c| c.name != "SubDescriptors");
        for ed in ALL {
            let found = run(&xml, &[(IMAGE_FILE, file(image.clone(), None))], true, ed);
            let h = hits(&found, &st2067_2::EssenceDescriptorDiffersFromTrackFile);
            assert_eq!(h.len(), 1, "{found:#?}");
            assert_eq!(
                h[0].code,
                format!(
                    "ST2067-2:{}:6.8/EssenceDescriptorDiffersFromTrackFile",
                    ed.label()
                )
            );
            assert!(h[0].detail.as_deref().unwrap().contains(
                "StoredWidth of RGBADescriptor is \"3840\" in the CPL, \"1920\" in the Track File"
            ));
            assert_eq!(
                h[0].location.path.as_deref(),
                Some(
                    format!(
                        "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor\
                         [Id=urn:uuid:{IMAGE_ED}]/RGBADescriptor/StoredWidth"
                    )
                    .as_str()
                )
            );
            // SubDescriptors the CPL has and the file lacks are a
            // difference too.
            let found = run(&xml, &[(AUDIO_FILE, file(audio.clone(), None))], true, ed);
            let h = hits(&found, &st2067_2::EssenceDescriptorDiffersFromTrackFile);
            assert_eq!(h.len(), 1, "{found:#?}");
            assert!(h[0].detail.as_deref().unwrap().contains(
                "WAVEPCMDescriptor has SubDescriptors in the CPL, none in the Track File"
            ));
        }
        // The case of ULs, whitespace and the UL version byte do not count.
        let mut same = descriptor_of(&xml, IMAGE_ED);
        for c in same.children.iter_mut() {
            let text = if c.text.contains("urn:") {
                c.text.to_ascii_uppercase()
            } else {
                c.text.clone()
            };
            c.text = format!(" {text} ");
        }
        let found = run(
            &xml,
            &[(IMAGE_FILE, file(same, None))],
            true,
            St2067_2Edition::V2020,
        );
        assert!(hits(&found, &st2067_2::EssenceDescriptorDiffersFromTrackFile).is_empty());
        assert_eq!(
            canon("urn:smpte:ul:060e2b34.0401010d.0d010301.020c0600"),
            canon("urn:smpte:ul:060e2b34.04010101.0d010301.020c0600")
        );
    }

    #[test]
    fn a_descriptor_without_sample_rate_is_reported() {
        let xml = edit(&cpl_xml(), "<r1:SampleRate>48000/1</r1:SampleRate>", "");
        for ed in ALL {
            let found = run(&xml, &[], true, ed);
            let h = hits(&found, &st2067_2::EssenceDescriptorSampleRateMissing);
            assert_eq!(h.len(), 1, "{found:#?}");
            assert_eq!(
                h[0].code,
                format!(
                    "ST2067-2:{}:6.8/EssenceDescriptorSampleRateMissing",
                    ed.label()
                )
            );
        }
    }

    #[test]
    fn audio_descriptors_of_the_cpl_are_compared_without_the_track_files() {
        let base = cpl_xml();
        // A second audio descriptor of 16 bits, and a second
        // MainAudioSequence that uses it.
        let (s, e) = span(
            &base,
            "<EssenceDescriptor",
            AUDIO_ED,
            "</EssenceDescriptor>",
        );
        let second = base[s..e].replace(AUDIO_ED, AUDIO_ED_2).replace(
            "<r1:QuantizationBits>24</r1:QuantizationBits>",
            "<r1:QuantizationBits>16</r1:QuantizationBits>",
        );
        let xml = format!("{}\n{second}{}", &base[..e], &base[e..]);
        let (s, e) = span(
            &xml,
            "<cc:MainAudioSequence",
            "f8e4ec0e-7b97-4208-a108-b4dac44e5863",
            "</cc:MainAudioSequence>",
        );
        let seq = xml[s..e]
            .replace(AUDIO_ED, AUDIO_ED_2)
            .replace(
                "f8e4ec0e-7b97-4208-a108-b4dac44e5863",
                "f8e4ec0e-7b97-4208-a108-b4dac44e5864",
            )
            .replace(
                "65e8bfca-739e-42b2-8fd5-907216cc481d",
                "65e8bfca-739e-42b2-8fd5-907216cc4810",
            );
        let xml = format!("{}\n{seq}{}", &xml[..e], &xml[e..]);
        for ed in ALL {
            let found = run(&xml, &[], false, ed);
            let h = hits(&found, &st2067_2::AudioEssenceNotHomogeneous);
            assert_eq!(h.len(), 1, "{found:#?}");
            assert_eq!(
                h[0].code,
                format!("ST2067-2:{}:6.2.1/AudioEssenceNotHomogeneous", ed.label())
            );
            // With an Audio Track File read, the files are compared instead.
            let found = run(&xml, &[], true, ed);
            assert!(hits(&found, &st2067_2::AudioEssenceNotHomogeneous).is_empty());
            let found = run(&base, &[], false, ed);
            assert!(hits(&found, &st2067_2::AudioEssenceNotHomogeneous).is_empty());
        }
    }

    /// The CPL with one more copy of the first AudioChannelLabelSubDescriptor
    /// of its audio EssenceDescriptor.
    fn with_duplicated_channel_label(xml: &str) -> String {
        let open = "<r0:AudioChannelLabelSubDescriptor>";
        let close = "</r0:AudioChannelLabelSubDescriptor>";
        let s = xml.find(open).unwrap();
        let e = s + xml[s..].find(close).unwrap() + close.len();
        let label = &xml[s..e];
        format!("{}{label}{}", &xml[..e], &xml[e..])
    }

    #[test]
    fn sub_descriptors_are_compared_in_both_directions() {
        let xml = cpl_xml();
        let audio = descriptor_of(&xml, AUDIO_ED);
        let doubled = with_duplicated_channel_label(&xml);
        assert_eq!(
            descriptor_of(&doubled, AUDIO_ED).subs().len(),
            audio.subs().len() + 1
        );
        for ed in ALL {
            let found = run(
                &doubled,
                &[(AUDIO_FILE, file(audio.clone(), None))],
                true,
                ed,
            );
            let h = hits(&found, &st2067_2::EssenceDescriptorDiffersFromTrackFile);
            assert_eq!(h.len(), 1, "{found:#?}");
            assert!(h[0]
                .detail
                .as_deref()
                .unwrap()
                .contains("AudioChannelLabelSubDescriptor"));
            // The file with the extra label against the CPL without it.
            let more = descriptor_of(&doubled, AUDIO_ED);
            let found = run(&xml, &[(AUDIO_FILE, file(more, None))], true, ed);
            assert_eq!(
                hits(&found, &st2067_2::EssenceDescriptorDiffersFromTrackFile).len(),
                1,
                "{found:#?}"
            );
        }
    }

    #[test]
    fn a_sub_descriptor_the_registers_do_not_name_is_not_compared() {
        let xml = edit(
            &cpl_xml(),
            "<r0:AudioChannelLabelSubDescriptor>",
            "<r0:NotARegisteredSubDescriptor></r0:NotARegisteredSubDescriptor>\n\
             <r0:AudioChannelLabelSubDescriptor>",
        );
        let audio = descriptor_of(&cpl_xml(), AUDIO_ED);
        for ed in ALL {
            let found = run(&xml, &[(AUDIO_FILE, file(audio.clone(), None))], true, ed);
            assert!(
                hits(&found, &st2067_2::EssenceDescriptorDiffersFromTrackFile).is_empty(),
                "{found:#?}"
            );
        }
    }

    #[test]
    fn rationals_are_compared_by_value() {
        let xml = cpl_xml();
        let mut image = descriptor_of(&xml, IMAGE_ED);
        for c in image.children.iter_mut() {
            if let Some((n, d)) = (c.name == "SampleRate" || c.name == "ImageAspectRatio")
                .then(|| crate::mxf::sadm_track_file::rational(&c.text))
                .flatten()
            {
                c.text = format!("{}/{}", n * 3, d * 3);
            }
        }
        let mut audio = descriptor_of(&xml, AUDIO_ED);
        for c in audio.children.iter_mut() {
            if c.name == "AudioSampleRate" || c.name == "SampleRate" {
                c.text = c.text.trim().trim_end_matches("/1").to_string();
            }
        }
        let files = [
            (IMAGE_FILE, file(image, None)),
            (AUDIO_FILE, file(audio, None)),
        ];
        for ed in ALL {
            let found = run(&xml, &files, true, ed);
            assert!(found.is_empty(), "{found:#?}");
        }
        assert_eq!(canon("16/9"), canon("1920/1080"));
        assert_eq!(canon("48000/1"), canon("48000"));
        assert_ne!(canon("16/9"), canon("4/3"));
    }

    /// A UL with a character of more than one byte where the version byte
    /// is: compared as text, not cut in the middle of the character.
    const BAD_UL: &str = "urn:smpte:ul:060e2b34.04010\u{e9}d.0d010301.020c0600";

    #[test]
    fn a_ul_with_a_multi_byte_character_is_compared_as_text() {
        assert_eq!(canon(BAD_UL), BAD_UL);
        assert_ne!(
            canon(BAD_UL),
            canon("urn:smpte:ul:060e2b34.0401010d.0d010301.020c0600")
        );
        let xml = std::fs::read_to_string(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../test-data/PHDR/CPL_3aa56098-7709-4673-9266-7f0c70ba10d8.xml"),
        )
        .unwrap();
        let bad = xml.replace("urn:smpte:ul:060e2b34.0401010d.0d010301.020c0600", BAD_UL);
        assert_ne!(bad, xml);
        let descriptors = cpl_descriptors(&xml).unwrap();
        let files: Vec<(&str, CoreFile)> = [
            (
                "23e9a145-f2da-4183-86b2-1c399db41afb",
                "6bc264f3-e206-4358-90c6-2bfd2227ec0b",
            ),
            (
                "a2a83e0a-a0ac-4785-8685-d868631f493a",
                "cd9ed338-f62b-47be-a2c1-2534f341c1b6",
            ),
        ]
        .into_iter()
        .map(|(id, ed)| (id, file(descriptors[ed].clone(), None)))
        .collect();
        for ed in ALL {
            // With the Track Files (§6.8) and without them (§6.2.1).
            let found = run(&bad, &files, true, ed);
            let h = hits(&found, &st2067_2::EssenceDescriptorDiffersFromTrackFile);
            assert!(!h.is_empty(), "{found:#?}");
            let _ = run(&bad, &[], false, ed);
        }
        // The fuzz entry, on the seed it has for this input.
        fuzz(&bad);
        let seed = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fuzz/seeds/parse_xml/crash-ul-multibyte-version-byte");
        fuzz(&std::fs::read_to_string(seed).unwrap());
    }

    /// The PHDR sample of `test-data`: its CPL describes its Track Files.
    #[test]
    fn the_phdr_sample_has_no_descriptor_difference() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-data/PHDR");
        if !dir
            .join("VIDEO_23e9a145-f2da-4183-86b2-1c399db41afb.mxf")
            .exists()
        {
            return; // the MXF files of test-data are not in the repository
        }
        let package =
            crate::package::Imferno::parse(crate::package::read_dir(&dir).unwrap()).expect("parse");
        let report = package.validate(&crate::package::ValidationOptions::default());
        let all: Vec<&ValidationIssue> = report
            .critical
            .iter()
            .chain(&report.errors)
            .chain(&report.warnings)
            .chain(&report.info)
            .collect();
        assert!(
            !all.iter()
                .any(|i| i.is(&st2067_2::EssenceDescriptorDiffersFromTrackFile)),
            "{all:#?}"
        );
    }
}
