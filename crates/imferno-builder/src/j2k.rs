//! JPEG 2000 coding parameters (ISO/IEC 15444-1 Annex A) for the
//! JPEG2000SubDescriptor and a tiny codestream that carries them.
//!
//! The codestream is a main header (SOC, SIZ, CAP for HTJ2K, COD, QCD, TLM
//! and COM), a few bytes of dummy data in the tile-parts the progression
//! order asks for ([`J2kParams::tile_parts`]) and EOC: enough for a reader
//! of the markers, not a decodable picture. The showcase presets use real codestreams instead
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

    /// The number of tile-parts the codestream's one tile is divided into:
    /// one per resolution (decomposition levels plus one) for LRCP, RLCP
    /// and RPCL, one per component for CPRL, else one: as ST 2067-21:2023
    /// Table I.1 asks of HT-J2K codestreams and as the IMF profiles' tile-
    /// parts are usually made.
    pub fn tile_parts(&self) -> usize {
        let levels = usize::from(self.coding_style_default.get(5).copied().unwrap_or(0));
        match self.coding_style_default.get(1) {
            Some(0..=2) => levels + 1,
            Some(4) => self.components.len().max(1),
            _ => 1,
        }
    }

    /// A codestream of one tile with `payload` bytes of dummy tile data in
    /// [`Self::tile_parts`] tile-parts, a TLM marker segment that gives
    /// their lengths and, when `comment` is not empty, a COM marker segment
    /// of Latin text (Rcom 1, ISO/IEC 15444-1 A.9.2) last in the main
    /// header.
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
        // The tile data, cut into the tile-parts.
        let data: Vec<u8> = (0..payload)
            .map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed) & 0x7f)
            .collect();
        let parts = self.tile_parts().min(payload.max(1));
        let size = data.len().div_ceil(parts).max(1);
        let chunks: Vec<&[u8]> = if data.is_empty() {
            vec![&[]]
        } else {
            data.chunks(size).collect()
        };
        c.extend(tlm_segment(chunks.iter().map(|d| (14 + d.len()) as u32)));
        c.extend(com_segment(comment));
        // SOT, SOD, tile data
        for (i, d) in chunks.iter().enumerate() {
            c.extend(sot_segment(
                (14 + d.len()) as u32,
                i as u8,
                chunks.len() as u8,
            ));
            c.extend_from_slice(&[0xff, 0x93]);
            c.extend_from_slice(d);
        }
        c.extend_from_slice(&[0xff, 0xd9]);
        c
    }
}

/// A TLM marker segment (Ztlm 0, Stlm 50h: 8-bit Ttlm, 32-bit Ptlm) of
/// tile-parts of tile 0 of the lengths `psot`.
fn tlm_segment(psot: impl Iterator<Item = u32>) -> Vec<u8> {
    let mut body = vec![0x00, 0x50];
    for p in psot {
        body.push(0);
        body.extend_from_slice(&p.to_be_bytes());
    }
    let mut c = vec![0xff, 0x55];
    c.extend_from_slice(&(2 + body.len() as u16).to_be_bytes());
    c.extend(body);
    c
}

/// An SOT marker segment of tile 0.
fn sot_segment(psot: u32, tpsot: u8, tnsot: u8) -> Vec<u8> {
    let mut c = vec![0xff, 0x90, 0x00, 0x0a, 0x00, 0x00];
    c.extend_from_slice(&psot.to_be_bytes());
    c.extend_from_slice(&[tpsot, tnsot]);
    c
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

/// A change made to every codestream of a picture Track File, for a
/// mutation (`trackfile/<role>/codestream/...`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodestreamEdit {
    /// Leave the main header segments of the marker out.
    Remove(u16),
    /// A marker segment of the marker and body, last in the main header
    /// before any COM.
    Add(u16, Vec<u8>),
    /// Bytes written over the body of the first main header segment of
    /// the marker, from the offset.
    Patch(u16, usize, Vec<u8>),
    /// The tile data cut into this many tile-parts, the last ones empty
    /// when there is less data than tile-parts (a TLM marker segment then
    /// gives their lengths). Past 255 tile-parts (TPsot is one byte) the
    /// next ones go to the next tile index, with TNsot 0.
    TileParts(usize),
    /// Bytes after the EOC marker.
    Trailing(Vec<u8>),
    /// The tile data made this many bytes long (cut short, or carried on
    /// with dummy bytes below 80h), in as many tile-parts as before.
    TileData(usize),
}

/// The marker of a main header segment by name: SIZ, CAP, COD, COC, TLM,
/// QCD, QCC, RGN, POC, PPM or COM.
pub fn marker_by_name(name: &str) -> Option<u16> {
    Some(match name {
        "SIZ" => 0xff51,
        "CAP" => 0xff50,
        "COD" => 0xff52,
        "COC" => 0xff53,
        "TLM" => 0xff55,
        "QCD" => 0xff5c,
        "QCC" => 0xff5d,
        "RGN" => 0xff5e,
        "POC" => 0xff5f,
        "PPM" => 0xff60,
        "COM" => 0xff64,
        _ => return None,
    })
}

/// The tile data of each tile-part of `codestream` from `at` (the first
/// SOT), and the offset of the EOC that follows them.
fn tile_data(codestream: &[u8], mut at: usize) -> Option<(Vec<&[u8]>, usize)> {
    let mut out = Vec::new();
    loop {
        match u16::from_be_bytes(codestream.get(at..at + 2)?.try_into().ok()?) {
            0xffd9 => return Some((out, at)),
            0xff90 => {}
            _ => return None,
        }
        let psot = u32::from_be_bytes(codestream.get(at + 6..at + 10)?.try_into().ok()?) as usize;
        let end = if psot == 0 {
            codestream.len().checked_sub(2)?
        } else {
            at + psot
        };
        let mut sod = at + 12;
        while codestream.get(sod..sod + 2)? != [0xff, 0x93] {
            let len = usize::from(u16::from_be_bytes(
                codestream.get(sod + 2..sod + 4)?.try_into().ok()?,
            ));
            sod += 2 + len;
        }
        out.push(codestream.get(sod + 2..end)?);
        at = end;
    }
}

/// `codestream` with `edit` made; `None` when it has no main header the
/// edit applies to.
pub fn edit(codestream: &[u8], edit: &CodestreamEdit) -> Option<Vec<u8>> {
    let (segments, end) = main_header(codestream)?;
    let mut segments: Vec<(u16, Vec<u8>)> =
        segments.into_iter().map(|(m, b)| (m, b.to_vec())).collect();
    let mut tail = codestream[end..].to_vec();
    match edit {
        CodestreamEdit::Remove(m) => {
            if !segments.iter().any(|(x, _)| x == m) {
                return None;
            }
            segments.retain(|(x, _)| x != m);
        }
        CodestreamEdit::Add(m, body) => {
            let at = segments
                .iter()
                .position(|(x, _)| *x == 0xff64)
                .unwrap_or(segments.len());
            segments.insert(at, (*m, body.clone()));
        }
        CodestreamEdit::Patch(m, off, bytes) => {
            let body = &mut segments.iter_mut().find(|(x, _)| x == m)?.1;
            body.get_mut(*off..off + bytes.len())?
                .copy_from_slice(bytes);
        }
        CodestreamEdit::TileParts(n) => {
            let (data, _) = tile_data(codestream, end)?;
            tail = retile(&mut segments, &data.concat(), *n);
        }
        CodestreamEdit::TileData(len) => {
            let (parts, _) = tile_data(codestream, end)?;
            let n = parts.len();
            let mut data = parts.concat();
            let have = data.len();
            data.resize(*len, 0);
            for (i, b) in data.iter_mut().enumerate().skip(have) {
                *b = (i as u8).wrapping_mul(31) & 0x7f;
            }
            tail = retile(&mut segments, &data, n);
        }
        CodestreamEdit::Trailing(bytes) => tail.extend_from_slice(bytes),
    }
    let mut c = vec![0xff, 0x4f];
    for (marker, body) in &segments {
        c.extend_from_slice(&marker.to_be_bytes());
        c.extend_from_slice(&(2 + body.len() as u16).to_be_bytes());
        c.extend_from_slice(body);
    }
    c.extend(tail);
    Some(c)
}

/// The tile-parts, SOT to EOC, of the tile data `data` cut into `n`
/// tile-parts, the last ones empty when there is less data than
/// tile-parts; the TLM marker segment among `segments`, when there is one,
/// gives their lengths.
fn retile(segments: &mut [(u16, Vec<u8>)], data: &[u8], n: usize) -> Vec<u8> {
    let n = n.max(1);
    let size = data.len().div_ceil(n).max(1);
    let mut chunks: Vec<&[u8]> = data.chunks(size).collect();
    chunks.resize(n, &[]);
    if let Some(tlm) = segments.iter_mut().find(|(x, _)| *x == 0xff55) {
        // Ttlm is one byte: Ztlm 0, Stlm 50h holds tile 0 only.
        if n > 255 {
            tlm.1 = vec![0x00, 0x60];
            for (i, d) in chunks.iter().enumerate() {
                tlm.1.extend_from_slice(&((i / 255) as u16).to_be_bytes());
                tlm.1
                    .extend_from_slice(&((14 + d.len()) as u32).to_be_bytes());
            }
        } else {
            tlm.1 = tlm_segment(chunks.iter().map(|d| (14 + d.len()) as u32))[4..].to_vec();
        }
    }
    let mut tail = Vec::new();
    for (i, d) in chunks.iter().enumerate() {
        let (isot, tpsot, tnsot) = if n > 255 {
            ((i / 255) as u16, (i % 255) as u8, 0)
        } else {
            (0, i as u8, n as u8)
        };
        let mut sot = sot_segment((14 + d.len()) as u32, tpsot, tnsot);
        sot[4..6].copy_from_slice(&isot.to_be_bytes());
        tail.extend(sot);
        tail.extend_from_slice(&[0xff, 0x93]);
        tail.extend_from_slice(d);
    }
    tail.extend_from_slice(&[0xff, 0xd9]);
    tail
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

    /// TileData makes the tile data that long in as many tile-parts, the
    /// TLM lengths following; the main header is kept.
    #[test]
    fn tile_data_sets_the_tile_data_length() {
        let p = J2kParams {
            rsiz: 0x0436,
            width: 64,
            height: 32,
            components: vec![(9, 1, 1); 3],
            coding_style_default: coding_style(2, 1, true, 0),
            quantization_default: quantization(2, 10),
            capabilities: None,
        };
        let c = p.codestream(8, 3, "");
        let (_, end) = main_header(&c).unwrap();
        let parts = tile_data(&c, end).unwrap().0.len();
        let grown = edit(&c, &CodestreamEdit::TileData(1000)).unwrap();
        let (_, at) = main_header(&grown).unwrap();
        let (data, eoc) = tile_data(&grown, at).unwrap();
        assert_eq!(data.len(), parts);
        assert_eq!(data.iter().map(|d| d.len()).sum::<usize>(), 1000);
        assert_eq!(eoc + 2, grown.len());
        assert!(!data.concat().contains(&0xff));
        assert_eq!(parse_main_header(&grown).map(|q| q.rsiz), Some(0x0436));
        let tlm = main_header(&grown)
            .unwrap()
            .0
            .into_iter()
            .find(|(m, _)| *m == 0xff55)
            .unwrap()
            .1;
        let psot: u32 = tlm[2..]
            .chunks(5)
            .map(|t| u32::from_be_bytes(t[1..5].try_into().unwrap()))
            .sum();
        assert_eq!(psot as usize, 1000 + 14 * parts);
    }
}
