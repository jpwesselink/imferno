//! The marker segments of a JPEG 2000 codestream (ITU-T T.800 | ISO/IEC
//! 15444-1 Annex A, with the CAP marker of ITU-T T.814 | ISO/IEC 15444-15):
//! the main header and the tile-part headers, walked by the tile-part
//! lengths. No packet or code-block data is read or decoded.
//!
//! [`parse`] reads one codestream: the value of one frame-wrapped picture
//! element. A main header longer than [`MAX_HEADER_BYTES`] or more than
//! [`MAX_TILE_PARTS`] tile-parts are not read: that is imferno's own limit
//! ([`ParseError::Limit`]), not a fault of the codestream.

/// Most bytes of a main header or tile-part header read.
pub const MAX_HEADER_BYTES: usize = 1 << 20;
/// Most tile-parts read.
pub const MAX_TILE_PARTS: usize = 4096;

/// SOC, start of codestream.
pub const SOC: u16 = 0xff4f;
/// CAP, extended capabilities.
pub const CAP: u16 = 0xff50;
/// SIZ, image and tile size.
pub const SIZ: u16 = 0xff51;
/// COD, coding style default.
pub const COD: u16 = 0xff52;
/// COC, coding style component.
pub const COC: u16 = 0xff53;
/// TLM, tile-part lengths.
pub const TLM: u16 = 0xff55;
/// PLM, packet length, main header.
pub const PLM: u16 = 0xff57;
/// PLT, packet length, tile-part header.
pub const PLT: u16 = 0xff58;
/// QCD, quantization default.
pub const QCD: u16 = 0xff5c;
/// QCC, quantization component.
pub const QCC: u16 = 0xff5d;
/// RGN, region of interest.
pub const RGN: u16 = 0xff5e;
/// POC, progression order change.
pub const POC: u16 = 0xff5f;
/// PPM, packed packet headers, main header.
pub const PPM: u16 = 0xff60;
/// PPT, packed packet headers, tile-part header.
pub const PPT: u16 = 0xff61;
/// COM, comment.
pub const COM: u16 = 0xff64;
/// SOT, start of tile-part.
pub const SOT: u16 = 0xff90;
/// SOD, start of data.
pub const SOD: u16 = 0xff93;
/// EOC, end of codestream.
pub const EOC: u16 = 0xffd9;

/// The name of a marker, for messages.
pub fn marker_name(marker: u16) -> String {
    match marker {
        SOC => "SOC".into(),
        CAP => "CAP".into(),
        SIZ => "SIZ".into(),
        COD => "COD".into(),
        COC => "COC".into(),
        TLM => "TLM".into(),
        PLM => "PLM".into(),
        PLT => "PLT".into(),
        QCD => "QCD".into(),
        QCC => "QCC".into(),
        RGN => "RGN".into(),
        POC => "POC".into(),
        PPM => "PPM".into(),
        PPT => "PPT".into(),
        COM => "COM".into(),
        SOT => "SOT".into(),
        SOD => "SOD".into(),
        EOC => "EOC".into(),
        m => format!("{m:04X}h"),
    }
}

/// The SIZ marker segment (T.800 A.5.1).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Siz {
    pub rsiz: u16,
    pub xsiz: u32,
    pub ysiz: u32,
    pub xosiz: u32,
    pub yosiz: u32,
    pub xtsiz: u32,
    pub ytsiz: u32,
    pub xtosiz: u32,
    pub ytosiz: u32,
    /// (Ssiz, XRsiz, YRsiz) per component.
    pub components: Vec<(u8, u8, u8)>,
}

impl Siz {
    /// The bit depth of component `i`: the low 7 bits of Ssiz, plus one.
    pub fn bit_depth(&self, i: usize) -> Option<u32> {
        self.components
            .get(i)
            .map(|(s, _, _)| u32::from(s & 0x7f) + 1)
    }
}

/// One tile-part: its SOT values and the markers of its header.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TilePart {
    /// Offset of its SOT marker in the codestream.
    pub at: usize,
    pub isot: u16,
    pub psot: u32,
    pub tpsot: u8,
    pub tnsot: u8,
    /// The markers of the tile-part header, each once, in the order they
    /// first appear (SOT and SOD not included): the checks ask only
    /// whether a marker is there, and a marker repeated (PLT) is kept once,
    /// which bounds what a tile-part keeps.
    pub markers: Vec<u16>,
}

/// What [`parse`] read of a codestream.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Codestream {
    pub siz: Siz,
    /// The body (after the length) of each marker segment of the main
    /// header, in order.
    pub main: Vec<Segment>,
    pub tile_parts: Vec<TilePart>,
    /// Bytes after the EOC marker that ends the codestream (0 when it ends
    /// the value).
    pub trailing: usize,
}

impl Codestream {
    /// The main header as the checks see it: the bodies of the marker
    /// segments that carry lengths or data of the frame (TLM, PLM, PPM,
    /// COM) left out, as the checks read only whether they are there.
    fn shape_main(&self) -> impl Iterator<Item = (u16, &[u8])> {
        self.main.iter().map(|(m, b)| match *m {
            TLM | PLM | PPM | COM => (*m, &[][..]),
            _ => (*m, b.as_slice()),
        })
    }

    /// The tile-parts as the checks see them: not where each starts nor
    /// its length (only whether Psot is 0).
    fn shape_tile_parts(&self) -> impl Iterator<Item = (u16, u32, u8, u8, &[u16])> {
        self.tile_parts.iter().map(|t| {
            (
                t.isot,
                t.psot.min(1),
                t.tpsot,
                t.tnsot,
                t.markers.as_slice(),
            )
        })
    }

    /// Whether `self` and `other` have the same shape: the same codestream
    /// as the checks see it, without what changes from frame to frame of
    /// the same coding ([`Self::shape_main`], [`Self::shape_tile_parts`],
    /// and how many bytes follow EOC: only whether some do). Two frames of
    /// the same shape get the same findings.
    pub fn same_shape(&self, other: &Codestream) -> bool {
        self.siz == other.siz
            && self.trailing.min(1) == other.trailing.min(1)
            && self.main.len() == other.main.len()
            && self.shape_main().eq(other.shape_main())
            && self.tile_parts.len() == other.tile_parts.len()
            && self.shape_tile_parts().eq(other.shape_tile_parts())
    }

    /// A hash of the shape ([`Self::same_shape`]): codestreams of the same
    /// shape hash alike.
    pub fn shape_hash(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.siz.hash(&mut h);
        self.trailing.min(1).hash(&mut h);
        self.main.len().hash(&mut h);
        for m in self.shape_main() {
            m.hash(&mut h);
        }
        self.tile_parts.len().hash(&mut h);
        for t in self.shape_tile_parts() {
            t.hash(&mut h);
        }
        h.finish()
    }

    /// About how many bytes of memory the codestream takes: what
    /// [`crate::validation::read_image_essence`] counts of the codestreams
    /// it keeps.
    pub fn kept_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.siz.components.len() * 3
            + self
                .main
                .iter()
                .map(|(_, b)| std::mem::size_of::<Segment>() + b.len())
                .sum::<usize>()
            + self
                .tile_parts
                .iter()
                .map(|t| std::mem::size_of::<TilePart>() + 2 * t.markers.len())
                .sum::<usize>()
    }

    /// The body of the first main header segment of `marker`.
    pub fn main_segment(&self, marker: u16) -> Option<&[u8]> {
        self.main
            .iter()
            .find(|(m, _)| *m == marker)
            .map(|(_, b)| b.as_slice())
    }

    /// The bodies of every main header segment of `marker`.
    pub fn main_segments(&self, marker: u16) -> impl Iterator<Item = &[u8]> {
        self.main
            .iter()
            .filter(move |(m, _)| *m == marker)
            .map(|(_, b)| b.as_slice())
    }

    /// Whether the main header holds `marker`.
    pub fn in_main(&self, marker: u16) -> bool {
        self.main.iter().any(|(m, _)| *m == marker)
    }

    /// Whether a tile-part header holds `marker`.
    pub fn in_tile_parts(&self, marker: u16) -> bool {
        self.tile_parts.iter().any(|t| t.markers.contains(&marker))
    }

    /// Pcap and the Ccap values of the CAP marker segment (T.800 A.5.2).
    pub fn capabilities(&self) -> Option<(u32, Vec<u16>)> {
        let cap = self.main_segment(CAP)?;
        let pcap = u32::from_be_bytes(cap.get(..4)?.try_into().ok()?);
        let ccap = cap
            .get(4..)?
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes(*c))
            .collect();
        Some((pcap, ccap))
    }

    /// Ccap15, when Pcap15 is set: the Ccap entries are in order of the
    /// set Pcap bits from the most significant (Pcap1) down.
    pub fn ccap15(&self) -> Option<u16> {
        let (pcap, ccap) = self.capabilities()?;
        if pcap & (1 << 17) == 0 {
            return None;
        }
        ccap.get((pcap >> 18).count_ones() as usize).copied()
    }

    /// The number of decomposition levels of the COD marker segment.
    pub fn levels(&self) -> Option<u8> {
        self.main_segment(COD)?.get(5).copied()
    }

    /// The progression order of the COD marker segment.
    pub fn progression(&self) -> Option<u8> {
        self.main_segment(COD)?.get(1).copied()
    }

    /// The multiple component transformation (SGcod.C) of COD.
    pub fn mct(&self) -> Option<u8> {
        self.main_segment(COD)?.get(4).copied()
    }
}

/// Why a codestream could not be read, in a few words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// The bytes are not one codestream.
    Broken(String),
    /// The codestream is past what imferno reads ([`MAX_HEADER_BYTES`],
    /// [`MAX_TILE_PARTS`]): it was not checked.
    Limit(String),
}

fn err<T>(why: impl Into<String>) -> Result<T, ParseError> {
    Err(ParseError::Broken(why.into()))
}

fn limit<T>(why: impl Into<String>) -> Result<T, ParseError> {
    Err(ParseError::Limit(why.into()))
}

/// The bytes of one codestream, as [`parse_with`] reads them: a slice in
/// memory, or a range of a file read a little at a time ([`parse_at`]),
/// so that only the headers of a frame are read, not its tile data.
trait Bytes {
    /// The length of the codestream.
    fn size(&self) -> usize;
    /// Bytes `from..to`; `None` when they are not all in the codestream
    /// (or, for a file, could not be read).
    fn get(&mut self, from: usize, to: usize) -> Option<&[u8]>;
    /// The offset of the first `pattern` at or after `from`.
    fn find(&mut self, from: usize, pattern: [u8; 2]) -> Option<usize>;
}

impl Bytes for &[u8] {
    fn size(&self) -> usize {
        self.len()
    }

    fn get(&mut self, from: usize, to: usize) -> Option<&[u8]> {
        <[u8]>::get(self, from..to)
    }

    fn find(&mut self, from: usize, pattern: [u8; 2]) -> Option<usize> {
        <[u8]>::get(self, from..)?
            .windows(2)
            .position(|w| w == pattern)
            .map(|i| from + i)
    }
}

/// How many bytes a codestream in a file reads at a time: the main header
/// and a tile-part header usually take one read each.
const PAGE: usize = 4096;
/// How many bytes are read at a time while looking for the EOC after a
/// tile-part of Psot 0.
const SCAN: usize = 1 << 20;

/// A codestream of `len` bytes at `at` in the file `r` reads, read a page
/// at a time where it is asked for.
struct InFile<'r, R> {
    r: &'r mut R,
    at: u64,
    len: usize,
    /// The bytes read last, and their offset in the codestream.
    buf: Vec<u8>,
    buf_at: usize,
    /// Why a read failed: the codestream was then not read, which says
    /// nothing about the codestream.
    failed: Option<String>,
}

impl<R: std::io::Read + std::io::Seek> Bytes for InFile<'_, R> {
    fn size(&self) -> usize {
        self.len
    }

    fn get(&mut self, from: usize, to: usize) -> Option<&[u8]> {
        if from > to || to > self.len || self.failed.is_some() {
            return None;
        }
        if from < self.buf_at || to > self.buf_at + self.buf.len() {
            let end = from.saturating_add((to - from).max(PAGE)).min(self.len);
            self.buf.resize(end - from, 0);
            self.buf_at = from;
            let read = self
                .r
                .seek(std::io::SeekFrom::Start(self.at + from as u64))
                .and_then(|_| self.r.read_exact(&mut self.buf));
            if let Err(e) = read {
                self.buf.clear();
                self.failed = Some(format!("the file could not be read: {e}"));
                return None;
            }
        }
        let start = from - self.buf_at;
        self.buf.get(start..start + (to - from))
    }

    fn find(&mut self, from: usize, pattern: [u8; 2]) -> Option<usize> {
        let mut at = from;
        while at + 1 < self.len {
            let to = at.saturating_add(SCAN).min(self.len);
            if let Some(i) = self.get(at, to)?.windows(2).position(|w| w == pattern) {
                return Some(at + i);
            }
            // One byte of overlap, for a pattern across two reads.
            at = to - 1;
        }
        None
    }
}

fn u16_at<B: Bytes + ?Sized>(b: &mut B, i: usize) -> Option<u16> {
    let v = b.get(i, i.checked_add(2)?)?;
    Some(u16::from_be_bytes([v[0], v[1]]))
}

fn u16_in(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

fn u32_in(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

/// A marker segment: the marker and its body (after the length).
type Segment = (u16, Vec<u8>);

/// The marker segments from `at` up to (not including) the first marker
/// in `stop`, and that marker's offset. Every marker in between has a
/// length (T.800 A.1.4), except FF30h to FF3Fh, which have no marker
/// segment parameters (T.800 A.1) and are skipped.
fn segments<B: Bytes + ?Sized>(
    c: &mut B,
    mut at: usize,
    stop: &[u16],
    limit: usize,
) -> Result<(Vec<Segment>, usize), ParseError> {
    let start = at;
    let mut out = Vec::new();
    loop {
        let Some(marker) = u16_at(c, at) else {
            return err(format!("the codestream ends inside a header, at byte {at}"));
        };
        if stop.contains(&marker) {
            return Ok((out, at));
        }
        if marker >> 8 != 0xff || marker < 0xff30 {
            return err(format!(
                "no marker at byte {at} of a header ({marker:04X}h)"
            ));
        }
        if marker <= 0xff3f {
            at += 2;
            if at - start > limit {
                return self::limit(format!("a header is longer than {limit} bytes"));
            }
            continue;
        }
        let Some(len) = u16_at(c, at + 2).map(usize::from) else {
            return err(format!(
                "the codestream ends inside {}",
                marker_name(marker)
            ));
        };
        let Some(body) = (len >= 2).then(|| c.get(at + 4, at + 2 + len)).flatten() else {
            return err(format!(
                "the {} marker segment at byte {at} runs past the end",
                marker_name(marker)
            ));
        };
        out.push((marker, body.to_vec()));
        at += 2 + len;
        if at - start > limit {
            return self::limit(format!("a header is longer than {limit} bytes"));
        }
    }
}

fn read_siz(body: &[u8]) -> Option<Siz> {
    let csiz = usize::from(u16_in(body, 34)?);
    let components = (0..csiz)
        .map(|i| {
            let c = body.get(36 + 3 * i..39 + 3 * i)?;
            Some((c[0], c[1], c[2]))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Siz {
        rsiz: u16_in(body, 0)?,
        xsiz: u32_in(body, 2)?,
        ysiz: u32_in(body, 6)?,
        xosiz: u32_in(body, 10)?,
        yosiz: u32_in(body, 14)?,
        xtsiz: u32_in(body, 18)?,
        ytsiz: u32_in(body, 22)?,
        xtosiz: u32_in(body, 26)?,
        ytosiz: u32_in(body, 30)?,
        components,
    })
}

/// The main header and tile-part headers of the codestream `c`: SOC, the
/// main header up to the first SOT (SIZ first), then each tile-part found
/// by its Psot, up to EOC; at least one tile-part (every tile has one,
/// T.800 A.4.2). A Psot of 0 (the last tile-part runs to EOC) ends the
/// walk at the first EOC marker after its SOD: the tile data holds no
/// marker of FF90h and above (T.800 A.1), so bytes after that EOC are
/// counted in `trailing`.
pub fn parse(c: &[u8]) -> Result<Codestream, ParseError> {
    let mut c = c;
    parse_with(&mut c)
}

/// [`parse`] on the `len` bytes at `at` in the file `r` reads. Only the
/// headers are read, a page at a time: the tile data is skipped by the
/// tile-part lengths, but for a tile-part of Psot 0, whose data is
/// searched for its EOC. A read that fails is imferno's
/// [`ParseError::Limit`], not a fault of the codestream.
pub fn parse_at<R: std::io::Read + std::io::Seek>(
    r: &mut R,
    at: u64,
    len: u64,
) -> Result<Codestream, ParseError> {
    let Ok(len) = usize::try_from(len) else {
        return limit("it is longer than imferno reads");
    };
    let mut c = InFile {
        r,
        at,
        len,
        buf: Vec::new(),
        buf_at: 0,
        failed: None,
    };
    let parsed = parse_with(&mut c);
    match c.failed {
        Some(why) => Err(ParseError::Limit(why)),
        None => parsed,
    }
}

fn parse_with<B: Bytes + ?Sized>(c: &mut B) -> Result<Codestream, ParseError> {
    if u16_at(c, 0) != Some(SOC) {
        return err("it does not start with the SOC marker");
    }
    let (main, mut at) = segments(c, 2, &[SOT, EOC], MAX_HEADER_BYTES)?;
    let siz = match main.first() {
        Some((SIZ, body)) => {
            read_siz(body).ok_or_else(|| ParseError::Broken("SIZ is too short".into()))?
        }
        _ => return err("SIZ is not the first marker segment after SOC"),
    };
    let mut tile_parts = Vec::new();
    loop {
        match u16_at(c, at) {
            Some(SOT) => {}
            Some(EOC) if tile_parts.is_empty() => {
                return err(format!(
                    "the main header ends in EOC at byte {at}: the codestream has no tile-part"
                ))
            }
            Some(EOC) => {
                return Ok(Codestream {
                    siz,
                    main,
                    tile_parts,
                    trailing: c.size() - (at + 2),
                })
            }
            Some(m) => {
                return err(format!(
                    "{} at byte {at}, where a tile-part or EOC should start",
                    marker_name(m)
                ))
            }
            None => return err("the codestream has no EOC marker"),
        }
        if tile_parts.len() >= MAX_TILE_PARTS {
            return limit(format!("it has more than {MAX_TILE_PARTS} tile-parts"));
        }
        let lsot = u16_at(c, at + 2);
        let sot: [u8; 8] = c
            .get(at + 4, at + 12)
            .and_then(|s| s.try_into().ok())
            .filter(|_| lsot == Some(10))
            .ok_or_else(|| {
                ParseError::Broken(format!(
                    "the SOT marker segment at byte {at} is not 10 bytes"
                ))
            })?;
        let isot = u16::from_be_bytes([sot[0], sot[1]]);
        let psot = u32::from_be_bytes([sot[2], sot[3], sot[4], sot[5]]);
        let (header, sod) = segments(c, at + 12, &[SOD], MAX_HEADER_BYTES)?;
        tile_parts.push(TilePart {
            at,
            isot,
            psot,
            tpsot: sot[6],
            tnsot: sot[7],
            markers: header.iter().fold(Vec::new(), |mut kept, (m, _)| {
                if !kept.contains(m) {
                    kept.push(*m);
                }
                kept
            }),
        });
        let next = if psot == 0 {
            // The first EOC after SOD.
            match c.find(sod + 2, EOC.to_be_bytes()) {
                Some(i) => i,
                None => {
                    return err(format!(
                        "the tile-part at byte {at} has Psot 0, and no EOC marker follows it"
                    ))
                }
            }
        } else {
            at.saturating_add(psot as usize)
        };
        if next <= sod || next > c.size() {
            return err(format!(
                "the tile-part at byte {at} has Psot {psot}, which does not end inside the codestream"
            ));
        }
        at = next;
    }
}

/// Whether the picture descriptor `d` (RegXML) is one of JPEG 2000
/// essence: it has a JPEG 2000 Picture Sub Descriptor, or its Picture
/// Essence Coding is a label of the JPEG 2000 node (06.0E.2B.34.04.01.01.xx
/// .04.01.02.02.03.01, ST 422 Tables 3 and 4).
pub fn is_j2k_descriptor(d: &crate::mxf::sadm_track_file::Node) -> bool {
    d.subs_named("JPEG2000SubDescriptor").next().is_some()
        || d.value("PictureCompression")
            .is_some_and(|ul| ul.to_ascii_lowercase().contains(".04010202.0301"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SOC, SIZ (one 16x16 tile, `comps` components of 10 bits), COD (`levels`
    /// levels, `prog` progression), QCD, `extra` main header segments, then
    /// `parts` tile-parts of 4 bytes of data each, and EOC.
    pub(crate) fn sample(prog: u8, levels: u8, parts: u8, extra: &[(u16, &[u8])]) -> Vec<u8> {
        let mut c = vec![0xff, 0x4f, 0xff, 0x51, 0x00, 0x2f, 0x40, 0x00];
        for v in [16u32, 16, 0, 0, 16, 16, 0, 0] {
            c.extend(v.to_be_bytes());
        }
        c.extend([0x00, 0x03]);
        c.extend([9, 1, 1, 9, 1, 1, 9, 1, 1]);
        let mut cod = vec![0x01, prog, 0x00, 0x01, 0x01, levels, 3, 3, 0x40, 0x00, 0x77];
        cod.extend(std::iter::repeat_n(0x88, levels as usize));
        let qcd = [0x22u8, 0x48, 0x00];
        for (m, body) in [(COD, cod.as_slice()), (QCD, &qcd[..])]
            .into_iter()
            .chain(extra.iter().copied())
        {
            c.extend(m.to_be_bytes());
            c.extend((body.len() as u16 + 2).to_be_bytes());
            c.extend(body);
        }
        for i in 0..parts {
            c.extend([0xff, 0x90, 0x00, 0x0a, 0x00, 0x00]);
            c.extend(18u32.to_be_bytes());
            c.extend([i, parts, 0xff, 0x93, 1, 2, 3, 4]);
        }
        c.extend([0xff, 0xd9]);
        c
    }

    /// `c` (a [`sample`]) with the tile-part header of its first
    /// tile-part holding `markers` (empty bodies), Psot grown to match.
    fn with_tile_part_markers(c: &[u8], markers: &[u16]) -> Vec<u8> {
        let sot = c.windows(2).position(|w| w == [0xff, 0x90]).unwrap();
        let mut segs = Vec::new();
        for m in markers {
            segs.extend(m.to_be_bytes());
            segs.extend(2u16.to_be_bytes());
        }
        let psot = u32::from_be_bytes(c[sot + 6..sot + 10].try_into().unwrap());
        let mut out = c[..sot + 6].to_vec();
        out.extend((psot + segs.len() as u32).to_be_bytes());
        out.extend(&c[sot + 10..sot + 12]);
        out.extend(segs);
        out.extend(&c[sot + 12..]);
        out
    }

    #[test]
    fn a_tile_part_keeps_each_marker_once() {
        let c = with_tile_part_markers(&sample(2, 2, 2, &[]), &[PLT, PLT, COM, PLT, PPT]);
        let cs = parse(&c).unwrap();
        assert_eq!(cs.tile_parts[0].markers, [PLT, COM, PPT]);
        assert!(cs.tile_parts[1].markers.is_empty());
        // Frames whose tile-parts repeat a marker more or less often are
        // of the same shape.
        let fewer = parse(&with_tile_part_markers(
            &sample(2, 2, 2, &[]),
            &[PLT, COM, PPT],
        ))
        .unwrap();
        assert!(cs.same_shape(&fewer));
        assert_eq!(cs.shape_hash(), fewer.shape_hash());
    }

    #[test]
    fn the_shape_keeps_only_whether_bytes_follow_eoc() {
        let c = sample(2, 2, 3, &[(TLM, &[0, 0x50])]);
        let padded = |n: usize| parse(&[c.clone(), vec![0; n]].concat()).unwrap();
        let (three, seven, none) = (padded(3), padded(7), padded(0));
        assert_eq!((three.trailing, seven.trailing), (3, 7));
        assert!(three.same_shape(&seven));
        assert_eq!(three.shape_hash(), seven.shape_hash());
        assert!(!three.same_shape(&none));
        // What changes from frame to frame of one coding: the body of
        // TLM, and Psot (but whether it is 0).
        let other_tlm = parse(&sample(2, 2, 3, &[(TLM, &[0, 0x51])])).unwrap();
        assert!(none.same_shape(&other_tlm));
        assert_eq!(none.shape_hash(), other_tlm.shape_hash());
        let more_levels = parse(&sample(2, 3, 3, &[(TLM, &[0, 0x50])])).unwrap();
        assert!(!none.same_shape(&more_levels));
    }

    #[test]
    fn main_header_and_tile_parts_are_read() {
        let c = sample(2, 2, 3, &[(TLM, &[0, 0x50])]);
        let cs = parse(&c).unwrap();
        assert_eq!(cs.siz.xsiz, 16);
        assert_eq!(cs.siz.rsiz, 0x4000);
        assert_eq!(cs.siz.components.len(), 3);
        assert_eq!(cs.siz.bit_depth(0), Some(10));
        assert_eq!(cs.levels(), Some(2));
        assert_eq!(cs.progression(), Some(2));
        assert!(cs.in_main(TLM));
        assert_eq!(cs.tile_parts.len(), 3);
        assert_eq!(cs.tile_parts[2].tpsot, 2);
        assert_eq!(cs.trailing, 0);
    }

    #[test]
    fn a_codestream_in_a_file_reads_as_in_memory() {
        // Tile data larger than a page, and a last tile-part of Psot 0
        // whose EOC is past the first scan's page.
        let mut c = sample(2, 2, 2, &[(TLM, &[0, 0x50])]);
        let sot = c.windows(2).rposition(|w| w == [0xff, 0x90]).unwrap();
        c.truncate(c.len() - 2 - 4);
        c[sot + 6..sot + 10].copy_from_slice(&[0, 0, 0, 0]);
        c.extend(std::iter::repeat_n(0x11, 3 * PAGE));
        c.extend([0xff, 0xd9, 7, 7]);
        let mut file = vec![0xaa; 100];
        file.extend(&c);
        file.extend([0xbb; 50]);
        let mut r = std::io::Cursor::new(file);
        let in_file = parse_at(&mut r, 100, c.len() as u64).unwrap();
        assert_eq!(in_file, parse(&c).unwrap());
        assert_eq!(in_file.trailing, 2);
        // A length past the end of the file is a read that fails: imferno's
        // limit, not a broken codestream.
        assert!(matches!(
            parse_at(&mut r, 100, c.len() as u64 + 1000),
            Err(ParseError::Limit(_))
        ));
    }

    #[test]
    fn capabilities_are_read() {
        let c = sample(2, 1, 1, &[(CAP, &[0x00, 0x02, 0x00, 0x00, 0x00, 0x23])]);
        let cs = parse(&c).unwrap();
        assert_eq!(cs.ccap15(), Some(0x23));
    }

    #[test]
    fn bytes_after_eoc_are_counted() {
        let mut c = sample(2, 1, 1, &[]);
        c.extend([0, 0, 0]);
        assert_eq!(parse(&c).unwrap().trailing, 3);
    }

    #[test]
    fn broken_codestreams_are_errors() {
        assert!(parse(b"\x00\x00").is_err());
        let c = sample(2, 1, 1, &[]);
        // Cut inside the tile-part.
        assert!(parse(&c[..c.len() - 5]).is_err());
        // No SIZ first.
        let mut d = c.clone();
        d[3] = 0x52;
        assert!(parse(&d).is_err());
        // No tile-part: SOC SIZ COD QCD EOC.
        let none = sample(2, 1, 0, &[]);
        assert!(matches!(parse(&none), Err(ParseError::Broken(_))));
    }

    #[test]
    fn markers_without_a_length_are_skipped() {
        // FF30h after QCD, then the tile-part.
        let mut c = sample(2, 1, 1, &[]);
        let sot = c.windows(2).position(|w| w == [0xff, 0x90]).unwrap();
        c.splice(sot..sot, [0xff, 0x30]);
        let cs = parse(&c).unwrap();
        assert_eq!(cs.tile_parts.len(), 1);
        assert!(!cs.in_main(0xff30));
    }

    #[test]
    fn a_psot_of_zero_runs_to_the_first_eoc() {
        let mut c = sample(2, 1, 1, &[]);
        let sot = c.windows(2).position(|w| w == [0xff, 0x90]).unwrap();
        c[sot + 6..sot + 10].copy_from_slice(&[0, 0, 0, 0]);
        assert_eq!(parse(&c).unwrap().trailing, 0);
        c.extend([0, 0, 0]);
        assert_eq!(parse(&c).unwrap().trailing, 3);
        // No EOC at all.
        let end = c.len() - 5;
        assert!(matches!(parse(&c[..end]), Err(ParseError::Broken(_))));
    }

    #[test]
    fn imferno_limits_are_not_faults_of_the_codestream() {
        // MAX_TILE_PARTS + 1 tile-parts.
        let mut c = sample(2, 1, 0, &[]);
        c.truncate(c.len() - 2);
        for i in 0..=MAX_TILE_PARTS {
            c.extend([0xff, 0x90, 0x00, 0x0a]);
            c.extend(((i / 255) as u16).to_be_bytes());
            c.extend(14u32.to_be_bytes());
            c.extend([(i % 255) as u8, 0, 0xff, 0x93]);
        }
        c.extend([0xff, 0xd9]);
        assert!(matches!(parse(&c), Err(ParseError::Limit(_))));
        // A main header over MAX_HEADER_BYTES: COM segments of 64 KiB.
        let com = vec![0u8; 65_000];
        let extra: Vec<(u16, &[u8])> = (0..17).map(|_| (COM, com.as_slice())).collect();
        assert!(matches!(
            parse(&sample(2, 1, 1, &extra)),
            Err(ParseError::Limit(_))
        ));
    }
}
