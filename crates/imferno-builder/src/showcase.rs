//! Showcase essence: a picture you can look at and sound you can hear,
//! for the few presets meant to be played (`showcase` in a preset name, or
//! `showcase = true` on a picture or audio Track File of a recipe).
//!
//! The picture is a title card, encoded once per set of coding parameters
//! and committed as a JPEG 2000 codestream (`showcase/*.j2c`; `make.sh`
//! there regenerates them and its README records the encoders and their
//! options). Every frame is that codestream, with the COM marker of
//! [`crate::readme::essence_provenance`] in place of the encoder's. A
//! picture Track File uses the codestream whose main header declares what
//! the builder declares for it ([`card_for`]); the quantization and the
//! CAP marker are the encoder's, and the descriptor carries those.
//!
//! The sound is generated: a 1 kHz tone burst per channel at −20 dBFS
//! (80 Hz on the LFE channel), one channel after the other in channel
//! order, so the order can be heard against the MCA labels ([`pcm`]).
//!
//! The codestreams are in the crate behind the `showcase` feature (on by
//! default); without it there are none, and a showcase picture is refused.

use crate::j2k::{parse_main_header, J2kParams};

/// The committed title card codestreams: file name, bytes.
#[cfg(feature = "showcase")]
pub const CARDS: &[(&str, &[u8])] = &[
    (
        "bcst-hd-ycc422-b10.j2c",
        include_bytes!("../showcase/bcst-hd-ycc422-b10.j2c"),
    ),
    (
        "imf2k-hd-ycc422-b10.j2c",
        include_bytes!("../showcase/imf2k-hd-ycc422-b10.j2c"),
    ),
    (
        "imf4k-uhd-rgb-b12.j2c",
        include_bytes!("../showcase/imf4k-uhd-rgb-b12.j2c"),
    ),
    (
        "ht-uhd-rgb-b10.j2c",
        include_bytes!("../showcase/ht-uhd-rgb-b10.j2c"),
    ),
];

/// The committed title card codestreams: none without the `showcase`
/// feature.
#[cfg(not(feature = "showcase"))]
pub const CARDS: &[(&str, &[u8])] = &[];

/// The title card codestream whose main header declares what `declared`
/// does: the same Rsiz, size, components and CodingStyleDefault, the same
/// quantization style and guard bits, and for HTJ2K the same Pcap and
/// Ccap15 HTIRV bit. Returns the codestream and its parameters as its main
/// header gives them (the step sizes the encoder chose, and the MAGB_P
/// `make.sh` sets).
pub fn card_for(declared: &J2kParams) -> Option<(&'static [u8], J2kParams)> {
    let htirv = |p: &J2kParams| {
        p.capabilities
            .as_ref()
            .map(|(pcap, ccap)| (*pcap, ccap.first().map(|c| c & 0x0020)))
    };
    CARDS.iter().find_map(|(_, bytes)| {
        let p = parse_main_header(bytes)?;
        let same = p.rsiz == declared.rsiz
            && p.width == declared.width
            && p.height == declared.height
            && p.components == declared.components
            && p.coding_style_default == declared.coding_style_default
            && p.quantization_default.first() == declared.quantization_default.first()
            && htirv(&p) == htirv(declared);
        same.then_some((*bytes, p))
    })
}

/// −20 dBFS: the peak of the tone bursts, as a fraction of full scale.
const LEVEL: f64 = 0.1;

/// The tone of a channel: 80 Hz on the LFE channel, else 1 kHz.
pub fn tone_hz(lfe: bool) -> u32 {
    if lfe {
        80
    } else {
        1000
    }
}

/// sin(2π · `turn`), `turn` in [0, 1), from a Taylor series in basic
/// floating-point operations only, so that every platform gives the same
/// samples (`f64::sin` may differ in the last bit between platforms).
fn sin_turn(turn: f64) -> f64 {
    use std::f64::consts::PI;
    let mut x = 2.0 * PI * turn;
    if x > PI {
        x -= 2.0 * PI;
    }
    // Into [−π/2, π/2], where the series converges fast.
    if x > PI / 2.0 {
        x = PI - x;
    } else if x < -PI / 2.0 {
        x = -PI - x;
    }
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    for n in 1..9u32 {
        let k = f64::from(2 * n);
        term = -term * x2 / (k * (k + 1.0));
        sum += term;
    }
    sum
}

/// Interleaved PCM, little-endian, `bits` per sample (whole bytes), of
/// `samples` samples per channel at `sample_rate`: channel n (from 0)
/// plays a tone burst of a quarter second from n/3 s on, at −20 dBFS with
/// 5 ms ramps, and is silent otherwise; `lfe` is the LFE channel, whose
/// burst is 80 Hz, the others' 1 kHz.
pub fn pcm(samples: u64, sample_rate: u32, channels: u16, bits: u16, lfe: Option<u16>) -> Vec<u8> {
    let bytes = usize::from(bits.div_ceil(8));
    let full = f64::from((1u32 << (bits - 1)) - 1);
    let rate = u64::from(sample_rate);
    let slot = rate / 3;
    let burst = rate / 4;
    let ramp = (rate / 200).max(1);
    let mut out = Vec::with_capacity(samples as usize * usize::from(channels) * bytes);
    for i in 0..samples {
        for ch in 0..channels {
            let start = u64::from(ch) * slot;
            let value = if i >= start && i < start + burst {
                let t = i - start;
                let hz = u64::from(tone_hz(lfe == Some(ch)));
                let turn = ((hz * t) % rate) as f64 / rate as f64;
                let edge = t.min(burst - 1 - t);
                let gain = if edge < ramp {
                    edge as f64 / ramp as f64
                } else {
                    1.0
                };
                (sin_turn(turn) * LEVEL * gain * full).round() as i32
            } else {
                0
            };
            out.extend_from_slice(&value.to_le_bytes()[..bytes]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_is_close_to_the_library_one() {
        for i in 0..480 {
            let turn = f64::from(i) / 480.0;
            let want = (2.0 * std::f64::consts::PI * turn).sin();
            assert!((sin_turn(turn) - want).abs() < 1e-9, "turn {turn}");
        }
    }

    /// Each channel sounds in its own slot, at −20 dBFS, and is silent
    /// elsewhere.
    #[test]
    fn channels_sound_one_after_the_other() {
        let rate = 48_000u32;
        let pcm = pcm(u64::from(rate) * 2, rate, 6, 24, Some(3));
        assert_eq!(pcm.len(), 96_000 * 6 * 3);
        let sample = |i: usize, ch: usize| {
            let at = (i * 6 + ch) * 3;
            i32::from_le_bytes([0, pcm[at], pcm[at + 1], pcm[at + 2]]) >> 8
        };
        let full = f64::from((1u32 << 23) - 1);
        for ch in 0..6usize {
            let start = ch * 16_000;
            let peak = (start..start + 12_000)
                .map(|i| sample(i, ch).abs())
                .max()
                .unwrap();
            let db = 20.0 * (f64::from(peak) / full).log10();
            assert!((db + 20.0).abs() < 0.01, "channel {ch}: {db} dBFS");
            for other in (0..6).filter(|o| *o != ch) {
                assert_eq!(sample(start + 6_000, other), 0, "channel {other}");
            }
        }
        assert!((0..96_000).all(|i| sample(i, 0) == 0 || i < 12_000));
    }

    /// Every committed codestream reads as a single tile JPEG 2000 main
    /// header with 9/7 irreversible coding, one layer and one guard bit.
    #[cfg(feature = "showcase")]
    #[test]
    fn cards_have_a_main_header() {
        assert_eq!(CARDS.len(), 4);
        for (name, bytes) in CARDS {
            let p = parse_main_header(bytes).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(p.coding_style_default[2..4], [0, 1], "{name}: layers");
            assert_eq!(p.coding_style_default[9], 0, "{name}: 9/7 irreversible");
            assert_eq!(p.quantization_default[0], 0x22, "{name}: guard bits");
            assert_eq!(bytes[bytes.len() - 2..], [0xff, 0xd9], "{name}: EOC");
            let plain = crate::j2k::with_comment(bytes, "").unwrap();
            assert_eq!(plain, *bytes, "{name}: no COM marker");
            // Tile-parts: one per resolution for RPCL (ST 2067-21:2023
            // Table I.1), one per component for CPRL; and a TLM marker.
            let (tlm, tile_parts) = tlm_and_tile_parts(bytes);
            assert!(tlm, "{name}: TLM marker");
            let want = match p.coding_style_default[1] {
                0x02 => usize::from(p.coding_style_default[5]) + 1,
                0x04 => p.components.len(),
                other => panic!("{name}: progression order {other}"),
            };
            assert_eq!(tile_parts, want, "{name}: tile-parts");
        }
    }

    /// Whether the main header of `codestream` has a TLM marker segment,
    /// and how many tile-parts follow it (walking SOT to SOT by Psot).
    #[cfg(feature = "showcase")]
    fn tlm_and_tile_parts(codestream: &[u8]) -> (bool, usize) {
        let u16_at = |i: usize| u16::from_be_bytes([codestream[i], codestream[i + 1]]);
        let mut at = 2;
        let mut tlm = false;
        while u16_at(at) != 0xff90 {
            tlm |= u16_at(at) == 0xff55;
            at += 2 + usize::from(u16_at(at + 2));
        }
        let mut tile_parts = 0;
        while u16_at(at) == 0xff90 {
            let psot = u32::from_be_bytes(codestream[at + 6..at + 10].try_into().unwrap());
            tile_parts += 1;
            at += psot as usize;
        }
        assert_eq!(u16_at(at), 0xffd9, "EOC after the last tile-part");
        (tlm, tile_parts)
    }

    /// Parameter B of ST 2067-21:2023 Table I.3 (APP2.HT.IRV) for Ssiz
    /// `ssiz` and the colour transform `mct` (SGcod.C).
    #[cfg(feature = "showcase")]
    fn ht_irv_parameter_b(ssiz: u8, mct: bool) -> u8 {
        match (ssiz, mct) {
            (7, _) => 9,
            (9, _) => 11,
            (11, false) => 13,
            (11, true) => 14,
            (15, false) => 17,
            (15, true) => 18,
            other => panic!("Ssiz {other:?} is not in Table I.3"),
        }
    }

    /// The descriptor of each showcase picture declares what the main
    /// header of its frames gives: the J2K SubDescriptor items from SIZ,
    /// COD, QCD and CAP, the stored size and the component depth. Every
    /// frame is the title card with the provenance comment, and each card
    /// is used by a showcase preset.
    #[cfg(feature = "showcase")]
    #[test]
    fn descriptors_match_the_codestreams() {
        use crate::klv::{val, LocalSet};
        use crate::recipe::Recipe;
        use crate::{EssenceKind, Imp};
        let reg = crate::register::register();
        let e = |s: &str| reg.element(s);
        let mut used = std::collections::BTreeSet::new();
        for (name, seed) in crate::rule_cases::SHOWCASE_PRESETS {
            let recipe = Recipe::preset(name, *seed).unwrap();
            assert_eq!(recipe.case_name().unwrap(), format!("showcase/{name}"));
            let imp = Imp::from_recipe(&recipe).unwrap();
            let tf = imp
                .track_files
                .iter()
                .find(|t| t.kind == EssenceKind::Picture)
                .unwrap();
            assert_eq!(tf.duration, 48, "{name}");
            let frames = &tf.model.essence.elements;
            assert_eq!(frames.len(), 48, "{name}");
            assert!(frames.iter().all(|f| f == &frames[0]), "{name}");
            let card = CARDS
                .iter()
                .find(|(_, c)| crate::j2k::with_comment(&frames[0], "").unwrap() == *c)
                .unwrap_or_else(|| panic!("{name}: frames are no title card"));
            used.insert(card.0);
            let p = parse_main_header(&frames[0]).unwrap();
            let comment = b"imferno-builder format";
            assert!(
                frames[0].windows(comment.len()).any(|w| w == comment),
                "{name}: the provenance comment"
            );

            let sets = &tf.model.header_metadata;
            let of = |key| -> &LocalSet { sets.iter().find(|s| s.key == key).unwrap() };
            let sub = of(reg.set_key("JPEG2000SubDescriptor"));
            let item = |s: &LocalSet, el: &str| s.get(&e(el)).unwrap().to_vec();
            assert_eq!(item(sub, "Rsiz"), val::u16(p.rsiz), "{name}");
            assert_eq!(item(sub, "Xsiz"), val::u32(p.width), "{name}");
            assert_eq!(item(sub, "Ysiz"), val::u32(p.height), "{name}");
            assert_eq!(item(sub, "XTsiz"), val::u32(p.width), "{name}");
            assert_eq!(item(sub, "YTsiz"), val::u32(p.height), "{name}");
            assert_eq!(
                item(sub, "Csiz"),
                val::u16(p.components.len() as u16),
                "{name}"
            );
            assert_eq!(
                item(sub, "PictureComponentSizing"),
                p.component_sizing(),
                "{name}"
            );
            assert_eq!(
                item(sub, "CodingStyleDefault"),
                p.coding_style_default,
                "{name}"
            );
            assert_eq!(
                item(sub, "QuantizationDefault"),
                p.quantization_default,
                "{name}"
            );
            assert_eq!(
                sub.get(&e("J2KExtendedCapabilities")).map(<[u8]>::to_vec),
                p.extended_capabilities(),
                "{name}"
            );
            // HTJ2K: Ccap15 is HTIRV with the MAGB_P of parameter B from
            // ST 2067-21:2023 Table I.3, and no sub-band has more
            // magnitude bits than B.
            if let Some((_, ccap)) = &p.capabilities {
                let b = ht_irv_parameter_b(p.components[0].0, p.coding_style_default[4] == 1);
                let ccap15 = 0x0020 | crate::j2k::magb_p(b);
                assert_eq!(ccap, &[ccap15], "{name}: Ccap15");
                let caps = sub.get(&e("J2KExtendedCapabilities")).unwrap();
                assert_eq!(caps[caps.len() - 2..], ccap15.to_be_bytes(), "{name}");
                let mb = crate::j2k::magnitude_bits(&p.quantization_default);
                assert!(mb <= b, "{name}: {mb} magnitude bits, B {b}");
            }
            let rgb = p.coding_style_default[4] == 1;
            let d = of(reg.set_key(if rgb {
                "RGBADescriptor"
            } else {
                "CDCIDescriptor"
            }));
            assert_eq!(item(d, "StoredWidth"), val::u32(p.width), "{name}");
            assert_eq!(item(d, "StoredHeight"), val::u32(p.height), "{name}");
            let depth = u32::from(p.components[0].0 & 0x7f) + 1;
            if rgb {
                assert_eq!(
                    item(d, "ComponentMaxRef"),
                    val::u32((1 << depth) - 1),
                    "{name}"
                );
            } else {
                assert_eq!(item(d, "ComponentDepth"), val::u32(depth), "{name}");
                assert_eq!(p.components[1].1, 2, "{name}: 4:2:2");
            }
        }
        let all: std::collections::BTreeSet<&str> = CARDS.iter().map(|(n, _)| *n).collect();
        assert_eq!(used, all);
    }

    /// The audio of a showcase preset is the channel ident, the same
    /// length as the picture.
    #[cfg(feature = "showcase")]
    #[test]
    fn showcase_audio_is_the_ident() {
        let recipe = crate::recipe::Recipe::preset("app2e2020-uhd-b12-pcm51-showcase", 46).unwrap();
        let audio = recipe
            .track_files
            .iter()
            .find(|t| t.role == "audio")
            .unwrap();
        assert_eq!(audio.showcase, Some(true));
        assert_eq!(audio.frames, Some(48));
        let tt = recipe
            .track_files
            .iter()
            .find(|t| t.role == "timed-text")
            .unwrap();
        assert_eq!((tt.showcase, tt.frames), (None, Some(48)));
    }

    /// Without the feature, a showcase picture is refused, saying why.
    #[cfg(not(feature = "showcase"))]
    #[test]
    fn showcase_needs_the_feature() {
        let e = crate::recipe::Recipe::preset("app2e2020-ycc-showcase", 45).unwrap_err();
        assert!(e.to_string().contains("showcase feature"), "{e}");
    }
}
