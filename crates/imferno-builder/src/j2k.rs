//! JPEG 2000 coding parameters (ISO/IEC 15444-1 Annex A) for the
//! JPEG2000SubDescriptor and a tiny codestream that carries them.
//!
//! The codestream is a main header (SOC, SIZ, COD, QCD), one tile-part of a
//! few bytes of dummy data and EOC: enough for a reader of the markers, not
//! a decodable picture. The showcase presets use real codestreams instead
//! ([`crate::showcase`]), whose main header [`parse_main_header`] reads.

/// The coding parameters a picture Track File declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct J2kParams {
    pub rsiz: u16,
    pub width: u32,
    pub height: u32,
    /// (Ssiz, XRsiz, YRsiz) per component.
    pub components: Vec<(u8, u8, u8)>,
    /// Scod, SGcod and SPcod: the CodingStyleDefault item.
    pub coding_style_default: Vec<u8>,
    /// Sqcd and SPqcd: the QuantizationDefault item.
    pub quantization_default: Vec<u8>,
    /// Pcap and Ccap of a CAP marker (ISO/IEC 15444-15 HTJ2K), also the
    /// J2KExtendedCapabilities item.
    pub capabilities: Option<(u32, Vec<u16>)>,
}

/// CodingStyleDefault: precincts defined, progression order `progression`
/// (02h RPCL, 04h CPRL), one layer, colour transform `mct`, `levels`
/// decompositions, 32x32 code-blocks of style `block_style` (40h: HT), 9/7
/// irreversible filter, 128x128 precincts at the lowest resolution and
/// 256x256 above.
pub fn coding_style(progression: u8, levels: u8, mct: bool, block_style: u8) -> Vec<u8> {
    let mut v = vec![
        0x01,
        progression,
        0x00,
        0x01,
        u8::from(mct),
        levels,
        0x03,
        0x03,
        block_style,
        0x00,
    ];
    v.push(0x77);
    v.extend(std::iter::repeat_n(0x88, levels as usize));
    v
}

/// QuantizationDefault: scalar expounded, one guard bit, one step size per
/// sub-band (3 per decomposition level plus the LL band). The exponents
/// start at the bit depth and decrease with the band index, so that the
/// largest number of magnitude bits of a code-block ([`magnitude_bits`])
/// is the bit depth.
pub fn quantization(levels: u8, bit_depth: u8) -> Vec<u8> {
    let bands = 3 * levels as usize + 1;
    let mut v = vec![0x22];
    for b in 0..bands {
        // Exponent decreasing with the band index, a fixed mantissa.
        let exponent = u16::from(bit_depth).saturating_sub((b / 3) as u16).max(1);
        let step = (exponent << 11) | 0x0500;
        v.extend_from_slice(&step.to_be_bytes());
    }
    v
}

/// The largest number of magnitude bits Mb = G + ε_b − 1 over the
/// sub-bands of a QuantizationDefault (ISO/IEC 15444-1 E.1), from its
/// guard bits G and exponents ε_b.
pub fn magnitude_bits(qcd: &[u8]) -> u8 {
    let Some((&sqcd, spqcd)) = qcd.split_first() else {
        return 0;
    };
    let guard = sqcd >> 5;
    let exponents: Vec<u8> = match sqcd & 0x1f {
        // No quantization: one byte per band, the exponent in bits 3-7.
        0 => spqcd.iter().map(|b| b >> 3).collect(),
        // Scalar derived or expounded: two bytes per band (derived: one),
        // the exponent in bits 11-15.
        _ => spqcd.iter().step_by(2).map(|b| b >> 3).collect(),
    };
    exponents
        .iter()
        .map(|e| (guard + e).saturating_sub(1))
        .max()
        .unwrap_or(0)
}

/// MAGB_P, bits 0-4 of Ccap15, for parameter B (ISO/IEC 15444-15 A.3.7
/// Table 4): 0 for B ≤ 8, B − 8 up to 27, then steps of 4.
pub fn magb_p(b: u8) -> u16 {
    let b = u16::from(b);
    match b {
        0..=8 => 0,
        9..=27 => b - 8,
        _ => ((b - 27).div_ceil(4) + 19).min(31),
    }
}

impl J2kParams {
    /// The J2KExtendedCapabilities item: Pcap, then the Ccap array.
    pub fn extended_capabilities(&self) -> Option<Vec<u8>> {
        let (pcap, ccap) = self.capabilities.as_ref()?;
        let mut v = pcap.to_be_bytes().to_vec();
        v.extend_from_slice(&(ccap.len() as u32).to_be_bytes());
        v.extend_from_slice(&2u32.to_be_bytes());
        for c in ccap {
            v.extend_from_slice(&c.to_be_bytes());
        }
        Some(v)
    }

    /// The PictureComponentSizing item: array of 3-byte J2KComponentSizing.
    pub fn component_sizing(&self) -> Vec<u8> {
        let mut v = (self.components.len() as u32).to_be_bytes().to_vec();
        v.extend_from_slice(&3u32.to_be_bytes());
        for (s, x, y) in &self.components {
            v.extend_from_slice(&[*s, *x, *y]);
        }
        v
    }

    /// A codestream of one tile with `payload` bytes of dummy tile data and,
    /// when `comment` is not empty, a COM marker segment of Latin text
    /// (Rcom 1, ISO/IEC 15444-1 A.9.2) last in the main header.
    pub fn codestream(&self, payload: usize, seed: u8, comment: &str) -> Vec<u8> {
        let mut c = vec![0xff, 0x4f];
        // SIZ
        let csiz = self.components.len() as u16;
        c.extend_from_slice(&[0xff, 0x51]);
        c.extend_from_slice(&(38 + 3 * csiz).to_be_bytes());
        c.extend_from_slice(&self.rsiz.to_be_bytes());
        for v in [self.width, self.height, 0, 0, self.width, self.height, 0, 0] {
            c.extend_from_slice(&v.to_be_bytes());
        }
        c.extend_from_slice(&csiz.to_be_bytes());
        for (s, x, y) in &self.components {
            c.extend_from_slice(&[*s, *x, *y]);
        }
        // CAP
        if let Some((pcap, ccap)) = &self.capabilities {
            c.extend_from_slice(&[0xff, 0x50]);
            c.extend_from_slice(&(6 + 2 * ccap.len() as u16).to_be_bytes());
            c.extend_from_slice(&pcap.to_be_bytes());
            for v in ccap {
                c.extend_from_slice(&v.to_be_bytes());
            }
        }
        // COD, QCD
        for (marker, body) in [
            (0x52u8, &self.coding_style_default),
            (0x5c, &self.quantization_default),
        ] {
            c.extend_from_slice(&[0xff, marker]);
            c.extend_from_slice(&(2 + body.len() as u16).to_be_bytes());
            c.extend_from_slice(body);
        }
        c.extend(com_segment(comment));
        // SOT, SOD, tile data
        let psot = (12 + 2 + payload) as u32;
        c.extend_from_slice(&[0xff, 0x90, 0x00, 0x0a, 0x00, 0x00]);
        c.extend_from_slice(&psot.to_be_bytes());
        c.extend_from_slice(&[0x00, 0x01]);
        c.extend_from_slice(&[0xff, 0x93]);
        c.extend((0..payload).map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed) & 0x7f));
        c.extend_from_slice(&[0xff, 0xd9]);
        c
    }
}

/// A COM marker segment of Latin text (Rcom 1, ISO/IEC 15444-1 A.9.2);
/// nothing when `comment` is empty.
fn com_segment(comment: &str) -> Vec<u8> {
    if comment.is_empty() {
        return Vec::new();
    }
    let text: Vec<u8> = comment
        .chars()
        .map(|ch| u8::try_from(u32::from(ch)).unwrap_or(b'?'))
        .take(usize::from(u16::MAX) - 4)
        .collect();
    let mut c = vec![0xff, 0x64];
    c.extend_from_slice(&(4 + text.len() as u16).to_be_bytes());
    c.extend_from_slice(&[0x00, 0x01]);
    c.extend_from_slice(&text);
    c
}

/// A marker segment: the marker and its body after the length.
type Segment<'a> = (u16, &'a [u8]);

/// The marker segments of the main header of `codestream`, up to the
/// first SOT, and the offset of that SOT; `None` when it does not start
/// with SOC or a segment runs past the end.
fn main_header(codestream: &[u8]) -> Option<(Vec<Segment<'_>>, usize)> {
    if codestream.get(..2)? != [0xff, 0x4f] {
        return None;
    }
    let mut segments = Vec::new();
    let mut at = 2;
    loop {
        let marker = u16::from_be_bytes(codestream.get(at..at + 2)?.try_into().ok()?);
        if marker == 0xff90 {
            return Some((segments, at));
        }
        let len = usize::from(u16::from_be_bytes(
            codestream.get(at + 2..at + 4)?.try_into().ok()?,
        ));
        let body = codestream.get(at + 4..at + 2 + len)?;
        segments.push((marker, body));
        at += 2 + len;
    }
}

/// The coding parameters the main header of `codestream` gives: SIZ (one
/// tile at the image origin), COD, QCD and CAP. `None` when it has no main
/// header of those markers.
pub fn parse_main_header(codestream: &[u8]) -> Option<J2kParams> {
    let (segments, _) = main_header(codestream)?;
    let find = |m: u16| segments.iter().find(|(x, _)| *x == m).map(|(_, b)| *b);
    let siz = find(0xff51)?;
    let u32_at = |i: usize| Some(u32::from_be_bytes(siz.get(i..i + 4)?.try_into().ok()?));
    let csiz = usize::from(u16::from_be_bytes(siz.get(34..36)?.try_into().ok()?));
    let components = (0..csiz)
        .map(|i| {
            let c = siz.get(36 + 3 * i..39 + 3 * i)?;
            Some((c[0], c[1], c[2]))
        })
        .collect::<Option<Vec<_>>>()?;
    let capabilities = match find(0xff50) {
        Some(cap) => {
            let pcap = u32::from_be_bytes(cap.get(..4)?.try_into().ok()?);
            let ccap = cap[4..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_be_bytes(*c))
                .collect();
            Some((pcap, ccap))
        }
        None => None,
    };
    Some(J2kParams {
        rsiz: u16::from_be_bytes(siz.get(..2)?.try_into().ok()?),
        width: u32_at(2)?,
        height: u32_at(6)?,
        components,
        coding_style_default: find(0xff52)?.to_vec(),
        quantization_default: find(0xff5c)?.to_vec(),
        capabilities,
    })
}

/// `codestream` with its COM marker segments left out of the main header
/// and, when `comment` is not empty, a COM marker segment of `comment`
/// last in it, before the first SOT. The tile-parts are unchanged.
pub fn with_comment(codestream: &[u8], comment: &str) -> Option<Vec<u8>> {
    let (segments, end) = main_header(codestream)?;
    let mut c = vec![0xff, 0x4f];
    for (marker, body) in segments.iter().filter(|(m, _)| *m != 0xff64) {
        c.extend_from_slice(&marker.to_be_bytes());
        c.extend_from_slice(&(2 + body.len() as u16).to_be_bytes());
        c.extend_from_slice(body);
    }
    c.extend(com_segment(comment));
    c.extend_from_slice(&codestream[end..]);
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parameter B of the Ccap15 MAGB_P covers the magnitude bits the QCD
    /// gives, which is the bit depth.
    #[test]
    fn magb_p_follows_the_quantization() {
        for bits in [8u8, 10, 12, 16] {
            let b = magnitude_bits(&quantization(5, bits));
            assert_eq!(b, bits);
            let p = magb_p(b);
            if b <= 8 {
                assert_eq!(p, 0);
            } else {
                assert_eq!(p + 8, u16::from(b));
            }
        }
        assert_eq!(magb_p(8), 0);
        assert_eq!(magb_p(10), 2);
        assert_eq!(magb_p(27), 19);
        assert_eq!(magb_p(31), 20);
    }

    /// The comment is a COM marker segment of Latin text after QCD and
    /// before the first SOT; an empty comment writes none.
    #[test]
    fn comment_is_a_com_marker_in_the_main_header() {
        let p = J2kParams {
            rsiz: 0x0103,
            width: 16,
            height: 16,
            components: vec![(9, 1, 1); 3],
            coding_style_default: coding_style(4, 1, true, 0),
            quantization_default: quantization(1, 10),
            capabilities: None,
        };
        let plain = p.codestream(8, 0, "");
        let c = p.codestream(8, 0, "hello");
        assert_eq!(c.len(), plain.len() + 4 + 5 + 2);
        let com = c.windows(2).position(|w| w == [0xff, 0x64]).unwrap();
        let sot = c.windows(2).position(|w| w == [0xff, 0x90]).unwrap();
        assert_eq!(&c[com..sot], b"\xff\x64\x00\x09\x00\x01hello");
        assert!(!plain.windows(2).any(|w| w == [0xff, 0x64]));
    }

    /// The main header of a written codestream reads back as the
    /// parameters it was written from; a comment is swapped, not added.
    #[test]
    fn main_header_reads_back() {
        let p = J2kParams {
            rsiz: 0x4000,
            width: 64,
            height: 32,
            components: vec![(9, 1, 1), (9, 2, 1), (9, 2, 1)],
            coding_style_default: coding_style(2, 2, false, 0x40),
            quantization_default: quantization(2, 10),
            capabilities: Some((1 << 17, vec![0x0022])),
        };
        let c = p.codestream(8, 3, "first");
        assert_eq!(parse_main_header(&c), Some(p.clone()));
        let swapped = with_comment(&c, "second").unwrap();
        assert_eq!(swapped, p.codestream(8, 3, "second"));
        assert_eq!(with_comment(&c, "").unwrap(), p.codestream(8, 3, ""));
        assert_eq!(parse_main_header(&c[1..]), None);
    }
}
