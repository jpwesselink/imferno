//! Structural-metadata rules evaluated against the RegXML produced by
//! `mxf::metadata::parse_mxf_to_regxml`.
//!
//! ST 377-1:
//!
//! - **Annex B.8** — a Structural Component strongly referenced from a
//!   Timeline Track has Duration as a Best Effort property (distinguished
//!   value -1), and §4.4 Table 3 says Best Effort properties shall always
//!   be encoded. Leaving Duration out is therefore non-conformant. The
//!   ST 377-1 working group confirmed this reading and that the
//!   requirement is normative already:
//!   <https://github.com/SMPTE/ST377-1-full-revision/issues/18>.
//! - **Annex B.8** — if the Structural Component (the Sequence) is
//!   strongly referenced from a Static Track, the Duration "shall be
//!   omitted".
//! - **Annex B.27** — "DM Source Clips and DM Segments in a Static Track
//!   shall not have a Duration Property" (AAF names `DescriptiveClip`,
//!   `DescriptiveMarker`). Other components inside the Sequence of a Static
//!   Track are not constrained.
//! - **Annex B.9** — the Duration of a Sequence on a Timeline Track "shall
//!   equal the sum of the values of Duration of all Structural Components".
//!
//! ST 2067-2 (2016, 2020) on the Top-Level File Package (the Source Packages
//! the Material Package's Source Clips reference):
//!
//! - **§5.1.7** — the Origin of all its Tracks shall be zero.
//! - **§5.1.8** — its Structural Components shall not reference a Filler.
//!   Counted over the Structural Components item of its Sequences
//!   (`ComponentObjects`), not a Filler placed directly as a track segment.
//!
//! The same walk collects the Essence Container values of the Top-Level File
//! Packages' File Descriptors, which ST 377-1 §7.1 compares with the
//! partition pack batches (`mxf::essence`).
//!
//! In RegXML (AAF names) Duration is `ComponentLength`, Structural
//! Components hang off a track's `TrackSegment` and a Sequence's
//! `ComponentObjects`, and a File Descriptor's Essence Container is
//! `ContainerFormat`.

use std::path::Path;

use quick_xml::events::Event;

use crate::catalogue::st2067_2::{self, St2067_2Edition};
use crate::catalogue::st377_1::{self, St377_1Edition};
use crate::diagnostics::rule::Edition;
use crate::diagnostics::{Location, ValidationIssue};

/// Longest element text kept; the values read here are numbers and ULs.
const MAX_TEXT: usize = 256;

/// The elements whose text the walk reads.
const TEXT_ELEMENTS: &[&str] = &[
    "ComponentLength",
    "Origin",
    "TrackID",
    "PackageID",
    "SourcePackageID",
    "ContainerFormat",
    "OperationalPattern",
    "InstanceID",
];

#[derive(Default)]
struct Open {
    name: String,
    in_timeline_track: bool,
    in_static_track: bool,
    /// A Structural Component: the parent is a `TrackSegment` or
    /// `ComponentObjects`.
    is_component: bool,
    /// The parent is a `TrackSegment`: strongly referenced from the track.
    is_track_segment: bool,
    /// Text of this element (only for [`TEXT_ELEMENTS`]).
    text: String,
    /// The `ComponentLength` child.
    duration: Option<String>,
    /// Sum of the Durations of the components in `ComponentObjects`.
    component_sum: i128,
    /// A component has no Duration, -1 or a value that does not parse.
    component_unknown: bool,
    /// Track items: `TrackID` and `Origin` children.
    track_id: Option<String>,
    origin: Option<String>,
    /// File Descriptors: `ContainerFormat` and whether `Locators` is set.
    container: Option<String>,
    has_locators: bool,
    /// A set: its InstanceID child.
    instance: Option<String>,
}

impl Open {
    /// This set, for a location (see `Location::mxf_set`).
    fn set(&self) -> String {
        match &self.instance {
            Some(id) => format!("{}[InstanceID={id}]", self.name),
            None => self.name.clone(),
        }
    }
}

/// Facts about one Source Package.
#[derive(Debug, Default, Clone)]
struct SourcePackage {
    id: Option<String>,
    /// (TrackID, Origin, the track set) of the tracks with a non-zero
    /// Origin.
    nonzero_origins: Vec<(String, String, String)>,
    fillers: usize,
    /// The first Filler set.
    filler: Option<String>,
    /// ContainerFormat of the descriptors without Locators.
    containers: Vec<String>,
}

/// What the walk found in the header metadata.
#[derive(Debug, Default)]
pub struct Structure {
    /// Timeline-track components without Duration (element names, and the
    /// sets for a location).
    missing_duration: Vec<(String, String)>,
    /// Components strongly referenced from a Static Track with a Duration
    /// (element names and sets).
    static_duration: Vec<(String, String)>,
    /// DM Segments and DM Source Clips inside a Static Track's Sequence with
    /// a Duration (element names and sets).
    static_dm_duration: Vec<(String, String)>,
    /// Timeline-track Sequences whose Duration is not the sum: (Duration,
    /// sum, the Sequence set).
    sequence_mismatch: Vec<(i128, i128, String)>,
    source_packages: Vec<SourcePackage>,
    /// SourcePackageID values of the Material Package's Source Clips.
    referenced: Vec<String>,
    /// The Operational Pattern of the Preface.
    operational_pattern: Option<String>,
}

fn parse_duration(text: Option<&str>) -> Option<i128> {
    text?.trim().parse::<i128>().ok().filter(|d| *d != -1)
}

/// Walk the RegXML once. Linear in its size; unknown or malformed parts end
/// the walk early with what was collected.
pub fn analyse(regxml: &str) -> Structure {
    let mut out = Structure::default();
    let mut stack: Vec<Open> = Vec::new();
    let mut in_material = false;
    let mut package: Option<SourcePackage> = None;
    let mut reader = quick_xml::Reader::from_str(regxml);

    let open = |stack: &mut Vec<Open>, name: String| {
        let parent = stack.last();
        let (in_timeline_track, in_static_track) = match name.as_str() {
            "TimelineTrack" => (true, false),
            "StaticTrack" => (false, true),
            "EventTrack" => (false, false),
            _ => parent.map_or((false, false), |p| (p.in_timeline_track, p.in_static_track)),
        };
        let is_track_segment = parent.is_some_and(|p| p.name == "TrackSegment");
        let is_component = is_track_segment || parent.is_some_and(|p| p.name == "ComponentObjects");
        stack.push(Open {
            name,
            in_timeline_track,
            in_static_track,
            is_component,
            is_track_segment,
            ..Open::default()
        });
    };

    let close = |stack: &mut Vec<Open>,
                 out: &mut Structure,
                 in_material: &mut bool,
                 package: &mut Option<SourcePackage>| {
        let Some(el) = stack.pop() else { return };
        let depth = stack.len();
        match el.name.as_str() {
            "MaterialPackage" => *in_material = false,
            "SourcePackage" => {
                if let Some(p) = package.take() {
                    out.source_packages.push(p);
                }
            }
            "SourcePackageID" if *in_material => out.referenced.push(el.text.trim().to_string()),
            "OperationalPattern" if stack.last().is_some_and(|p| p.name == "Preface") => {
                out.operational_pattern = Some(el.text.trim().to_string());
            }
            // The PackageID item of the Source Package itself.
            "PackageID" if stack.last().is_some_and(|p| p.name == "SourcePackage") => {
                if let Some(p) = package.as_mut() {
                    p.id = Some(el.text.trim().to_string());
                }
            }
            _ => {}
        }
        if let Some(parent) = stack.last_mut() {
            match el.name.as_str() {
                "ComponentLength" => parent.duration = Some(el.text.clone()),
                "TrackID" => parent.track_id = Some(el.text.trim().to_string()),
                "Origin" => parent.origin = Some(el.text.trim().to_string()),
                "ContainerFormat" => parent.container = Some(el.text.trim().to_string()),
                "Locators" => parent.has_locators = true,
                "InstanceID" => parent.instance = Some(el.text.trim().to_ascii_lowercase()),
                _ => {}
            }
        }
        if el.name.ends_with("Track") {
            if let (Some(p), Some(origin)) = (package.as_mut(), &el.origin) {
                if origin.parse::<i128>().is_ok_and(|o| o != 0) {
                    p.nonzero_origins.push((
                        el.track_id.clone().unwrap_or_default(),
                        origin.clone(),
                        el.set(),
                    ));
                }
            }
        }
        if let (Some(p), Some(container)) = (package.as_mut(), &el.container) {
            if !el.has_locators && !container.is_empty() {
                p.containers.push(container.clone());
            }
        }
        if el.is_component {
            if el.in_timeline_track && el.duration.is_none() {
                out.missing_duration.push((el.name.clone(), el.set()));
            }
            if el.in_static_track && el.duration.is_some() {
                if el.is_track_segment {
                    out.static_duration.push((el.name.clone(), el.set()));
                } else if matches!(el.name.as_str(), "DescriptiveMarker" | "DescriptiveClip") {
                    out.static_dm_duration.push((el.name.clone(), el.set()));
                }
            }
            if el.name == "Filler" && !el.is_track_segment {
                if let Some(p) = package.as_mut() {
                    p.fillers += 1;
                    p.filler.get_or_insert_with(|| el.set());
                }
            }
            // A component of a Sequence: add its Duration to the Sequence.
            if stack.last().is_some_and(|p| p.name == "ComponentObjects") && depth >= 2 {
                let sequence = &mut stack[depth - 2];
                match parse_duration(el.duration.as_deref()) {
                    Some(d) => sequence.component_sum += d,
                    None => sequence.component_unknown = true,
                }
            }
        }
        if el.name == "Sequence" && el.in_timeline_track && !el.component_unknown {
            if let Some(d) = parse_duration(el.duration.as_deref()) {
                if d != el.component_sum {
                    out.sequence_mismatch.push((d, el.component_sum, el.set()));
                }
            }
        }
    };

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.local_name().into_inner().to_string();
                match name.as_str() {
                    "MaterialPackage" => in_material = true,
                    "SourcePackage" => package = Some(SourcePackage::default()),
                    _ => {}
                }
                open(&mut stack, name);
            }
            Ok(Event::Empty(e)) => {
                let name = e.local_name().into_inner().to_string();
                open(&mut stack, name);
                close(&mut stack, &mut out, &mut in_material, &mut package);
            }
            Ok(Event::Text(t)) => {
                if let Some(top) = stack.last_mut() {
                    if TEXT_ELEMENTS.contains(&top.name.as_str()) && top.text.len() < MAX_TEXT {
                        let text: &str = &t;
                        let room = MAX_TEXT - top.text.len();
                        top.text.extend(text.chars().take(room));
                    }
                }
            }
            Ok(Event::End(_)) => close(&mut stack, &mut out, &mut in_material, &mut package),
            Ok(Event::Eof) | Err(_) => break,
            Ok(_) => {}
        }
    }
    out
}

impl Structure {
    /// The Top-Level File Packages: the Source Packages whose PackageID a
    /// Source Clip of the Material Package references.
    fn top_level(&self) -> impl Iterator<Item = &SourcePackage> {
        self.source_packages.iter().filter(|p| {
            p.id.as_ref()
                .is_some_and(|id| self.referenced.iter().any(|r| r.eq_ignore_ascii_case(id)))
        })
    }

    /// The Essence Container values (ContainerFormat) of the File
    /// Descriptors without Locators in the Top-Level File Packages.
    pub fn top_level_containers(&self) -> Vec<String> {
        self.top_level()
            .flat_map(|p| p.containers.iter().cloned())
            .collect()
    }
}

/// `issue` about the header metadata set `set` (see `Location::mxf_set`).
fn on_file(issue: ValidationIssue, path: &Path, set: &str) -> ValidationIssue {
    issue.with_location(Location::mxf_set(path, set))
}

/// ST 377-1 Annex B.8, B.9 and B.27 on the Structural Components.
/// `st377_1` is the ST 377-1 edition of the track file.
pub fn check_structural_components(
    structure: &Structure,
    path: &Path,
    st377_1: St377_1Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    for (component, set) in &structure.missing_duration {
        issues.push(on_file(
            ValidationIssue::from_rule(
                &st377_1::StructuralComponentDurationMissing,
                st377_1,
                format!("A {component} of this MXF file has no Duration."),
            )
            .with_detail(format!(
                "{component} on a Timeline Track in MXF file at {} has no Duration; \
                 ST 377-1 Annex B.8 makes it a Best Effort property that shall be \
                 encoded (-1 when unknown)",
                path.display(),
            )),
            path,
            set,
        ));
    }
    for (component, set) in &structure.static_duration {
        issues.push(on_file(
            ValidationIssue::from_rule(
                &st377_1::StaticTrackComponentDuration,
                st377_1,
                format!("A {component} on a static track of this MXF file has a Duration."),
            )
            .with_suggestion("Leave out the Duration of the component on the Static Track.")
            .with_detail(format!(
                "{component} strongly referenced from a Static Track in MXF file at {} \
                 carries a Duration; ST 377-1 Annex B.8: if the Structural Component is \
                 strongly referenced from a Static Track, the Duration Property shall be omitted",
                path.display(),
            )),
            path,
            set,
        ));
    }
    for (component, set) in &structure.static_dm_duration {
        let kind = if component == "DescriptiveClip" {
            "DM Source Clip"
        } else {
            "DM Segment"
        };
        issues.push(on_file(
            ValidationIssue::from_rule(
                &st377_1::StaticTrackDmComponentDuration,
                st377_1,
                format!("A {kind} on a static track of this MXF file has a Duration."),
            )
            .with_suggestion(
                "Leave out the Duration of DM Segments and DM Source Clips on Static Tracks.",
            )
            .with_detail(format!(
                "{kind} ({component}) in a Static Track in MXF file at {} carries a Duration; \
                 ST 377-1 Annex B.27: DM Source Clips and DM Segments in a Static Track \
                 shall not have a Duration Property",
                path.display(),
            )),
            path,
            set,
        ));
    }
    for (duration, sum, set) in &structure.sequence_mismatch {
        issues.push(on_file(
            ValidationIssue::from_rule(
                &st377_1::SequenceDurationMismatch,
                st377_1,
                format!(
                    "A sequence of this MXF file lasts {duration} edit units, but its parts add up to {sum}."
                ),
            )
            .with_detail(format!(
                "Sequence on a Timeline Track in MXF file at {} has Duration {duration}; \
                 the Durations of its Structural Components sum to {sum} (ST 377-1 Annex B.9)",
                path.display(),
            )),
            path,
            set,
        ));
    }
    issues
}

/// ST 2067-2 §5.1.1 (through ST 2067-5 §5.2.1): the Operational Pattern of
/// the Preface is OP1a. The partition packs are checked by
/// `mxf::essence` (header) and `mxf::partitions` (the others).
pub fn check_preface_operational_pattern(
    structure: &Structure,
    path: &Path,
    spec_ed: St2067_2Edition,
) -> Option<ValidationIssue> {
    let op = structure.operational_pattern.as_deref()?;
    let ul = crate::mxf::audio_mca::parse_ul_bytes(op)?;
    if crate::mxf::essence::is_op1a(&ul) {
        return None;
    }
    Some(on_file(
        ValidationIssue::from_rule(
            &st2067_2::OperationalPatternNotOP1A,
            spec_ed,
            "The Preface of this MXF file does not name OP1a, which IMF requires.",
        )
        .with_detail(format!(
            "MXF file at {}: Preface Operational Pattern {op}; ST 2067-2 §5.1.1 (via ST 2067-5 \
             §5.2.1) requires OP1a",
            path.display(),
        )),
        path,
        "Preface",
    ))
}

/// ST 2067-2 §5.1.7 (Origin) and §5.1.8 (Filler) on the Top-Level File
/// Package. `spec_ed` is the ST 2067-2 edition of the track file; neither
/// rule is in 2013.
pub fn check_top_level_file_package(
    structure: &Structure,
    path: &Path,
    spec_ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let origin_rule = st2067_2::TopLevelFilePackageOriginNotZero.in_edition(spec_ed);
    let filler_rule = st2067_2::TopLevelFilePackageFiller.in_edition(spec_ed);
    for package in structure.top_level() {
        if origin_rule {
            for (track, origin, set) in &package.nonzero_origins {
                issues.push(on_file(
                    ValidationIssue::from_rule(
                        &st2067_2::TopLevelFilePackageOriginNotZero,
                        spec_ed,
                        format!(
                            "Track {track} of this MXF file's file package does not start at zero."
                        ),
                    )
                    .with_suggestion("Set the Origin of the file package's tracks to 0.")
                    .with_detail(format!(
                        "MXF {}: Track {track} of the Top-Level File Package has Origin {origin}; \
                         ST 2067-2:{} §5.1.7 requires the Origin of all its Tracks to be zero",
                        path.display(),
                        spec_ed.label(),
                    )),
                    path,
                    set,
                ));
            }
        }
        if filler_rule && package.fillers > 0 {
            issues.push(on_file(
                ValidationIssue::from_rule(
                    &st2067_2::TopLevelFilePackageFiller,
                    spec_ed,
                    "This MXF file's file package contains filler instead of essence.",
                )
                .with_detail(format!(
                    "MXF {}: the Top-Level File Package references {} Filler component(s); \
                     ST 2067-2:{} §5.1.8: its Structural Components shall not reference any Filler",
                    path.display(),
                    package.fillers,
                    spec_ed.label(),
                )),
                path,
                package.filler.as_deref().unwrap_or("Filler"),
            ));
        }
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(xml: &str) -> Vec<ValidationIssue> {
        check_structural_components(&analyse(xml), Path::new("t.mxf"), St377_1Edition::V2011)
    }

    fn codes(issues: &[ValidationIssue]) -> Vec<&str> {
        issues.iter().map(|i| i.code.as_str()).collect()
    }

    fn track(kind: &str, length: &str, clip: &str) -> String {
        format!(
            r#"<r:Preface xmlns:r="urn:x"><r:{kind}><r:TrackID>2</r:TrackID><r:TrackSegment>
<r:Sequence><r:ComponentDataDefinition>x</r:ComponentDataDefinition>{length}
<r:ComponentObjects>{clip}</r:ComponentObjects></r:Sequence></r:TrackSegment></r:{kind}></r:Preface>"#
        )
    }

    const LEN40: &str = "<r:ComponentLength>40</r:ComponentLength>";

    #[test]
    fn duration_present_passes() {
        let xml = track(
            "TimelineTrack",
            LEN40,
            "<r:SourceClip><r:ComponentLength>40</r:ComponentLength></r:SourceClip>",
        );
        assert!(check(&xml).is_empty());
    }

    #[test]
    fn distinguished_value_passes() {
        let xml = track(
            "TimelineTrack",
            LEN40,
            "<r:SourceClip><r:ComponentLength>-1</r:ComponentLength></r:SourceClip>",
        );
        assert!(check(&xml).is_empty());
    }

    #[test]
    fn missing_source_clip_duration_is_an_error() {
        let xml = track(
            "TimelineTrack",
            LEN40,
            "<r:SourceClip><r:StartPosition>0</r:StartPosition></r:SourceClip>",
        );
        let issues = check(&xml);
        assert_eq!(
            codes(&issues),
            ["ST377-1:2011:B.8/StructuralComponentDurationMissing"]
        );
        assert!(issues[0].full_text().contains("SourceClip"));
    }

    #[test]
    fn missing_sequence_duration_is_an_error() {
        let xml = track(
            "TimelineTrack",
            "",
            "<r:Timecode><r:ComponentLength>1</r:ComponentLength></r:Timecode>",
        );
        let issues = check(&xml);
        assert_eq!(issues.len(), 1, "{issues:#?}");
        assert!(issues[0].full_text().contains("Sequence"));
    }

    /// Annex B.9: the Sequence Duration is the sum of its components'.
    #[test]
    fn sequence_duration_not_the_sum_is_an_error() {
        let clips = "<r:SourceClip><r:ComponentLength>15</r:ComponentLength></r:SourceClip>\
                     <r:SourceClip><r:ComponentLength>24</r:ComponentLength></r:SourceClip>";
        let issues = check(&track("TimelineTrack", LEN40, clips));
        assert_eq!(
            codes(&issues),
            ["ST377-1:2011:B.9/SequenceDurationMismatch"]
        );
        assert!(issues[0].message.contains("40") && issues[0].message.contains("39"));

        let clips = "<r:SourceClip><r:ComponentLength>16</r:ComponentLength></r:SourceClip>\
                     <r:SourceClip><r:ComponentLength>24</r:ComponentLength></r:SourceClip>";
        assert!(check(&track("TimelineTrack", LEN40, clips)).is_empty());
    }

    /// An unknown (-1) Duration on the Sequence or a component: not checked.
    #[test]
    fn sequence_sum_skips_unknown_durations() {
        let clip = "<r:SourceClip><r:ComponentLength>-1</r:ComponentLength></r:SourceClip>";
        assert!(check(&track("TimelineTrack", LEN40, clip)).is_empty());
        let clip = "<r:SourceClip><r:ComponentLength>39</r:ComponentLength></r:SourceClip>";
        let unknown = "<r:ComponentLength>-1</r:ComponentLength>";
        assert!(check(&track("TimelineTrack", unknown, clip)).is_empty());
    }

    /// Annex B.8: the component strongly referenced from a Static Track
    /// (here the Sequence) carries no Duration.
    #[test]
    fn static_track_duration_is_an_error() {
        let issues = check(&track("StaticTrack", LEN40, "<r:DescriptiveMarker/>"));
        assert_eq!(
            codes(&issues),
            ["ST377-1:2011:B.8/StaticTrackComponentDuration"]
        );
        assert!(issues[0].full_text().contains("Sequence"));
        assert!(check(&track("StaticTrack", "", "<r:DescriptiveMarker/>")).is_empty());
    }

    /// Annex B.27: DM Segments (DescriptiveMarker) and DM Source Clips
    /// (DescriptiveClip) in a Static Track have no Duration. Other
    /// components inside the Sequence are not constrained.
    #[test]
    fn static_track_dm_duration_is_an_error() {
        for dm in ["DescriptiveMarker", "DescriptiveClip"] {
            let clip = format!("<r:{dm}>{LEN40}</r:{dm}>");
            let issues = check(&track("StaticTrack", "", &clip));
            assert_eq!(
                codes(&issues),
                ["ST377-1:2011:B.27/StaticTrackDmComponentDuration"],
                "{dm}"
            );
            assert!(issues[0].full_text().contains(dm));
            let issues = check(&track("StaticTrack", LEN40, &clip));
            assert_eq!(
                codes(&issues),
                [
                    "ST377-1:2011:B.8/StaticTrackComponentDuration",
                    "ST377-1:2011:B.27/StaticTrackDmComponentDuration"
                ]
            );
        }
        let clip = format!("<r:SourceClip>{LEN40}</r:SourceClip>");
        assert!(check(&track("StaticTrack", "", &clip)).is_empty());
    }

    #[test]
    fn event_tracks_are_not_checked() {
        let clip = "<r:DMSegment><r:EventStartPosition>0</r:EventStartPosition></r:DMSegment>";
        assert!(check(&track("EventTrack", LEN40, clip)).is_empty());
    }

    /// A Material Package referencing a Source Package with the given tracks
    /// and descriptor.
    fn packages(file_tracks: &str, descriptor: &str) -> String {
        format!(
            r#"<r:Preface xmlns:r="urn:x"><r:ContentStorageObject><r:ContentStorage><r:Packages>
<r:MaterialPackage><r:PackageID>urn:m</r:PackageID><r:PackageTracks><r:TimelineTrack><r:TrackID>2</r:TrackID>
<r:TrackSegment><r:Sequence><r:ComponentLength>10</r:ComponentLength><r:ComponentObjects>
<r:SourceClip><r:ComponentLength>10</r:ComponentLength><r:SourcePackageID>urn:f</r:SourcePackageID></r:SourceClip>
</r:ComponentObjects></r:Sequence></r:TrackSegment><r:Origin>0</r:Origin></r:TimelineTrack></r:PackageTracks></r:MaterialPackage>
<r:SourcePackage><r:PackageID>urn:f</r:PackageID><r:PackageTracks>{file_tracks}</r:PackageTracks>
<r:EssenceDescription>{descriptor}</r:EssenceDescription></r:SourcePackage>
<r:SourcePackage><r:PackageID>urn:lower</r:PackageID><r:PackageTracks>
<r:TimelineTrack><r:TrackID>9</r:TrackID><r:Origin>5</r:Origin></r:TimelineTrack></r:PackageTracks>
<r:EssenceDescription><r:TapeDescriptor><r:ContainerFormat>urn:tape</r:ContainerFormat></r:TapeDescriptor></r:EssenceDescription></r:SourcePackage>
</r:Packages></r:ContentStorage></r:ContentStorageObject></r:Preface>"#
        )
    }

    fn file_track(origin: &str, clip: &str) -> String {
        format!(
            "<r:TimelineTrack><r:TrackID>2</r:TrackID><r:TrackSegment><r:Sequence>\
             <r:ComponentLength>10</r:ComponentLength><r:ComponentObjects>{clip}</r:ComponentObjects>\
             </r:Sequence></r:TrackSegment><r:Origin>{origin}</r:Origin></r:TimelineTrack>"
        )
    }

    const CLIP: &str = "<r:SourceClip><r:ComponentLength>10</r:ComponentLength></r:SourceClip>";
    const FILLER: &str = "<r:Filler><r:ComponentLength>10</r:ComponentLength></r:Filler>";
    const DESC: &str =
        "<r:RGBADescriptor><r:ContainerFormat>urn:a</r:ContainerFormat></r:RGBADescriptor>";

    /// ST 2067-2 §5.1.1 (through ST 2067-5 §5.2.1): the Preface names
    /// OP1a. All editions.
    #[test]
    fn the_preface_operational_pattern_is_op1a() {
        let preface = |op: &str| {
            analyse(&format!(
                "<r:Preface><r:OperationalPattern>{op}</r:OperationalPattern></r:Preface>"
            ))
        };
        let op1a = preface("urn:smpte:ul:060e2b34.04010101.0d010201.01010100");
        assert!(check_preface_operational_pattern(
            &op1a,
            Path::new("t.mxf"),
            St2067_2Edition::V2020
        )
        .is_none());
        // OP1b (ganged packages).
        let op1b = preface("urn:smpte:ul:060e2b34.04010101.0d010201.01020100");
        for (ed, code) in [
            (
                St2067_2Edition::V2013,
                "ST2067-2:2013:5.1.1/OperationalPatternNotOP1A",
            ),
            (
                St2067_2Edition::V2016,
                "ST2067-2:2016:5.1.1/OperationalPatternNotOP1A",
            ),
            (
                St2067_2Edition::V2020,
                "ST2067-2:2020:5.1.1/OperationalPatternNotOP1A",
            ),
        ] {
            let issue = check_preface_operational_pattern(&op1b, Path::new("t.mxf"), ed);
            assert_eq!(issue.map(|i| i.code), Some(code.to_string()));
        }
    }

    fn top_codes(xml: &str, ed: St2067_2Edition) -> Vec<String> {
        check_top_level_file_package(&analyse(xml), Path::new("t.mxf"), ed)
            .into_iter()
            .map(|i| i.code)
            .collect()
    }

    /// ST 2067-2 §5.1.7: only the Top-Level File Package counts (the lower
    /// level package's Origin 5 is not reported), and not under 2013.
    #[test]
    fn top_level_origin_not_zero() {
        let ok = packages(&file_track("0", CLIP), DESC);
        assert!(top_codes(&ok, St2067_2Edition::V2016).is_empty());
        let bad = packages(&file_track("3", CLIP), DESC);
        assert_eq!(
            top_codes(&bad, St2067_2Edition::V2016),
            ["ST2067-2:2016:5.1.7/TopLevelFilePackageOriginNotZero"]
        );
        assert_eq!(
            top_codes(&bad, St2067_2Edition::V2020),
            ["ST2067-2:2020:5.1.7/TopLevelFilePackageOriginNotZero"]
        );
        assert!(top_codes(&bad, St2067_2Edition::V2013).is_empty());
    }

    /// ST 2067-2 §5.1.8: a Filler in the Top-Level File Package.
    #[test]
    fn top_level_filler() {
        let bad = packages(&file_track("0", FILLER), DESC);
        assert_eq!(
            top_codes(&bad, St2067_2Edition::V2020),
            ["ST2067-2:2020:5.1.8/TopLevelFilePackageFiller"]
        );
        assert!(top_codes(&bad, St2067_2Edition::V2013).is_empty());
    }

    /// §5.1.8 is about the Structural Components item (of a Sequence): a
    /// Filler placed directly as a track's segment is not counted.
    #[test]
    fn top_level_filler_outside_a_sequence_is_not_counted() {
        let direct = "<r:TimelineTrack><r:TrackID>3</r:TrackID><r:TrackSegment>\
                      <r:Filler><r:ComponentLength>10</r:ComponentLength></r:Filler>\
                      </r:TrackSegment><r:Origin>0</r:Origin></r:TimelineTrack>";
        let xml = packages(&format!("{}{direct}", file_track("0", CLIP)), DESC);
        assert!(top_codes(&xml, St2067_2Edition::V2020).is_empty());
    }

    /// The containers of the Top-Level File Package's descriptors without
    /// Locators; the lower-level package's are not included.
    #[test]
    fn top_level_containers() {
        let xml = packages(&file_track("0", CLIP), DESC);
        assert_eq!(analyse(&xml).top_level_containers(), ["urn:a"]);
        let external = "<r:RGBADescriptor><r:ContainerFormat>urn:a</r:ContainerFormat>\
                        <r:Locators><r:NetworkLocator/></r:Locators></r:RGBADescriptor>";
        let xml = packages(&file_track("0", CLIP), external);
        assert!(analyse(&xml).top_level_containers().is_empty());
    }

    /// Arbitrary and truncated input never panics.
    #[test]
    fn walk_is_total() {
        let xml = packages(&file_track("3", FILLER), DESC);
        for end in 0..xml.len() {
            if xml.is_char_boundary(end) {
                let s = analyse(&xml[..end]);
                let _ = check_structural_components(&s, Path::new("t"), St377_1Edition::V2019);
                let _ = check_top_level_file_package(&s, Path::new("t"), St2067_2Edition::V2020);
            }
        }
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        for _ in 0..200 {
            let bytes: Vec<u8> = (0..256)
                .map(|_| {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    b"<>/r:ComponentLength-19 Sequence"[(seed % 32) as usize]
                })
                .collect();
            let _ = analyse(&String::from_utf8_lossy(&bytes));
        }
    }

    /// The vendored corpus MXFs encode Duration everywhere.
    #[test]
    fn corpus_timed_text_mxf_passes() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-data/MERIDIAN_161006");
        let Some(path) = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.to_string_lossy().ends_with("161006_00_tt.mxf"))
        else {
            return;
        };
        let xml = crate::mxf::metadata::parse_mxf_to_regxml_with_partition_fallback(
            &path,
            regxml::RootMode::Preface,
        )
        .expect("RegXML");
        assert!(xml.contains("ComponentLength"));
        let structure = analyse(&xml);
        assert!(check_structural_components(&structure, &path, St377_1Edition::V2011).is_empty());
        assert!(check_top_level_file_package(&structure, &path, St2067_2Edition::V2016).is_empty());
        assert_eq!(structure.top_level_containers().len(), 1);
    }

    /// The Atmos track file's two Static Tracks each carry a Sequence with a
    /// Duration (B.8) holding a DM Segment with a Duration (B.27).
    #[test]
    fn corpus_atmos_static_tracks() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-data/IAB/CompleteIMP/meridian_2398_Atmos_20190603_first10s.mxf");
        if !path.exists() {
            assert!(
                std::env::var_os("CI").is_none(),
                "fixture {} is missing in CI",
                path.display()
            );
            return;
        }
        let xml = crate::mxf::metadata::parse_mxf_to_regxml_with_partition_fallback(
            &path,
            regxml::RootMode::Preface,
        )
        .expect("RegXML");
        let issues = check_structural_components(&analyse(&xml), &path, St377_1Edition::V2011);
        assert_eq!(
            codes(&issues),
            [
                "ST377-1:2011:B.8/StaticTrackComponentDuration",
                "ST377-1:2011:B.8/StaticTrackComponentDuration",
                "ST377-1:2011:B.27/StaticTrackDmComponentDuration",
                "ST377-1:2011:B.27/StaticTrackDmComponentDuration",
            ]
        );
    }
}
