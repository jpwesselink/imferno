//! ST 382 on the Wave PCM Audio Track Files of a package, beyond what ST
//! 2067-2 §5.3 checks of it (see [`crate::catalogue::st382`]):
//!
//! - one sound track of the top-level File Package per audio stream (§6);
//! - the Essence Element Numbers of the sound elements (§6.5.4);
//! - a clip-wrapped element holds all the audio of its track (§6.5.6);
//! - Sample Rate is the Audio Sampling Rate in an audio-only file (§7.2).
//!
//! The Sample Rate of the Track File's own descriptor is also compared
//! here under ST 2067-2:2020, whose Table 4 makes it a "shall"
//! (SampleRateNotAudioSampleRate); the ST 382 warning is then not given
//! for the same value.
//!
//! Native-only, like the other `mxf::*` modules.

use std::path::Path;

use crate::catalogue::st2067_2::{self, St2067_2Edition};
use crate::catalogue::st382::{self, St382Edition};
use crate::diagnostics::{Location, ValidationIssue};
use crate::mxf::audio_mca::{is_adm_audio, parse_ul_bytes};
use crate::mxf::partitions::EssenceKlv;
use crate::mxf::sadm_track_file::{rational, read_header, top_file_package};

/// The ST 382 edition ST 2067-2 `ed` cites: 2007 with Amendments 1:2012
/// and 2:2013 for 2013, 2007 for 2016 and 2020. No IMF edition cites ST
/// 382:2023.
pub fn st382_edition(ed: St2067_2Edition) -> St382Edition {
    match ed {
        St2067_2Edition::V2013 => St382Edition::V2007Am1Am2,
        St2067_2Edition::V2016 | St2067_2Edition::V2020 => St382Edition::V2007,
    }
}

/// The ST 2067-2 and ST 382 editions an audio Track File whose header
/// metadata is `regxml` is checked against, in a package of ST 2067-2
/// edition `ed`. An ADM Audio Track File complies with ST 2067-2:2020
/// §5.3.2 to §5.3.5 whatever the package's edition (ST 2067-204 §5.1),
/// and those clauses cite ST 382:2007; ST 2067-204 names ST 382 only in
/// its informative Bibliography.
pub fn editions(regxml: &str, ed: St2067_2Edition) -> (St2067_2Edition, St382Edition) {
    let ed = if is_adm_audio(regxml) {
        St2067_2Edition::V2020
    } else {
        ed
    };
    (ed, st382_edition(ed))
}

/// The ST 382 rules, and ST 2067-2:2020 Table 4 on Sample Rate, on the
/// Wave PCM Audio Track File at `path`, whose header metadata is `regxml`
/// and whose essence KLV items are `klvs`, in a package of ST 2067-2
/// edition `ed` (see [`editions`]).
pub fn check_wave_track_file(
    regxml: &str,
    klvs: &[EssenceKlv],
    path: &Path,
    ed: St2067_2Edition,
) -> Vec<ValidationIssue> {
    let (imf, st382) = editions(regxml, ed);
    check(regxml, klvs, path, imf, st382)
}

/// Whether `k` is the key of a Generic Container element (ST 379-1).
fn generic_container(k: &[u8; 16]) -> bool {
    k[..5] == [0x06, 0x0e, 0x2b, 0x34, 0x01] && k[8..12] == [0x0d, 0x01, 0x03, 0x01]
}

/// Whether `k` is the key of a sound element (item type 06h or 16h).
fn sound(k: &[u8; 16]) -> bool {
    generic_container(k) && k[12] & 0x0f == 0x06
}

/// Where the KLV item `k` starts.
fn at(k: &EssenceKlv) -> u64 {
    k.value_at.saturating_sub(k.kl)
}

/// One Essence Element Number of the sound elements: the number, where
/// its first element is, and how many elements carry it.
struct Number {
    number: u8,
    at: u64,
    count: u64,
}

/// At most five places, then "and N more".
fn places(all: &[String]) -> String {
    let mut out: Vec<String> = all.iter().take(5).cloned().collect();
    if all.len() > 5 {
        out.push(format!("and {} more", all.len() - 5));
    }
    out.join(", ")
}

/// The ST 382 rules (edition `ed`) and ST 2067-2 (edition `imf`) Table 4
/// on Sample Rate, on the header metadata `regxml` and the essence KLV
/// items `klvs` of a Wave PCM Audio Track File.
pub(crate) fn check(
    regxml: &str,
    klvs: &[EssenceKlv],
    path: &Path,
    imf: St2067_2Edition,
    ed: St382Edition,
) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let file = path.display();
    // The Generic Container elements, an encrypted triplet by the key of
    // its plaintext element.
    let elements: Vec<(&EssenceKlv, [u8; 16])> = klvs
        .iter()
        .filter_map(|k| {
            let key = k.source_key.unwrap_or(k.key);
            generic_container(&key).then_some((k, key))
        })
        .collect();
    let sounds: Vec<&(&EssenceKlv, [u8; 16])> = elements.iter().filter(|(_, k)| sound(k)).collect();

    // §6.5.4: numbers from 00h to 7Fh, the same throughout the container.
    let mut numbers: Vec<Number> = Vec::new();
    let mut count = 0u8;
    for (k, key) in &sounds {
        count = count.max(key[13]);
        match numbers.iter_mut().find(|n| n.number == key[15]) {
            Some(n) => n.count += 1,
            None => numbers.push(Number {
                number: key[15],
                at: at(k),
                count: 1,
            }),
        }
    }
    let high: Vec<&Number> = numbers.iter().filter(|n| n.number > 0x7f).collect();
    if let Some(first) = high.first() {
        let elements: u64 = high.iter().map(|n| n.count).sum();
        let named: Vec<String> = high
            .iter()
            .map(|n| format!("{:02X}h at byte {}", n.number, n.at))
            .collect();
        out.push(
            ValidationIssue::from_rule(
                &st382::WaveElementNumber,
                ed,
                format!(
                    "A sound element key has an element number above 7Fh ({:02X}h).",
                    first.number
                ),
            )
            .with_detail(format!(
                "MXF {file}: {elements} sound element(s) have an Essence Element Number (key byte \
                 16) above 7Fh: {}",
                places(&named)
            ))
            .with_location(Location::at_offset(path, first.at)),
        );
    }
    let allowed = usize::from(count).max(1);
    if numbers.len() > allowed {
        let extra = &numbers[allowed..];
        let named: Vec<String> = extra
            .iter()
            .map(|n| format!("{:02X}h at byte {}", n.number, n.at))
            .collect();
        out.push(
            ValidationIssue::from_rule(
                &st382::WaveElementNumber,
                ed,
                format!(
                    "The sound element keys change their element number ({} numbers for {allowed}).",
                    numbers.len()
                ),
            )
            .with_detail(format!(
                "MXF {file}: the sound elements carry {} different Essence Element Numbers (key \
                 byte 16), while their Essence Element Count (byte 14) is {count}; a number stays \
                 the same throughout the container. Past the first {allowed}: {}",
                numbers.len(),
                places(&named)
            ))
            .with_location(Location::at_offset(path, extra[0].at)),
        );
    }

    // §6: one sound track of the top-level File Package per stream.
    let package = top_file_package(regxml);
    if let (Some(p), false) = (&package, sounds.is_empty()) {
        let tracks: Vec<String> = p
            .child("PackageTracks")
            .map(|t| {
                t.children
                    .iter()
                    .filter(|t| t.name == "TimelineTrack")
                    .filter(|t| {
                        t.child("TrackSegment")
                            .and_then(|s| s.children.first())
                            .and_then(|s| s.value("ComponentDataDefinition"))
                            .and_then(parse_ul_bytes)
                            .is_some_and(|ul| ul[8..13] == [0x01, 0x03, 0x02, 0x02, 0x02])
                    })
                    .map(|t| t.value("TrackID").unwrap_or("?").to_string())
                    .collect()
            })
            .unwrap_or_default();
        if tracks.len() != numbers.len() {
            out.push(
                ValidationIssue::from_rule(
                    &st382::SoundTrackPerStream,
                    ed,
                    format!(
                        "The File Package has {} sound track(s) for {} audio stream(s).",
                        tracks.len(),
                        numbers.len()
                    ),
                )
                .with_detail(format!(
                    "MXF {file}: the top-level File Package has {} Timeline Track(s) with the \
                     Sound data definition{}; the essence holds {} stream(s) of sound elements \
                     (by Essence Element Number). It has one track per stream.",
                    tracks.len(),
                    if tracks.is_empty() {
                        String::new()
                    } else {
                        format!(" (TrackID {})", places(&tracks))
                    },
                    numbers.len()
                ))
                .with_location(Location::mxf_set(path, p.set())),
            );
        }
    }

    let header = read_header(regxml);
    let descriptor = header.as_ref().map(|h| &h.descriptor);
    let audio_rate = descriptor
        .and_then(|d| d.value("AudioSampleRate"))
        .and_then(rational)
        .filter(|r| r.0 > 0);

    // ST 2067-2:2020 Table 4: Sample Rate is the Audio Sampling Rate (a
    // "shall", on any Audio Track File). Otherwise ST 382 §7.2: in an
    // audio-only file, Sample Rate is the Audio Sampling Rate (a
    // "should"); not given as well when Table 4 reports the same value.
    let audio_only = !elements.is_empty() && elements.iter().all(|(_, k)| sound(k));
    let mismatch = descriptor.zip(audio_rate).and_then(|(d, asr)| {
        let sr = d.value("SampleRate").and_then(rational)?;
        (u128::from(sr.0) * u128::from(asr.1) != u128::from(asr.0) * u128::from(sr.1))
            .then_some((d, sr, asr))
    });
    if let Some((d, sr, asr)) = mismatch {
        if st2067_2::SampleRateNotAudioSampleRate.in_edition(imf) {
            out.push(
                ValidationIssue::from_rule(
                    &st2067_2::SampleRateNotAudioSampleRate,
                    imf,
                    "The audio descriptor of this track file gives two different sample rates.",
                )
                .with_detail(format!(
                    "MXF {file}: the {} gives SampleRate {}/{} and AudioSampleRate {}/{}; ST \
                     2067-2:2020 Table 4 has Sample Rate be the same as the Audio Sampling Rate.",
                    d.name, sr.0, sr.1, asr.0, asr.1
                ))
                .with_location(Location::mxf_set(path, d.set())),
            );
        } else if audio_only {
            out.push(
                ValidationIssue::from_rule(
                    &st382::SampleRateNotAudioSamplingRate,
                    ed,
                    format!(
                        "The audio descriptor's Sample Rate {}/{} is not its Audio Sample \
                         Rate {}/{}.",
                        sr.0, sr.1, asr.0, asr.1
                    ),
                )
                .with_detail(format!(
                    "MXF {file}: the {} of this audio-only Track File gives SampleRate \
                     {}/{} and AudioSampleRate {}/{}; in an audio-only file Sample Rate is \
                     set to the Audio Sampling Rate.",
                    d.name, sr.0, sr.1, asr.0, asr.1
                ))
                .with_location(Location::mxf_set(path, d.set())),
            );
        }
    }

    // §6.5.6: the one Wave Clip-Wrapped element holds all of the track's
    // audio.
    let clips: Vec<&EssenceKlv> = klvs
        .iter()
        .filter(|k| k.source_key.is_none() && sound(&k.key) && k.key[14] == 0x02)
        .collect();
    if let ([clip], Some(h), Some(asr), Some(d)) = (&clips[..], &header, audio_rate, descriptor) {
        let item = |name: &str| d.value(name).and_then(|v| v.parse::<u64>().ok());
        let block = match (item("ChannelCount"), item("QuantizationBits")) {
            (Some(c), Some(q)) => c.checked_mul(q.div_ceil(8)),
            _ => item("BlockAlign"),
        }
        .filter(|b| *b > 0);
        let rate = h
            .edit_rate
            .as_deref()
            .and_then(rational)
            .filter(|r| r.0 > 0);
        if let (Some(block), Some(rate), Some(duration)) = (block, rate, h.duration) {
            let frames = u128::from(clip.len / block);
            // Duration edit units at `rate`, in sample frames at `asr`.
            let needed = u128::from(duration) * u128::from(asr.0) * u128::from(rate.1)
                / (u128::from(asr.1) * u128::from(rate.0));
            if frames < needed {
                out.push(
                    ValidationIssue::from_rule(
                        &st382::WaveClipShorterThanTrack,
                        ed,
                        format!(
                            "The audio element holds {frames} sample frames; its track asks for \
                             {needed}."
                        ),
                    )
                    .with_detail(format!(
                        "MXF {file}: the Wave Clip-Wrapped element at byte {} holds {} bytes, \
                         {frames} sample frames of {block} bytes. The File Package's essence \
                         track has Duration {duration} at Edit Rate {}/{}, which is {needed} \
                         sample frames at the Audio Sample Rate {}/{}. A clip-wrapped element \
                         holds the complete audio.",
                        at(clip),
                        clip.len,
                        rate.0,
                        rate.1,
                        asr.0,
                        asr.1
                    ))
                    .with_location(Location::at_offset(path, at(clip))),
                );
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOUND: &str = "urn:smpte:ul:060e2b34.04010101.01030202.02000000";

    /// The header metadata of a Wave audio Track File: one File Package
    /// with `tracks` sound tracks (EditRate 24/1, Duration 24) and a
    /// descriptor with SampleRate `sample_rate`, 48 kHz, 2 channels of 24
    /// bits.
    fn header(tracks: usize, sample_rate: &str) -> String {
        let track = |id: usize| {
            format!(
                "<r1:TimelineTrack><r2:TrackID>{id}</r2:TrackID><r2:EditRate>24/1</r2:EditRate>\
                 <r2:TrackSegment><r1:Sequence><r2:ComponentDataDefinition>{SOUND}\
                 </r2:ComponentDataDefinition><r2:ComponentLength>24</r2:ComponentLength>\
                 </r1:Sequence></r2:TrackSegment></r1:TimelineTrack>"
            )
        };
        format!(
            "<r1:Preface><r1:SourcePackage><r2:PackageTracks>{}</r2:PackageTracks>\
             <r2:EssenceDescription><r1:WAVEPCMDescriptor>\
             <r2:SampleRate>{sample_rate}</r2:SampleRate>\
             <r2:AudioSampleRate>48000/1</r2:AudioSampleRate>\
             <r2:ChannelCount>2</r2:ChannelCount><r2:QuantizationBits>24</r2:QuantizationBits>\
             </r1:WAVEPCMDescriptor></r2:EssenceDescription></r1:SourcePackage></r1:Preface>",
            (2..2 + tracks).map(track).collect::<String>()
        )
    }

    /// A Wave Clip-Wrapped element of `len` bytes with Essence Element
    /// Count `count` and number `number`, at `at`.
    fn clip(at: u64, count: u8, number: u8, len: u64) -> EssenceKlv {
        EssenceKlv {
            partition: 0,
            key: [
                0x06, 0x0e, 0x2b, 0x34, 0x01, 0x02, 0x01, 0x01, 0x0d, 0x01, 0x03, 0x01, 0x16,
                count, 0x02, number,
            ],
            value_at: at + 24,
            kl: 24,
            len,
            source_key: None,
        }
    }

    /// One second of 48 kHz stereo 24-bit audio: the 24 edit units at 24/1.
    const SECOND: u64 = 48_000 * 6;

    /// Checked against `ed` in a package of the ST 2067-2 edition that
    /// cites it before 2020: 2013 for 2007-Am1-Am2, 2016 for 2007.
    fn run(xml: &str, klvs: &[EssenceKlv], ed: St382Edition) -> Vec<ValidationIssue> {
        let imf = match ed {
            St382Edition::V2007Am1Am2 => St2067_2Edition::V2013,
            _ => St2067_2Edition::V2016,
        };
        check(xml, klvs, Path::new("/a.mxf"), imf, ed)
    }

    fn codes(xml: &str, klvs: &[EssenceKlv], ed: St382Edition) -> Vec<String> {
        run(xml, klvs, ed).into_iter().map(|i| i.code).collect()
    }

    #[test]
    fn a_conforming_wave_track_file_passes() {
        for ed in [St382Edition::V2007, St382Edition::V2007Am1Am2] {
            assert!(codes(&header(1, "48000/1"), &[clip(0, 1, 1, SECOND)], ed).is_empty());
        }
        assert_eq!(
            st382_edition(St2067_2Edition::V2013),
            St382Edition::V2007Am1Am2
        );
        assert_eq!(st382_edition(St2067_2Edition::V2020), St382Edition::V2007);
    }

    /// §6: one sound track per wave audio stream.
    #[test]
    fn st382_one_sound_track_per_stream() {
        assert_eq!(
            codes(
                &header(2, "48000/1"),
                &[clip(0, 1, 1, SECOND)],
                St382Edition::V2007
            ),
            ["ST382:2007:6/SoundTrackPerStream"]
        );
        assert_eq!(
            codes(
                &header(0, "48000/1"),
                &[clip(0, 1, 1, SECOND)],
                St382Edition::V2007Am1Am2
            ),
            ["ST382:2007-Am1-Am2:6/SoundTrackPerStream"]
        );
        // No sound element read: not compared.
        assert!(codes(&header(2, "48000/1"), &[], St382Edition::V2007).is_empty());
    }

    /// §6.5.4: element numbers up to 7Fh, the same throughout.
    #[test]
    fn st382_sound_element_numbers() {
        assert_eq!(
            codes(
                &header(1, "48000/1"),
                &[clip(0, 1, 0x81, SECOND)],
                St382Edition::V2007
            ),
            ["ST382:2007:6.5.4/WaveElementNumber"]
        );
        // Two numbers for one element per item: and so two streams for one
        // track. (Two clip-wrapped elements are not compared with the
        // track's duration.)
        let two = [clip(0, 1, 1, SECOND / 2), clip(SECOND, 1, 2, SECOND / 2)];
        let found = run(&header(1, "48000/1"), &two, St382Edition::V2007);
        let found_codes: Vec<&str> = found.iter().map(|i| i.code.as_str()).collect();
        assert_eq!(
            found_codes,
            [
                "ST382:2007:6.5.4/WaveElementNumber",
                "ST382:2007:6/SoundTrackPerStream"
            ]
        );
        assert!(found[0].message.len() < 140);
        // Two elements per item may carry two numbers.
        let pair = [clip(0, 2, 1, SECOND), clip(SECOND, 2, 2, SECOND)];
        assert!(!codes(&header(2, "48000/1"), &pair, St382Edition::V2007)
            .iter()
            .any(|c| c.ends_with("/WaveElementNumber")));
        // At most five places named.
        let many: Vec<EssenceKlv> = (1..=8).map(|n| clip(u64::from(n) * 100, 1, n, 6)).collect();
        let found = run(&header(8, "48000/1"), &many, St382Edition::V2007);
        assert!(found[0].full_text().contains("and 2 more"), "{found:#?}");
    }

    /// §6.5.6 (warning): the clip holds the track's audio.
    #[test]
    fn st382_clip_holds_the_track() {
        let found = run(
            &header(1, "48000/1"),
            &[clip(0, 1, 1, SECOND - 6)],
            St382Edition::V2007,
        );
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0].code, "ST382:2007:6.5.6/WaveClipShorterThanTrack");
        assert_eq!(found[0].severity, crate::diagnostics::Severity::Warning);
        // A longer element is not reported.
        assert!(codes(
            &header(1, "48000/1"),
            &[clip(0, 1, 1, SECOND + 6)],
            St382Edition::V2007
        )
        .is_empty());
    }

    /// A real Wave audio Track File: its header and element are read, and
    /// nothing is reported.
    #[test]
    fn real_wave_audio_passes() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-data/MERIDIAN_161006");
        let Some(path) = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.to_string_lossy().ends_with("161006_ENG-51_00.mxf"))
        else {
            // Corpus MXFs come from scripts/fetch-test-data.sh.
            assert!(
                std::env::var_os("CI").is_none(),
                "the 5.1 audio MXF of {} is missing in CI",
                dir.display()
            );
            return;
        };
        let xml = crate::mxf::metadata::parse_mxf_to_regxml(
            &path,
            regxml::MxfFragmentOptions {
                partition: regxml::PartitionTarget::Header,
                ..Default::default()
            },
        )
        .expect("MXF to RegXML");
        let h = read_header(&xml).expect("a top-level File Package");
        assert!(h.duration.is_some() && h.edit_rate.is_some());
        assert!(h.descriptor.value("SampleRate").is_some());
        let mut r = std::fs::File::open(&path).unwrap();
        let klvs = crate::mxf::partitions::essence_klvs(&mut r).expect("essence read");
        assert!(klvs.iter().any(|k| sound(&k.key)));
        for ed in [St2067_2Edition::V2016, St2067_2Edition::V2020] {
            let found = check_wave_track_file(&xml, &klvs, &path, ed);
            assert!(found.is_empty(), "{found:#?}");
        }
    }

    /// §7.2 (should, warning): Sample Rate is the Audio Sampling Rate.
    #[test]
    fn st382_sample_rate_is_the_audio_sampling_rate() {
        let found = run(
            &header(1, "24/1"),
            &[clip(0, 1, 1, SECOND)],
            St382Edition::V2007Am1Am2,
        );
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(
            found[0].code,
            "ST382:2007-Am1-Am2:7.2/SampleRateNotAudioSamplingRate"
        );
        assert_eq!(found[0].severity, crate::diagnostics::Severity::Warning);
        // The same rate written otherwise.
        assert!(codes(
            &header(1, "96000/2"),
            &[clip(0, 1, 1, SECOND)],
            St382Edition::V2007
        )
        .is_empty());
        // Not audio-only: a picture element too.
        let mut picture = clip(SECOND + 100, 1, 1, 10);
        picture.key[12] = 0x15;
        picture.key[14] = 0x08;
        assert!(!codes(
            &header(1, "24/1"),
            &[clip(0, 1, 1, SECOND), picture],
            St382Edition::V2007
        )
        .iter()
        .any(|c| c.ends_with("/SampleRateNotAudioSamplingRate")));
    }

    /// ST 2067-2:2020 Table 4 ("shall"): the Track File's own descriptor
    /// gives the Audio Sampling Rate as Sample Rate. Reported as the ST
    /// 2067-2 error, without the ST 382 §7.2 warning for the same value.
    #[test]
    fn st2067_2_2020_sample_rate_on_the_track_file() {
        let path = Path::new("/a.mxf");
        let xml = header(1, "24/1");
        let klvs = [clip(0, 1, 1, SECOND)];
        let found = check_wave_track_file(&xml, &klvs, path, St2067_2Edition::V2020);
        let found_codes: Vec<&str> = found.iter().map(|i| i.code.as_str()).collect();
        assert_eq!(
            found_codes,
            ["ST2067-2:2020:5.3.4.1/SampleRateNotAudioSampleRate"]
        );
        assert_eq!(found[0].severity, crate::diagnostics::Severity::Error);
        // Before 2020: the ST 382 warning only.
        assert_eq!(
            codes_of(check_wave_track_file(
                &xml,
                &klvs,
                path,
                St2067_2Edition::V2016
            )),
            ["ST382:2007:7.2/SampleRateNotAudioSamplingRate"]
        );
        assert_eq!(
            codes_of(check_wave_track_file(
                &xml,
                &klvs,
                path,
                St2067_2Edition::V2013
            )),
            ["ST382:2007-Am1-Am2:7.2/SampleRateNotAudioSamplingRate"]
        );
        // Under 2020 not only in an audio-only file.
        let mut picture = clip(SECOND + 100, 1, 1, 10);
        picture.key[12] = 0x15;
        picture.key[14] = 0x08;
        assert_eq!(
            codes_of(check_wave_track_file(
                &xml,
                &[clip(0, 1, 1, SECOND), picture],
                path,
                St2067_2Edition::V2020
            )),
            ["ST2067-2:2020:5.3.4.1/SampleRateNotAudioSampleRate"]
        );
        // The same rate written otherwise.
        assert!(
            check_wave_track_file(&header(1, "96000/2"), &klvs, path, St2067_2Edition::V2020)
                .is_empty()
        );
    }

    /// An ADM Audio Track File (ST 2067-204) is checked against ST
    /// 2067-2:2020 and ST 382:2007, whatever the package's edition.
    #[test]
    fn adm_audio_is_checked_against_2067_2_2020_and_382_2007() {
        let adm = |sr: &str| {
            header(2, sr).replace(
                "</r1:WAVEPCMDescriptor>",
                "<r2:SubDescriptors><r1:ADMSoundfieldGroupLabelSubDescriptor/>\
                 </r2:SubDescriptors></r1:WAVEPCMDescriptor>",
            )
        };
        assert!(is_adm_audio(&adm("48000/1")));
        for ed in [
            St2067_2Edition::V2013,
            St2067_2Edition::V2016,
            St2067_2Edition::V2020,
        ] {
            assert_eq!(
                editions(&adm("48000/1"), ed),
                (St2067_2Edition::V2020, St382Edition::V2007)
            );
            assert_eq!(
                codes_of(check_wave_track_file(
                    &adm("24/1"),
                    &[clip(0, 1, 1, SECOND)],
                    Path::new("/adm.mxf"),
                    ed
                )),
                [
                    "ST382:2007:6/SoundTrackPerStream",
                    "ST2067-2:2020:5.3.4.1/SampleRateNotAudioSampleRate"
                ]
            );
        }
        // Not ADM: the package's edition.
        assert_eq!(
            editions(&header(1, "48000/1"), St2067_2Edition::V2013),
            (St2067_2Edition::V2013, St382Edition::V2007Am1Am2)
        );
    }

    fn codes_of(found: Vec<ValidationIssue>) -> Vec<String> {
        found.into_iter().map(|i| i.code).collect()
    }
}
