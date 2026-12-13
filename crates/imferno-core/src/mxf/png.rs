//! PNG datastreams (ISO/IEC 15948:2003, the same text as the W3C PNG
//! Specification, Second Edition): the signature, the chunk layout, the
//! image header, and a conformance check of a whole datastream.
//!
//! Used by the timed text image checks ([`crate::mxf::ttml`]: ST 2067-2
//! 2013/2016 §5.4.5 through ST 2052-1, and IMSC) and by the ACES Target
//! Frame checks ([`crate::mxf::aces`], which read only the chunk headers
//! and the image header that ST 2067-50 Annex B constrains).

use miniz_oxide::inflate::core::{decompress, inflate_flags, DecompressorOxide};
use miniz_oxide::inflate::TINFLStatus;

/// The PNG signature (§5.2).
pub const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// Most problems reported for one datastream.
const MAX_PROBLEMS: usize = 8;
/// Most chunks walked in one datastream.
const MAX_CHUNKS: usize = 100_000;
/// Most bytes of image data inflated for one datastream. A legal IHDR can
/// give gigabytes of filtered image data; past this budget inflating stops
/// and the image data is not checked to its end.
const INFLATE_BUDGET: u128 = 1 << 30;
/// Most bytes inflated, all together, from the zlib datastreams of the
/// iCCP, zTXt and iTXt chunks of one datastream (§10.3); a datastream that
/// would take more is not inflated past it.
const TEXT_INFLATE_BUDGET: usize = 16 << 20;
/// Longest scanline, in bytes without its filter type byte, that is
/// unfiltered to read the palette indices of an indexed-colour image.
const INDEX_ROW_LIMIT: u64 = 16 << 20;

/// The CRC-32 of PNG chunks (§5.5: ISO 3309, reflected polynomial
/// edb88320, initialised to all ones and inverted at the end).
pub fn crc32(data: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut t = [0u32; 256];
        let mut n = 0;
        while n < 256 {
            let mut c = n as u32;
            let mut k = 0;
            while k < 8 {
                c = if c & 1 != 0 {
                    0xedb8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
                k += 1;
            }
            t[n] = c;
            n += 1;
        }
        t
    };
    !data.iter().fold(!0u32, |c, &b| {
        TABLE[((c ^ u32::from(b)) & 0xff) as usize] ^ (c >> 8)
    })
}

/// The length and type of the chunk whose first eight bytes are `head`
/// (§5.3: a four-byte big-endian length, then the four-byte type).
pub fn chunk_header(head: &[u8]) -> Option<(u32, [u8; 4])> {
    let h = head.get(..8)?;
    Some((
        u32::from_be_bytes([h[0], h[1], h[2], h[3]]),
        [h[4], h[5], h[6], h[7]],
    ))
}

/// The fields of an IHDR chunk (§11.2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ihdr {
    pub width: u32,
    pub height: u32,
    pub bit_depth: u8,
    pub colour_type: u8,
    pub compression: u8,
    pub filter: u8,
    pub interlace: u8,
}

/// A fault in the fields of an IHDR chunk (§11.2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IhdrFault {
    /// A width or height of zero or over 2^31 - 1.
    Size,
    /// A bit depth Table 11.1 does not allow for the colour type (an
    /// unknown colour type included).
    DepthForColour,
    /// A compression method other than 0.
    Compression,
    /// A filter method other than 0.
    Filter,
    /// An interlace method other than 0 and 1.
    Interlace,
}

/// What is wrong with one chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkFault {
    /// The CRC does not match the type and data (§5.5).
    Crc,
    /// The length is over 2^31 - 1 (§5.3), or IHDR is not 13 bytes.
    Length,
    /// The datastream ends inside the chunk.
    Truncated,
    /// The type is not four letters, or its third letter is lowercase
    /// (§5.4).
    Type,
    /// The chunk is out of the order Table 5.3 gives.
    Order,
    /// The chunk appears more often than Table 5.3 allows.
    Count,
    /// The chunk's data breaks its own definition (a PLTE that is not a
    /// whole number of entries, an IEND with data).
    Content,
}

/// What a [`Problem`] is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    /// The PNG signature (§5.2).
    Signature,
    /// The datastream as a whole: no IHDR first, no IEND, bytes after IEND.
    Layout,
    /// A field of the IHDR chunk (§11.2.2).
    Ihdr(IhdrFault),
    /// One chunk; `relative_to` is the chunk type an order fault is
    /// measured against (PLTE for "goes before PLTE", IDAT for "goes
    /// before the image data").
    Chunk {
        kind: [u8; 4],
        fault: ChunkFault,
        relative_to: Option<[u8; 4]>,
    },
    /// PLTE and the colour type (§11.2.3): a palette missing, not
    /// allowed, or larger than the bit depth can index.
    Palette,
    /// A tRNS chunk the colour type does not allow (§11.3.2.1).
    Transparency,
    /// The image data: IDAT missing, or its zlib datastream (§10, §9.2).
    ImageData,
}

/// One thing that makes a datastream not a conforming PNG datastream:
/// what it is about, and a phrase that follows "the resource ...".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub subject: Subject,
    pub text: String,
}

impl Ihdr {
    /// The fields of the 13 data bytes of an IHDR chunk.
    pub fn parse(d: &[u8]) -> Option<Ihdr> {
        let d = d.get(..13)?;
        Some(Ihdr {
            width: u32::from_be_bytes([d[0], d[1], d[2], d[3]]),
            height: u32::from_be_bytes([d[4], d[5], d[6], d[7]]),
            bit_depth: d[8],
            colour_type: d[9],
            compression: d[10],
            filter: d[11],
            interlace: d[12],
        })
    }

    /// Every fault in these fields, each with a phrase that follows "the
    /// resource" (empty when there is none): §11.2.2 asks a width and
    /// height that are not zero (and, as PNG four-byte unsigned integers,
    /// at most 2^31 - 1, §7.1), a bit depth Table 11.1 allows for the
    /// colour type, compression method 0, filter method 0 and interlace
    /// method 0 or 1 (§8.2).
    pub fn faults(&self) -> Vec<(IhdrFault, String)> {
        let Ihdr {
            width,
            height,
            bit_depth: depth,
            colour_type: colour,
            compression,
            filter,
            interlace,
        } = *self;
        let depths: &[u8] = match colour {
            0 => &[1, 2, 4, 8, 16],
            3 => &[1, 2, 4, 8],
            2 | 4 | 6 => &[8, 16],
            _ => &[],
        };
        let mut out = Vec::new();
        if width == 0 || height == 0 || width > i32::MAX as u32 || height > i32::MAX as u32 {
            out.push((
                IhdrFault::Size,
                format!("has an IHDR size of {width} x {height}"),
            ));
        }
        if !depths.contains(&depth) {
            out.push((
                IhdrFault::DepthForColour,
                format!("has IHDR colour type {colour} with bit depth {depth}, which PNG does not allow"),
            ));
        }
        if compression != 0 {
            out.push((
                IhdrFault::Compression,
                format!("has IHDR compression method {compression}; PNG defines only 0"),
            ));
        }
        if filter != 0 {
            out.push((
                IhdrFault::Filter,
                format!("has IHDR filter method {filter}; PNG defines only 0"),
            ));
        }
        if interlace > 1 {
            out.push((
                IhdrFault::Interlace,
                format!("has IHDR interlace method {interlace}; PNG defines 0 and 1"),
            ));
        }
        out
    }

    /// Bits per pixel: samples per pixel (§6.1) times the bit depth.
    fn bits_per_pixel(&self) -> u64 {
        let samples = match self.colour_type {
            2 => 3,
            4 => 2,
            6 => 4,
            _ => 1,
        };
        samples * u64::from(self.bit_depth)
    }

    /// The (width, height) of each reduced image (§8.2): one for interlace
    /// method 0, seven Adam7 passes (some perhaps empty) for method 1.
    fn reduced_images(&self) -> Vec<(u64, u64)> {
        let (w, h) = (u64::from(self.width), u64::from(self.height));
        if self.interlace == 0 {
            return vec![(w, h)];
        }
        // (x start, y start, x step, y step) of the seven passes.
        const PASSES: [(u64, u64, u64, u64); 7] = [
            (0, 0, 8, 8),
            (4, 0, 8, 8),
            (0, 4, 4, 8),
            (2, 0, 4, 4),
            (0, 2, 2, 4),
            (1, 0, 2, 2),
            (0, 1, 1, 2),
        ];
        PASSES
            .iter()
            .map(|&(x0, y0, dx, dy)| {
                let n =
                    |size: u64, start: u64, step: u64| size.saturating_sub(start).div_ceil(step);
                (n(w, x0, dx), n(h, y0, dy))
            })
            .collect()
    }

    /// The bytes of one scanline of a reduced image `width` pixels wide,
    /// without its filter type byte (§7.2: scanlines start on a byte
    /// boundary).
    fn row_bytes(&self, width: u64) -> u64 {
        (width * self.bits_per_pixel()).div_ceil(8)
    }

    /// The size of the filtered image data (§7.3, §9.1): each scanline of
    /// each non-empty reduced image, one filter type byte plus its bytes.
    pub fn filtered_size(&self) -> u128 {
        self.reduced_images()
            .iter()
            .filter(|(w, h)| *w > 0 && *h > 0)
            .map(|&(w, h)| u128::from(h) * (1 + u128::from(self.row_bytes(w))))
            .sum()
    }
}

/// The ordering constraints of Table 5.3 on an ancillary chunk: whether
/// more than one may appear, whether it goes before PLTE, after PLTE,
/// and before the first IDAT.
fn ancillary_rule(kind: &[u8; 4]) -> Option<(bool, bool, bool, bool)> {
    // (multiple, before PLTE, after PLTE, before IDAT)
    Some(match kind {
        b"cHRM" | b"gAMA" | b"iCCP" | b"sBIT" | b"sRGB" => (false, true, false, true),
        b"bKGD" | b"hIST" | b"tRNS" => (false, false, true, true),
        b"pHYs" => (false, false, false, true),
        b"sPLT" => (true, false, false, true),
        b"tIME" => (false, false, false, false),
        b"iTXt" | b"tEXt" | b"zTXt" => (true, false, false, false),
        _ => return None,
    })
}

/// The bit of `kind` in the set of chunk types already seen: PLTE and the
/// ancillary chunks of Table 5.3, the only types looked up.
fn seen_bit(kind: &[u8; 4]) -> Option<u16> {
    const KINDS: [&[u8; 4]; 15] = [
        b"PLTE", b"cHRM", b"gAMA", b"iCCP", b"sBIT", b"sRGB", b"bKGD", b"hIST", b"tRNS", b"pHYs",
        b"sPLT", b"tIME", b"iTXt", b"tEXt", b"zTXt",
    ];
    KINDS.iter().position(|k| *k == kind).map(|i| 1 << i)
}

/// Whether `kind` is in the set `seen` (see [`seen_bit`]).
fn was_seen(seen: u16, kind: &[u8; 4]) -> bool {
    seen_bit(kind).is_some_and(|b| seen & b != 0)
}

fn name(kind: &[u8; 4]) -> String {
    if kind.iter().all(u8::is_ascii_alphabetic) {
        String::from_utf8_lossy(kind).into_owned()
    } else {
        format!(
            "0x{}",
            kind.iter().map(|b| format!("{b:02x}")).collect::<String>()
        )
    }
}

/// What makes `bytes` not a conforming PNG datastream (§15.2.1), in plain
/// phrases that follow "the resource ..." (empty when nothing does).
/// `complete` says `bytes` holds the whole resource; when it does not,
/// running out of bytes is not reported and the image data is not
/// inflated.
///
/// Checked: the signature (§5.2); the chunk layout (§5.3: a length of at
/// most 2^31 - 1, a type of ISO 646 letters with an uppercase third
/// letter, §5.4, and a CRC over type and data, §5.5); IHDR first and once,
/// with valid fields (§11.2.2); the ordering and multiplicity of Table 5.3
/// for the critical chunks and the ancillary chunks it lists; PLTE where
/// the colour type asks for it or forbids it, with 1 to 256 entries and
/// no more than the bit depth can index (§11.2.3); IDAT present and
/// consecutive (§11.2.4); IEND last, empty and followed by nothing
/// (§11.2.5, §15.2.1); no tRNS for colour types 4 and 6 (§11.3.2.1); and
/// the image data: the concatenated IDAT data is
/// one zlib datastream with method 8, a window of at most 32768 bytes and
/// no preset dictionary (§10.1), which inflates, with a matching check
/// value, to exactly the filtered size the header gives (one filter type
/// byte per scanline of each reduced image), each filter type 0 to 4
/// (§9.2). Image data that inflates past [`INFLATE_BUDGET`] is not
/// checked to its end. When `bytes` is not complete, the image data is
/// inflated only when a chunk after the IDAT chunks starts within it.
///
/// The field values of the ancillary chunks of §11.3 are checked where the
/// text states them as a requirement, an error or a limit (see
/// [`field_problems`]), and, for an indexed-colour image, the palette
/// index of each pixel is checked to be within the palette (§11.2.3: "any
/// out-of-range pixel value found in the image data is an error"), and
/// each hIST entry of a palette index the pixels use to be nonzero
/// (§11.3.5.2). Those take unfiltering the image data (§9.2); scanlines
/// over [`INDEX_ROW_LIMIT`] bytes are not unfiltered. Not checked: the
/// pixels themselves (their sample values, whatever they show).
///
/// A chunk with a wrong CRC is reported as such and its fields are not
/// read.
pub fn problems(bytes: &[u8], complete: bool) -> Vec<String> {
    check(bytes, complete).into_iter().map(|p| p.text).collect()
}

/// [`problems`], each with what it is about, so a caller can leave out
/// what it reports otherwise.
pub fn check(bytes: &[u8], complete: bool) -> Vec<Problem> {
    let mut out: Vec<Problem> = Vec::new();
    if !bytes.starts_with(&SIGNATURE) {
        if bytes.len() < 8 && SIGNATURE.starts_with(bytes) && !complete {
            return out;
        }
        out.push(Problem {
            subject: Subject::Signature,
            text: format!(
                "starts with {} instead of the PNG signature 89504e470d0a1a0a",
                bytes
                    .iter()
                    .take(8)
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
            ),
        });
        return out;
    }
    let push = |out: &mut Vec<Problem>, subject: Subject, text: String| {
        if out.len() < MAX_PROBLEMS {
            out.push(Problem { subject, text });
        }
    };
    let chunk = |kind: [u8; 4], fault: ChunkFault, relative_to: Option<&[u8; 4]>| Subject::Chunk {
        kind,
        fault,
        relative_to: relative_to.copied(),
    };
    let mut ihdr: Option<Ihdr> = None;
    let mut ihdr_ok = false;
    let mut ihdr_seen = false;
    let mut seen: u16 = 0;
    let mut anc = Ancillary::default();
    let mut plte: Option<usize> = None;
    let (mut idat_started, mut idat_ended, mut iend) = (false, false, false);
    // A chunk header after the IDAT chunks was read: the image data ends
    // within `bytes`.
    let mut idat_done = false;
    let mut idat: Vec<&[u8]> = Vec::new();
    let mut walked = false;
    let mut at = 8usize;
    for index in 0..MAX_CHUNKS {
        if iend {
            if at < bytes.len() {
                push(
                    &mut out,
                    Subject::Layout,
                    format!(
                        "has {} bytes after its IEND chunk; nothing may follow IEND",
                        bytes.len() - at
                    ),
                );
            }
            walked = true;
            break;
        }
        let Some((len, kind)) = bytes.get(at..).and_then(chunk_header) else {
            if complete {
                push(
                    &mut out,
                    Subject::Layout,
                    if index == 0 {
                        "ends after the signature, without an IHDR chunk".to_string()
                    } else {
                        format!("ends at byte {} without an IEND chunk", bytes.len())
                    },
                );
            }
            break;
        };
        let k = name(&kind);
        if idat_started && &kind != b"IDAT" {
            idat_done = true;
        }
        if len > i32::MAX as u32 {
            push(
                &mut out,
                chunk(kind, ChunkFault::Length, None),
                format!("has chunk {k} at byte {at}, whose length {len} is over 2^31 - 1"),
            );
            break;
        }
        // The header is in `bytes`, so `at + 8` is at most its length.
        let data_at = at + 8;
        let Some((end, data)) = data_at
            .checked_add(len as usize)
            .and_then(|end| Some((end, bytes.get(data_at..end)?)))
        else {
            if complete {
                push(
                    &mut out,
                    chunk(kind, ChunkFault::Truncated, None),
                    format!(
                        "is cut short: its chunk {k} at byte {at} is {len} bytes long but the resource ends {} bytes later",
                        bytes.len() - data_at
                    ),
                );
            }
            break;
        };
        let Some((crc_end, stored)) = end
            .checked_add(4)
            .and_then(|crc_end| Some((crc_end, bytes.get(end..crc_end)?)))
        else {
            if complete {
                push(
                    &mut out,
                    chunk(kind, ChunkFault::Truncated, None),
                    format!("is cut short: its chunk {k} at byte {at} has no CRC"),
                );
            }
            break;
        };
        if !kind.iter().all(u8::is_ascii_alphabetic) {
            push(
                &mut out,
                chunk(kind, ChunkFault::Type, None),
                format!("has a chunk at byte {at} whose type {k} is not four letters"),
            );
        } else if kind[2].is_ascii_lowercase() {
            push(
                &mut out,
                chunk(kind, ChunkFault::Type, None),
                format!("has chunk {k} at byte {at}, whose third letter is lowercase, which this version of PNG reserves"),
            );
        }
        let stored = u32::from_be_bytes([stored[0], stored[1], stored[2], stored[3]]);
        let computed = crc32(&bytes[at + 4..end]);
        let crc_ok = stored == computed;
        if !crc_ok {
            push(
                &mut out,
                chunk(kind, ChunkFault::Crc, None),
                format!(
                    "has chunk {k} at byte {at}, whose CRC is {stored:08x}; its type and data give {computed:08x}"
                ),
            );
        }
        // Ordering (Table 5.3) and the critical chunks (§11.2).
        let first = index == 0;
        if first && &kind != b"IHDR" {
            push(
                &mut out,
                Subject::Layout,
                format!("does not start with an IHDR chunk (its first chunk is {k})"),
            );
        }
        if &kind != b"IDAT" && idat_started {
            idat_ended = true;
        }
        match &kind {
            b"IHDR" => {
                if ihdr_seen {
                    push(
                        &mut out,
                        chunk(kind, ChunkFault::Count, None),
                        format!("has another IHDR chunk at byte {at}"),
                    );
                } else if !first {
                    push(
                        &mut out,
                        chunk(kind, ChunkFault::Order, None),
                        format!("has its IHDR chunk at byte {at}, not first"),
                    );
                } else if len != 13 {
                    push(
                        &mut out,
                        chunk(kind, ChunkFault::Length, None),
                        format!("has an IHDR chunk of {len} bytes; it has 13"),
                    );
                } else {
                    let h = Ihdr::parse(data);
                    let faults = h.map(|h| h.faults()).unwrap_or_default();
                    ihdr_ok = h.is_some() && faults.is_empty();
                    for (fault, why) in faults {
                        push(&mut out, Subject::Ihdr(fault), why);
                    }
                    ihdr = h;
                }
                ihdr_seen = true;
            }
            b"PLTE" => {
                if plte.is_some() {
                    push(
                        &mut out,
                        chunk(kind, ChunkFault::Count, None),
                        format!("has a second PLTE chunk at byte {at}"),
                    );
                }
                if idat_started {
                    push(
                        &mut out,
                        chunk(kind, ChunkFault::Order, Some(b"IDAT")),
                        format!("has its PLTE chunk at byte {at} after the image data"),
                    );
                }
                for later in [b"bKGD", b"hIST", b"tRNS"] {
                    if was_seen(seen, later) {
                        push(
                            &mut out,
                            chunk(*later, ChunkFault::Order, Some(b"PLTE")),
                            format!("has its {} chunk before PLTE; it goes after", name(later)),
                        );
                    }
                }
                if len % 3 != 0 || len == 0 || len > 768 {
                    push(
                        &mut out,
                        chunk(kind, ChunkFault::Content, None),
                        format!(
                            "has a PLTE chunk of {len} bytes; a palette has 1 to 256 entries of 3 bytes"
                        ),
                    );
                }
                plte.get_or_insert(len as usize / 3);
            }
            b"IDAT" => {
                if idat_ended {
                    push(
                        &mut out,
                        chunk(kind, ChunkFault::Order, None),
                        format!("has an IDAT chunk at byte {at} after other chunks that follow the image data; IDAT chunks are consecutive"),
                    );
                    idat_ended = false;
                }
                idat_started = true;
                idat.push(data);
            }
            b"IEND" => {
                if len != 0 {
                    push(
                        &mut out,
                        chunk(kind, ChunkFault::Content, None),
                        format!("has an IEND chunk with {len} bytes of data; it has none"),
                    );
                }
                iend = true;
            }
            _ => {
                if let Some((multiple, before_plte, _, before_idat)) = ancillary_rule(&kind) {
                    if !multiple && was_seen(seen, &kind) {
                        push(
                            &mut out,
                            chunk(kind, ChunkFault::Count, None),
                            format!("has a second {k} chunk at byte {at}; PNG allows one"),
                        );
                    }
                    if before_plte && plte.is_some() {
                        push(
                            &mut out,
                            chunk(kind, ChunkFault::Order, Some(b"PLTE")),
                            format!("has its {k} chunk at byte {at} after PLTE; it goes before"),
                        );
                    }
                    if before_idat && idat_started {
                        push(
                            &mut out,
                            chunk(kind, ChunkFault::Order, Some(b"IDAT")),
                            format!(
                                "has its {k} chunk at byte {at} after the image data; it goes before"
                            ),
                        );
                    }
                    if crc_ok {
                        let h = ihdr.filter(|_| ihdr_ok);
                        for (relative_to, why) in field_problems(&kind, data, h, plte, &mut anc) {
                            push(
                                &mut out,
                                chunk(kind, ChunkFault::Content, relative_to.as_ref()),
                                format!("has a {k} chunk at byte {at} {why}"),
                            );
                        }
                    }
                }
            }
        }
        seen |= seen_bit(&kind).unwrap_or(0);
        at = crc_end;
    }
    // hIST (§11.3.5.2): only with PLTE, one entry per palette entry.
    let hist = anc.hist.take().and_then(|hist| match plte {
        None if walked => {
            push(
                &mut out,
                chunk(*b"hIST", ChunkFault::Content, Some(b"PLTE")),
                "has a hIST chunk without a PLTE chunk; hIST appears only with PLTE".to_string(),
            );
            None
        }
        Some(n) if hist.len() != n => {
            push(
                &mut out,
                chunk(*b"hIST", ChunkFault::Content, Some(b"PLTE")),
                format!(
                    "has a hIST chunk of {} entries for {n} palette entries; it has exactly one per entry",
                    hist.len()
                ),
            );
            None
        }
        Some(_) => Some(hist),
        None => None,
    });
    let Some(h) = ihdr.filter(|_| ihdr_ok) else {
        return out;
    };
    // PLTE and the colour type (§11.2.3, Table 11.1).
    match (h.colour_type, plte) {
        (3, None) if walked => push(
            &mut out,
            Subject::Palette,
            "is an indexed-colour image without a PLTE chunk".to_string(),
        ),
        (0 | 4, Some(_)) => push(
            &mut out,
            Subject::Palette,
            format!(
                "has a PLTE chunk, which colour type {} does not allow",
                h.colour_type
            ),
        ),
        (3, Some(n)) if n > 1 << h.bit_depth => push(
            &mut out,
            Subject::Palette,
            format!(
                "has {n} palette entries; bit depth {} can index {}",
                h.bit_depth,
                1u32 << h.bit_depth
            ),
        ),
        _ => {}
    }
    // tRNS (§11.3.2.1): colour types 4 and 6 carry a full alpha channel.
    if matches!(h.colour_type, 4 | 6) && was_seen(seen, b"tRNS") {
        push(
            &mut out,
            Subject::Transparency,
            format!(
                "has a tRNS chunk, which colour type {} does not allow (it has an alpha channel)",
                h.colour_type
            ),
        );
    }
    if walked && idat.is_empty() {
        push(
            &mut out,
            Subject::ImageData,
            "has no IDAT chunk".to_string(),
        );
        return out;
    }
    if !(walked || idat_done) || idat.is_empty() {
        return out;
    }
    // The palette indices (§11.2.3) and the hIST entries they use
    // (§11.3.5.2), when a palette has fewer entries than the bit depth can
    // index or a hIST chunk is there to compare.
    let mut scan = match plte {
        Some(n) if h.colour_type == 3 && (n < 1 << h.bit_depth || hist.is_some()) => {
            IndexScan::new(&h, n)
        }
        _ => None,
    };
    if let Some(why) = image_data_problem(&h, &idat, INFLATE_BUDGET, scan.as_mut()) {
        push(&mut out, Subject::ImageData, why);
    }
    if let Some(scan) = scan {
        if let Some((index, x, y)) = scan.first_bad {
            push(
                &mut out,
                Subject::Palette,
                format!(
                    "has {} pixel{} whose palette index is past its {} PLTE entries (the first, index {index}, at x {x}, y {y}); an out-of-range index is an error",
                    scan.bad,
                    if scan.bad == 1 { "" } else { "s" },
                    scan.entries
                ),
            );
        }
        if let (true, Some(hist)) = (scan.done, hist) {
            let zero: Vec<usize> = (0..hist.len())
                .filter(|&i| scan.used[i] && hist[i] == 0)
                .collect();
            if let Some(first) = zero.first() {
                push(
                    &mut out,
                    chunk(*b"hIST", ChunkFault::Content, None),
                    format!(
                        "has a hIST chunk with an entry of 0 for {} palette ind{} the pixels use (the first, index {first}); an entry is nonzero when any pixel has that colour",
                        zero.len(),
                        if zero.len() == 1 { "ex" } else { "ices" }
                    ),
                );
            }
        }
    }
    out
}

/// What is wrong with the zlib header `cmf`, `flg` (RFC 1950 §2.2) as
/// §10.1 constrains it, as a phrase that follows "whose".
fn zlib_header_problem(cmf: u8, flg: u8) -> Option<String> {
    if cmf & 0x0f != 8 || cmf >> 4 > 7 {
        return Some(format!(
            "zlib header {cmf:02x}{flg:02x} gives compression method {} and a window of 2^{} bytes; PNG asks method 8 (deflate) with a window of at most 32768 bytes",
            cmf & 0x0f,
            (cmf >> 4) + 8
        ));
    }
    if ((u16::from(cmf) << 8) | u16::from(flg)) % 31 != 0 {
        return Some(format!(
            "zlib header {cmf:02x}{flg:02x} fails its check bits"
        ));
    }
    if flg & 0x20 != 0 {
        return Some("zlib header asks for a preset dictionary, which PNG does not allow".into());
    }
    None
}

/// What is wrong with the image data, the concatenated IDAT data `idat`
/// of an image with header `h` (§10.1, §10.2, §9.2), or `None`. Inflating
/// stops, with nothing reported but a bad filter type already found, once
/// `budget` bytes have come out. The inflated bytes are also fed to
/// `scan`, which reads the palette indices.
fn image_data_problem(
    h: &Ihdr,
    idat: &[&[u8]],
    budget: u128,
    mut scan: Option<&mut IndexScan>,
) -> Option<String> {
    let size: usize = idat.iter().map(|d| d.len()).sum();
    let mut head = idat.iter().flat_map(|d| d.iter().copied());
    let (Some(cmf), Some(flg)) = (head.next(), head.next()) else {
        return Some(format!(
            "has {size} bytes of image data, too few for a zlib datastream"
        ));
    };
    if let Some(why) = zlib_header_problem(cmf, flg) {
        return Some(format!("has image data whose {why}"));
    }
    let expected = h.filtered_size();
    let bad_filter_problem = |(b, at): (u8, u128)| {
        format!(
            "has a scanline whose filter type is {b} (at byte {at} of the inflated image data); filter method 0 defines types 0 to 4"
        )
    };
    // Inflated into a 32 KiB ring (the largest window §10.1 allows), so
    // the image is never held whole; the filter type byte at the start of
    // each scanline is checked as the bytes come out. The IDAT data is fed
    // chunk by chunk, never copied into one buffer.
    let rows: Vec<(u64, u64)> = h
        .reduced_images()
        .into_iter()
        .filter(|(w, ht)| *w > 0 && *ht > 0)
        .map(|(w, ht)| (ht, 1 + h.row_bytes(w)))
        .collect();
    let mut pass = 0usize;
    let mut row_in_pass = 0u64;
    let mut next_row_at: u128 = 0;
    let mut bad_filter: Option<(u8, u128)> = None;
    let mut ring = vec![0u8; 32 * 1024];
    let mask = ring.len() - 1;
    let mut d = Box::<DecompressorOxide>::default();
    let mut out_pos = 0usize;
    let mut total: u128 = 0;
    // Bytes of image data after the end of the zlib datastream.
    let mut trailing: Option<usize> = None;
    'slices: for (i, slice) in idat.iter().enumerate() {
        let last = i + 1 == idat.len();
        let mut flags =
            inflate_flags::TINFL_FLAG_PARSE_ZLIB_HEADER | inflate_flags::TINFL_FLAG_COMPUTE_ADLER32;
        if !last {
            flags |= inflate_flags::TINFL_FLAG_HAS_MORE_INPUT;
        }
        let mut in_pos = 0usize;
        loop {
            let (status, used, written) =
                decompress(&mut d, &slice[in_pos..], &mut ring, out_pos, flags);
            in_pos += used;
            // The bytes written, at out_pos..out_pos + written of the ring.
            let start = total;
            total += written as u128;
            if let Some(scan) = scan.as_deref_mut() {
                for j in 0..written {
                    scan.feed(ring[(out_pos + j) & mask]);
                }
            }
            while bad_filter.is_none() && pass < rows.len() && next_row_at < total {
                let b = ring[(out_pos + (next_row_at - start) as usize) & mask];
                if b > 4 {
                    bad_filter = Some((b, next_row_at));
                }
                next_row_at += u128::from(rows[pass].1);
                row_in_pass += 1;
                if row_in_pass == rows[pass].0 {
                    pass += 1;
                    row_in_pass = 0;
                }
            }
            out_pos = (out_pos + written) & mask;
            if total > expected {
                return Some(format!(
                    "has image data that inflates to more than the {expected} bytes its IHDR gives ({} x {}, {} bits per pixel{}, one filter type byte per scanline)",
                    h.width,
                    h.height,
                    h.bits_per_pixel(),
                    if h.interlace == 1 { ", Adam7 interlaced" } else { "" }
                ));
            }
            if total >= budget && total < expected {
                return bad_filter.map(bad_filter_problem);
            }
            match status {
                TINFLStatus::HasMoreOutput => continue,
                TINFLStatus::Done => {
                    let later: usize = idat[i + 1..].iter().map(|d| d.len()).sum();
                    trailing = Some(slice.len() - in_pos + later);
                    break 'slices;
                }
                TINFLStatus::NeedsMoreInput if !last && in_pos == slice.len() => {
                    continue 'slices;
                }
                TINFLStatus::NeedsMoreInput if !last && (used > 0 || written > 0) => continue,
                TINFLStatus::Adler32Mismatch => {
                    return Some("has image data whose zlib check value (Adler-32) does not match the inflated data".into())
                }
                TINFLStatus::NeedsMoreInput | TINFLStatus::FailedCannotMakeProgress => {
                    return Some(format!(
                        "has image data that ends before its zlib datastream does, after inflating to {total} of the {expected} bytes its IHDR gives"
                    ))
                }
                _ => {
                    return Some(format!(
                        "has image data that is not a valid deflate stream (inflating stopped after {total} of {expected} bytes)"
                    ))
                }
            }
        }
    }
    if total != expected {
        return Some(format!(
            "has image data that inflates to {total} bytes; its IHDR ({} x {}, {} bits per pixel{}) gives {expected}, one filter type byte per scanline included",
            h.width,
            h.height,
            h.bits_per_pixel(),
            if h.interlace == 1 { ", Adam7 interlaced" } else { "" }
        ));
    }
    if let Some(bad) = bad_filter {
        return Some(bad_filter_problem(bad));
    }
    match trailing {
        Some(n) if n > 0 => Some(format!(
            "has {n} bytes of image data after the end of its zlib datastream"
        )),
        _ => None,
    }
}

/// What the ancillary chunks read so far hold that a later check needs.
#[derive(Debug, Default)]
struct Ancillary {
    /// The hIST entries, compared with PLTE and the pixels at the end.
    hist: Option<Vec<u16>>,
    /// The names of the sPLT chunks.
    splt_names: Vec<Vec<u8>>,
    /// Bytes inflated from iCCP, zTXt and iTXt so far.
    inflated: usize,
}

fn be16(d: &[u8], i: usize) -> u16 {
    u16::from_be_bytes([d[i], d[i + 1]])
}

fn be32(d: &[u8], i: usize) -> u32 {
    u32::from_be_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]])
}

/// A Latin-1 string as it shows in a phrase, at most 40 characters.
fn shown(s: &[u8]) -> String {
    let t: String = s.iter().take(40).map(|&b| char::from(b)).collect();
    if s.len() > 40 {
        format!("\"{t}...\"")
    } else {
        format!("\"{t}\"")
    }
}

/// What is wrong with a keyword, profile name or palette name (§11.3.4.2,
/// §11.3.3.3, §11.3.5.4): 1 to 79 bytes, only printable Latin-1 characters
/// (codes 32-126 and 161-255) and spaces, no leading, trailing or
/// consecutive spaces. A phrase that follows "whose".
fn name_problem(what: &str, name: &[u8]) -> Option<String> {
    if name.is_empty() || name.len() > 79 {
        return Some(format!(
            "{what} is {} bytes long; it is 1 to 79 bytes",
            name.len()
        ));
    }
    if let Some(&b) = name.iter().find(|&&b| !matches!(b, 32..=126 | 161..=255)) {
        return Some(format!(
            "{what} {} holds byte {b}, which is not a printable Latin-1 character or a space",
            shown(name)
        ));
    }
    if name.starts_with(b" ") || name.ends_with(b" ") || name.windows(2).any(|w| w == b"  ") {
        return Some(format!(
            "{what} {} has a leading, trailing or double space, which is not permitted",
            shown(name)
        ));
    }
    None
}

/// A zlib datastream of an iCCP, zTXt or iTXt chunk (§10.3, §10.1),
/// inflated: `Ok(Some(bytes))`, `Ok(None)` when it would take more than
/// `budget` bytes (not checked further), or what is wrong with it as a
/// phrase that follows "whose".
fn inflate_other(z: &[u8], budget: usize) -> Result<Option<Vec<u8>>, String> {
    let (Some(&cmf), Some(&flg)) = (z.first(), z.get(1)) else {
        return Err(format!(
            "zlib datastream is {} bytes, too few for one",
            z.len()
        ));
    };
    if let Some(why) = zlib_header_problem(cmf, flg) {
        return Err(why);
    }
    let flags = inflate_flags::TINFL_FLAG_PARSE_ZLIB_HEADER
        | inflate_flags::TINFL_FLAG_COMPUTE_ADLER32
        | inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
    let mut d = Box::<DecompressorOxide>::default();
    let mut out = vec![0u8; z.len().saturating_mul(4).max(64).min(budget)];
    let (mut in_pos, mut out_pos) = (0usize, 0usize);
    loop {
        let (status, used, written) = decompress(&mut d, &z[in_pos..], &mut out, out_pos, flags);
        in_pos += used;
        out_pos += written;
        match status {
            TINFLStatus::Done => {
                if in_pos < z.len() {
                    return Err(format!(
                        "zlib datastream is followed by {} more bytes in the chunk",
                        z.len() - in_pos
                    ));
                }
                out.truncate(out_pos);
                return Ok(Some(out));
            }
            TINFLStatus::HasMoreOutput => {
                if out.len() >= budget {
                    return Ok(None);
                }
                let n = out.len().saturating_mul(2).min(budget);
                out.resize(n, 0);
            }
            TINFLStatus::Adler32Mismatch => {
                return Err("zlib check value (Adler-32) does not match the inflated data".into())
            }
            TINFLStatus::NeedsMoreInput | TINFLStatus::FailedCannotMakeProgress => {
                return Err("zlib datastream ends before it is complete".into())
            }
            _ => return Err("data is not a valid zlib datastream".into()),
        }
    }
}

/// Inflate `z` within what is left of the budget of `st`.
fn inflate_counted(z: &[u8], st: &mut Ancillary) -> Result<Option<Vec<u8>>, String> {
    let left = TEXT_INFLATE_BUDGET.saturating_sub(st.inflated);
    if left == 0 {
        return Ok(None);
    }
    let r = inflate_other(z, left);
    if let Ok(Some(b)) = &r {
        st.inflated += b.len();
    } else if let Ok(None) = r {
        st.inflated = TEXT_INFLATE_BUDGET;
    }
    r
}

/// Whether `tag` is an iTXt language tag (§11.3.4.5): empty, or
/// hyphen-separated words of 1 to 8 ISO 646 letters and digits.
fn language_tag_ok(tag: &[u8]) -> bool {
    tag.is_empty()
        || tag
            .split(|&b| b == b'-')
            .all(|w| (1..=8).contains(&w.len()) && w.iter().all(u8::is_ascii_alphanumeric))
}

/// What is wrong with the fields of the ancillary chunk `kind` with data
/// `d`, each as a phrase that follows "has a {kind} chunk at byte N", with
/// the chunk type it is measured against (for a caller that leaves out
/// what it reports otherwise). `h` is the image header when it is valid,
/// `plte` the number of palette entries of a PLTE chunk read before.
///
/// Only what §11.3 (with §7.1 for four-byte integers, §10.3 for the zlib
/// datastreams, and §15.2.1, which asks the fields to obey the
/// relationships the chunks define) states as a requirement, an error or
/// a limit is reported:
///
/// - tRNS: 2 bytes for colour type 0, 6 for colour type 2, samples within
///   the bit depth (the bits above it are 0); for colour type 3 no more
///   alpha values than palette entries ("shall not").
/// - cHRM, gAMA: 32 and 4 bytes of PNG four-byte unsigned integers (at
///   most 2^31 - 1, §7.1).
/// - iCCP: a profile name, a null separator, compression method 0 and a
///   zlib datastream.
/// - sBIT: the bytes the colour type gives, each greater than zero and at
///   most the sample depth ("shall").
/// - sRGB: 1 byte, a rendering intent of 0 to 3.
/// - tEXt, zTXt, iTXt: a keyword and its null separator; no null
///   character in a tEXt text; zTXt compression method 0 and a zlib
///   datastream without a null character; iTXt a compression flag of 0
///   or 1, compression method 0 for compressed text, a language tag of hyphen-separated words of 1 to 8
///   alphanumeric characters, and a translated keyword and text in UTF-8
///   without a null character (inflated when compressed).
/// - bKGD: the bytes the colour type gives, a grey level or samples within
///   the bit depth, a palette index within the palette.
/// - hIST: kept to compare with PLTE and the pixels at the end.
/// - pHYs: 9 bytes, PNG four-byte unsigned integers, unit 0 or 1.
/// - sPLT: a palette name, a null separator, sample depth 8 or 16
///   ("shall"), entries of 6 or 10 bytes ("shall be divisible"), in
///   decreasing order of frequency ("shall"), a name no other sPLT chunk
///   has ("shall").
/// - tIME: 7 bytes, month 1-12, day 1-31, hour 0-23, minute 0-59, second
///   0-60.
///
/// Not reported, as the text recommends rather than requires them: an
/// sRGB chunk together with iCCP, a tEXt text outside Latin-1, control
/// characters in iTXt, a registered keyword's spelling; nor what binds
/// only encoders, which decoders are told to ignore: the gAMA and cHRM
/// values written with an sRGB chunk (§11.3.3.5), the compression method
/// of uncompressed iTXt text; nor what needs another specification: the
/// colour space of an ICC profile.
fn field_problems(
    kind: &[u8; 4],
    d: &[u8],
    h: Option<Ihdr>,
    plte: Option<usize>,
    st: &mut Ancillary,
) -> Vec<(Option<[u8; 4]>, String)> {
    let mut out: Vec<(Option<[u8; 4]>, String)> = Vec::new();
    macro_rules! say {
        ($why:expr) => {
            out.push((None, $why))
        };
    }
    let len = d.len();
    // The largest sample a bit depth holds; 16-bit samples hold any.
    let max = |depth: u8| -> u32 { (1u32 << depth.min(16)) - 1 };
    // Samples of two bytes each, each at most `top`.
    let samples_over = |d: &[u8], top: u32| -> Option<u32> {
        (0..d.len() / 2)
            .map(|i| u32::from(be16(d, 2 * i)))
            .find(|&v| v > top)
    };
    let png_u32_over = |d: &[u8]| -> Option<u32> {
        (0..d.len() / 4)
            .map(|i| be32(d, 4 * i))
            .find(|&v| v > i32::MAX as u32)
    };
    match kind {
        b"tRNS" => {
            let Some(h) = h else { return out };
            let want = match h.colour_type {
                0 => 2,
                2 => 6,
                3 => {
                    if let Some(n) = plte.filter(|&n| len > n) {
                        out.push((
                            Some(*b"PLTE"),
                            format!("with {len} alpha values for {n} palette entries; it holds no more than there are entries"),
                        ));
                    }
                    return out;
                }
                _ => return out,
            };
            if len != want {
                say!(format!(
                    "of {len} bytes; for colour type {} it holds {want}",
                    h.colour_type
                ));
            } else if let Some(v) = samples_over(d, max(h.bit_depth)) {
                say!(format!(
                    "with a sample value of {v}; bit depth {} holds 0 to {}",
                    h.bit_depth,
                    max(h.bit_depth)
                ));
            }
        }
        b"cHRM" => {
            if len != 32 {
                say!(format!(
                    "of {len} bytes; it holds eight 4-byte values (32 bytes)"
                ));
            } else if let Some(v) = png_u32_over(d) {
                say!(format!(
                    "with a value of {v}, over 2^31 - 1, the largest PNG four-byte unsigned integer"
                ));
            }
        }
        b"gAMA" => {
            if len != 4 {
                say!(format!("of {len} bytes; it holds one 4-byte value"));
            } else if let Some(v) = png_u32_over(d) {
                say!(format!(
                    "with a value of {v}, over 2^31 - 1, the largest PNG four-byte unsigned integer"
                ));
            }
        }
        b"iCCP" => {
            let Some(nul) = d.iter().position(|&b| b == 0) else {
                say!("without the null separator after its profile name".into());
                return out;
            };
            if let Some(why) = name_problem("profile name", &d[..nul]) {
                say!(format!("whose {why}"));
            }
            match d.get(nul + 1) {
                None => say!("without a compression method".into()),
                Some(&0) => {
                    if let Err(why) = inflate_counted(&d[nul + 2..], st) {
                        say!(format!("whose compressed profile's {why}"));
                    }
                }
                Some(&m) => say!(format!("with compression method {m}; PNG defines only 0")),
            }
        }
        b"sBIT" => {
            let Some(h) = h else { return out };
            let want = match h.colour_type {
                0 => 1,
                2 | 3 => 3,
                4 => 2,
                _ => 4,
            };
            let depth = if h.colour_type == 3 { 8 } else { h.bit_depth };
            if len != want {
                say!(format!(
                    "of {len} bytes; for colour type {} it holds {want}",
                    h.colour_type
                ));
            } else if let Some(&v) = d.iter().find(|&&v| v == 0 || v > depth) {
                say!(format!(
                    "with {v} significant bits; each is greater than zero and at most the sample depth, {depth}"
                ));
            }
        }
        b"sRGB" => {
            if len != 1 {
                say!(format!("of {len} bytes; it holds one byte"));
            } else if d[0] > 3 {
                say!(format!(
                    "with rendering intent {}; PNG defines 0 to 3",
                    d[0]
                ));
            }
        }
        b"tEXt" | b"zTXt" | b"iTXt" => {
            let Some(nul) = d.iter().position(|&b| b == 0) else {
                say!("without the null separator after its keyword".into());
                return out;
            };
            if let Some(why) = name_problem("keyword", &d[..nul]) {
                say!(format!("whose {why}"));
            }
            let rest = &d[nul + 1..];
            match kind {
                b"tEXt" => {
                    if rest.contains(&0) {
                        say!("whose text string holds a null character".into());
                    }
                }
                b"zTXt" => match rest.first() {
                    None => say!("without a compression method".into()),
                    Some(&0) => match inflate_counted(&rest[1..], st) {
                        Err(why) => say!(format!("whose compressed text's {why}")),
                        Ok(Some(text)) if text.contains(&0) => {
                            say!("whose text string holds a null character".into())
                        }
                        Ok(_) => {}
                    },
                    Some(&m) => say!(format!("with compression method {m}; PNG defines only 0")),
                },
                _ => {
                    let [flag, method, rest @ ..] = rest else {
                        say!("without its compression flag and method".into());
                        return out;
                    };
                    if *flag > 1 {
                        say!(format!("with compression flag {flag}; it is 0 or 1"));
                    }
                    if *flag == 1 && *method != 0 {
                        say!(format!(
                            "with compression method {method}; PNG defines only 0"
                        ));
                    }
                    let Some(lang_end) = rest.iter().position(|&b| b == 0) else {
                        say!("without the null separator after its language tag".into());
                        return out;
                    };
                    let lang = &rest[..lang_end];
                    if !language_tag_ok(lang) {
                        say!(format!(
                            "whose language tag {} is not hyphen-separated words of 1 to 8 letters and digits",
                            shown(lang)
                        ));
                    }
                    let rest = &rest[lang_end + 1..];
                    let Some(kw_end) = rest.iter().position(|&b| b == 0) else {
                        say!("without the null separator after its translated keyword".into());
                        return out;
                    };
                    if std::str::from_utf8(&rest[..kw_end]).is_err() {
                        say!("whose translated keyword is not UTF-8".into());
                    }
                    let text = &rest[kw_end + 1..];
                    let text = match (*flag, *method) {
                        (1, 0) => match inflate_counted(text, st) {
                            Err(why) => {
                                say!(format!("whose compressed text's {why}"));
                                return out;
                            }
                            Ok(None) => return out,
                            Ok(Some(t)) => std::borrow::Cow::Owned(t),
                        },
                        (0, _) => std::borrow::Cow::Borrowed(text),
                        _ => return out,
                    };
                    if text.contains(&0) {
                        say!("whose text holds a null character".into());
                    } else if let Err(e) = std::str::from_utf8(&text) {
                        say!(format!(
                            "whose text is not UTF-8 (from byte {} of it)",
                            e.valid_up_to()
                        ));
                    }
                }
            }
        }
        b"bKGD" => {
            let Some(h) = h else { return out };
            let want = match h.colour_type {
                0 | 4 => 2,
                2 | 6 => 6,
                _ => 1,
            };
            if len != want {
                say!(format!(
                    "of {len} bytes; for colour type {} it holds {want}",
                    h.colour_type
                ));
            } else if h.colour_type == 3 {
                if let Some(n) = plte.filter(|&n| usize::from(d[0]) >= n) {
                    out.push((
                        Some(*b"PLTE"),
                        format!("with palette index {}, past its {n} palette entries", d[0]),
                    ));
                }
            } else if let Some(v) = samples_over(d, max(h.bit_depth)) {
                say!(format!(
                    "with a sample value of {v}; bit depth {} holds 0 to {}",
                    h.bit_depth,
                    max(h.bit_depth)
                ));
            }
        }
        b"hIST" => {
            if !len.is_multiple_of(2) {
                say!(format!("of {len} bytes; its entries are 2 bytes each"));
            } else {
                st.hist = Some((0..len / 2).map(|i| be16(d, 2 * i)).collect());
            }
        }
        b"pHYs" => {
            if len != 9 {
                say!(format!("of {len} bytes; it holds 9"));
            } else if let Some(v) = png_u32_over(&d[..8]) {
                say!(format!(
                    "with {v} pixels per unit, over 2^31 - 1, the largest PNG four-byte unsigned integer"
                ));
            } else if d[8] > 1 {
                say!(format!(
                    "with unit specifier {}; PNG defines 0 (unknown) and 1 (the metre)",
                    d[8]
                ));
            }
        }
        b"sPLT" => {
            let Some(nul) = d.iter().position(|&b| b == 0) else {
                say!("without the null separator after its palette name".into());
                return out;
            };
            let name = &d[..nul];
            if let Some(why) = name_problem("palette name", name) {
                say!(format!("whose {why}"));
            }
            if st.splt_names.iter().any(|n| n == name) {
                say!(format!(
                    "whose palette name {} another sPLT chunk has; each has a different name",
                    shown(name)
                ));
            } else {
                st.splt_names.push(name.to_vec());
            }
            let entries = &d[nul + 1..];
            let Some((&depth, entries)) = entries.split_first() else {
                say!("without a sample depth".into());
                return out;
            };
            let size = match depth {
                8 => 6,
                16 => 10,
                _ => {
                    say!(format!("with sample depth {depth}; it is 8 or 16"));
                    return out;
                }
            };
            if entries.len() % size != 0 {
                say!(format!(
                    "whose {} bytes of entries are not a whole number of {size}-byte entries",
                    entries.len()
                ));
                return out;
            }
            let freq: Vec<u16> = entries.chunks(size).map(|e| be16(e, size - 2)).collect();
            if let Some(i) = freq.windows(2).position(|w| w[1] > w[0]) {
                say!(format!(
                    "whose entry {} has frequency {} after one of {}; entries are in decreasing order of frequency",
                    i + 2,
                    freq[i + 1],
                    freq[i]
                ));
            }
        }
        b"tIME" => {
            if len != 7 {
                say!(format!("of {len} bytes; it holds 7"));
            } else {
                let fields = [
                    ("month", d[2], 1, 12),
                    ("day", d[3], 1, 31),
                    ("hour", d[4], 0, 23),
                    ("minute", d[5], 0, 59),
                    ("second", d[6], 0, 60),
                ];
                if let Some((what, v, lo, hi)) =
                    fields.iter().find(|(_, v, lo, hi)| v < lo || v > hi)
                {
                    say!(format!("with {what} {v}; it is {lo} to {hi}"));
                }
            }
        }
        _ => {}
    }
    out
}

/// A non-empty reduced image as [`IndexScan`] reads it: its rows, its
/// width in pixels, its scanline bytes, and where its pixels are.
type Pass = (u64, u64, usize, (u64, u64, u64, u64));

/// Reads the palette indices of an indexed-colour image as its image
/// data is inflated: each scanline is unfiltered (§9.2: filter type 0 to
/// 4, bytes before the first and the scanline before the first of each
/// reduced image taken as zero) and its indices compared with the
/// palette (§11.2.3).
#[derive(Debug)]
struct IndexScan {
    entries: usize,
    depth: u8,
    /// Each non-empty reduced image: its rows, its width in pixels, its
    /// scanline bytes (without the filter type byte), and the (x start, y
    /// start, x step, y step) that places its pixels in the image.
    passes: Vec<Pass>,
    pass: usize,
    row: u64,
    /// Bytes of the current scanline read, its filter type byte included.
    at: usize,
    filter: u8,
    prev: Vec<u8>,
    cur: Vec<u8>,
    /// A filter type past 4 was met (reported on its own): stop reading.
    stopped: bool,
    /// Every scanline was read.
    done: bool,
    /// Pixels whose index is past the palette.
    bad: u64,
    /// The first of them: index, x, y.
    first_bad: Option<(u8, u64, u64)>,
    /// The indices the pixels read so far use.
    used: [bool; 256],
}

impl IndexScan {
    /// A scan of the image `h` with `entries` palette entries; `None` when
    /// it is not an indexed-colour image or a scanline is over
    /// [`INDEX_ROW_LIMIT`].
    fn new(h: &Ihdr, entries: usize) -> Option<IndexScan> {
        if h.colour_type != 3 {
            return None;
        }
        const ADAM7: [(u64, u64, u64, u64); 7] = [
            (0, 0, 8, 8),
            (4, 0, 8, 8),
            (0, 4, 4, 8),
            (2, 0, 4, 4),
            (0, 2, 2, 4),
            (1, 0, 2, 2),
            (0, 1, 1, 2),
        ];
        let places: &[(u64, u64, u64, u64)] = if h.interlace == 0 {
            &[(0, 0, 1, 1)]
        } else {
            &ADAM7
        };
        let mut passes = Vec::new();
        for (&(w, ht), &place) in h.reduced_images().iter().zip(places) {
            if w == 0 || ht == 0 {
                continue;
            }
            let bytes = h.row_bytes(w);
            if bytes > INDEX_ROW_LIMIT {
                return None;
            }
            passes.push((ht, w, bytes as usize, place));
        }
        let first = passes.first()?.2;
        Some(IndexScan {
            entries,
            depth: h.bit_depth,
            passes,
            pass: 0,
            row: 0,
            at: 0,
            filter: 0,
            prev: vec![0; first],
            cur: vec![0; first],
            stopped: false,
            done: false,
            bad: 0,
            first_bad: None,
            used: [false; 256],
        })
    }

    /// One more byte of the inflated image data.
    fn feed(&mut self, b: u8) {
        if self.stopped || self.done {
            return;
        }
        if self.at == 0 {
            if b > 4 {
                self.stopped = true;
                return;
            }
            self.filter = b;
            self.at = 1;
            return;
        }
        let i = self.at - 1;
        // A pixel is at most one byte here, so the byte "to the left" is
        // the one before (§9.2).
        let a = if i > 0 { self.cur[i - 1] } else { 0 };
        let up = self.prev[i];
        let c = if i > 0 { self.prev[i - 1] } else { 0 };
        self.cur[i] = match self.filter {
            0 => b,
            1 => b.wrapping_add(a),
            2 => b.wrapping_add(up),
            3 => b.wrapping_add(((u16::from(a) + u16::from(up)) / 2) as u8),
            _ => b.wrapping_add(paeth(a, up, c)),
        };
        self.at += 1;
        if self.at - 1 == self.cur.len() {
            self.end_row();
        }
    }

    fn end_row(&mut self) {
        let (rows, width, _, (x0, y0, dx, dy)) = self.passes[self.pass];
        let depth = u64::from(self.depth);
        let mask = ((1u16 << self.depth) - 1) as u8;
        for x in 0..width {
            let bit = x * depth;
            let byte = self.cur[(bit / 8) as usize];
            let shift = 8 - depth - bit % 8;
            let index = (byte >> shift) & mask;
            self.used[usize::from(index)] = true;
            if usize::from(index) >= self.entries {
                self.bad += 1;
                self.first_bad
                    .get_or_insert((index, x0 + x * dx, y0 + self.row * dy));
            }
        }
        std::mem::swap(&mut self.prev, &mut self.cur);
        self.at = 0;
        self.row += 1;
        if self.row == rows {
            self.pass += 1;
            self.row = 0;
            match self.passes.get(self.pass) {
                None => self.done = true,
                Some(&(_, _, bytes, _)) => {
                    self.prev = vec![0; bytes];
                    self.cur = vec![0; bytes];
                }
            }
        }
    }
}

/// The Paeth predictor (§9.4).
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = i16::from(a) + i16::from(b) - i16::from(c);
    let pa = (p - i16::from(a)).abs();
    let pb = (p - i16::from(b)).abs();
    let pc = (p - i16::from(c)).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A chunk: length, type, data and CRC.
    pub(crate) fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = (data.len() as u32).to_be_bytes().to_vec();
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        out.extend(crc32(&out[4..]).to_be_bytes());
        out
    }

    /// `raw` in a zlib datastream of stored deflate blocks.
    pub(crate) fn zlib_stored(raw: &[u8]) -> Vec<u8> {
        let mut z = vec![0x78, 0x01];
        let blocks: Vec<&[u8]> = if raw.is_empty() {
            vec![&[]]
        } else {
            raw.chunks(65535).collect()
        };
        for (i, b) in blocks.iter().enumerate() {
            z.push(u8::from(i + 1 == blocks.len()));
            z.extend((b.len() as u16).to_le_bytes());
            z.extend((!(b.len() as u16)).to_le_bytes());
            z.extend_from_slice(b);
        }
        let (mut a, mut s) = (1u32, 0u32);
        for &x in raw {
            a = (a + u32::from(x)) % 65521;
            s = (s + a) % 65521;
        }
        z.extend(((s << 16) | a).to_be_bytes());
        z
    }

    /// A PNG of `ihdr` whose filtered image data is `raw`, with `before`
    /// chunks between IHDR and IDAT.
    pub(crate) fn png(ihdr: [u8; 13], before: &[(&[u8; 4], Vec<u8>)], raw: &[u8]) -> Vec<u8> {
        let mut out = SIGNATURE.to_vec();
        out.extend(chunk(b"IHDR", &ihdr));
        for (k, d) in before {
            out.extend(chunk(k, d));
        }
        out.extend(chunk(b"IDAT", &zlib_stored(raw)));
        out.extend(chunk(b"IEND", &[]));
        out
    }

    /// A 1x1 8-bit RGB PNG with `before` chunks before IDAT.
    pub(crate) fn rgb1x1(before: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        png([0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0], before, &[0; 4])
    }

    fn one(b: &[u8]) -> String {
        let p = problems(b, true);
        assert_eq!(p.len(), 1, "{p:#?}");
        p[0].clone()
    }

    #[test]
    fn crc_is_the_png_crc() {
        // The CRC of an empty IEND chunk.
        assert_eq!(crc32(b"IEND"), 0xae42_6082);
    }

    #[test]
    fn a_conforming_png_has_no_problems() {
        assert!(problems(&rgb1x1(&[]), true).is_empty());
        // Ancillary chunks where Table 5.3 puts them.
        let ok = rgb1x1(&[
            (b"gAMA", 45455u32.to_be_bytes().to_vec()),
            (b"pHYs", vec![0; 9]),
            (b"tEXt", b"a\0b".to_vec()),
        ]);
        assert!(problems(&ok, true).is_empty());
        // A 3x2 palette image of 2 bits, Adam7 interlaced: passes 1, 2
        // ... of 1x1, 0x.., the scanlines of each non-empty pass.
        let ihdr = Ihdr::parse(&[0, 0, 0, 3, 0, 0, 0, 2, 2, 3, 0, 0, 1]).unwrap();
        let size = ihdr.filtered_size() as usize;
        // Passes: 1 (1x1), 4 (1x1), 6 (1x1), 7 (3x1): 2+2+2+2 bytes.
        assert_eq!(size, 8);
        let p = png(
            [0, 0, 0, 3, 0, 0, 0, 2, 2, 3, 0, 0, 1],
            &[(b"PLTE", vec![0; 12]), (b"tRNS", vec![0])],
            &vec![1; size],
        );
        assert!(problems(&p, true).is_empty(), "{:#?}", problems(&p, true));
        // Two IDAT chunks splitting the zlib datastream.
        let mut two = SIGNATURE.to_vec();
        two.extend(chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]));
        let z = zlib_stored(&[0; 4]);
        two.extend(chunk(b"IDAT", &z[..5]));
        two.extend(chunk(b"IDAT", &z[5..]));
        two.extend(chunk(b"IEND", &[]));
        assert!(problems(&two, true).is_empty());
    }

    #[test]
    fn each_break_is_reported() {
        let good = rgb1x1(&[]);
        // Not a PNG; cut short; trailing bytes.
        assert!(one(b"\xff\xd8\xff\xe0").contains("starts with ffd8ffe0"));
        assert!(one(&good[..good.len() - 3]).contains("cut short"));
        assert!(one(&good[..good.len() - 12]).contains("without an IEND"));
        let mut tail = good.clone();
        tail.push(0);
        assert!(one(&tail).contains("after its IEND"));
        // A CRC.
        let mut crc = good.clone();
        let n = crc.len();
        crc[n - 1] ^= 1;
        assert!(one(&crc).contains("CRC"));
        // IHDR fields.
        let bad = png([0, 0, 0, 1, 0, 0, 0, 1, 16, 3, 0, 0, 0], &[], &[0; 3]);
        assert!(one(&bad).contains("bit depth 16"));
        let bad = png([0, 0, 0, 0, 0, 0, 0, 1, 8, 2, 0, 0, 0], &[], &[0]);
        assert!(one(&bad).contains("size of 0 x 1"));
        let bad = png([0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 2], &[], &[0; 4]);
        assert!(one(&bad).contains("interlace method 2"));
        // Ordering and multiplicity.
        assert!(
            one(&rgb1x1(&[(b"PLTE", vec![0; 3]), (b"gAMA", vec![0; 4])])).contains("after PLTE")
        );
        assert!(
            one(&rgb1x1(&[(b"gAMA", vec![0; 4]), (b"gAMA", vec![0; 4])])).contains("second gAMA")
        );
        let mut late = SIGNATURE.to_vec();
        late.extend(chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]));
        late.extend(chunk(b"IDAT", &zlib_stored(&[0; 4])));
        late.extend(chunk(b"pHYs", &[0; 9]));
        late.extend(chunk(b"IEND", &[]));
        let why = one(&late);
        assert!(
            why.contains("pHYs chunk at byte") && why.contains("after the image data"),
            "{why}"
        );
        let mut split = SIGNATURE.to_vec();
        let z = zlib_stored(&[0; 4]);
        split.extend(chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]));
        split.extend(chunk(b"IDAT", &z[..5]));
        split.extend(chunk(b"tEXt", b"a\0b"));
        split.extend(chunk(b"IDAT", &z[5..]));
        split.extend(chunk(b"IEND", &[]));
        assert!(one(&split).contains("IDAT chunks are consecutive"));
        let mut first = SIGNATURE.to_vec();
        first.extend(chunk(b"gAMA", &[0; 4]));
        first.extend_from_slice(&good[8..]);
        let p = problems(&first, true);
        assert!(p[0].contains("does not start with an IHDR"), "{p:#?}");
        assert!(p[1].contains("IHDR chunk at byte 24, not first"), "{p:#?}");
        assert_eq!(p.len(), 2, "{p:#?}");
        // A chunk type with a lowercase third letter.
        assert!(one(&rgb1x1(&[(b"tesT", vec![])])).contains("third letter is lowercase"));
        // PLTE.
        let pal = png([0, 0, 0, 1, 0, 0, 0, 1, 8, 3, 0, 0, 0], &[], &[0; 2]);
        assert!(one(&pal).contains("without a PLTE"));
        let grey = png(
            [0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0],
            &[(b"PLTE", vec![0; 3])],
            &[0; 2],
        );
        assert!(one(&grey).contains("colour type 0"));
        let deep = png(
            [0, 0, 0, 1, 0, 0, 0, 1, 1, 3, 0, 0, 0],
            &[(b"PLTE", vec![0; 9])],
            &[0; 2],
        );
        assert!(one(&deep).contains("3 palette entries"));
        let odd = png(
            [0, 0, 0, 1, 0, 0, 0, 1, 8, 3, 0, 0, 0],
            &[(b"PLTE", vec![0; 4])],
            &[0; 2],
        );
        assert!(one(&odd).contains("PLTE chunk of 4 bytes"));
        // tRNS with an alpha channel.
        let alpha = png(
            [0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0],
            &[(b"tRNS", vec![0; 6])],
            &[0; 5],
        );
        assert!(one(&alpha).contains("tRNS chunk, which colour type 6"));
        let grey_alpha = png(
            [0, 0, 0, 1, 0, 0, 0, 1, 8, 4, 0, 0, 0],
            &[(b"tRNS", vec![0; 2])],
            &[0; 3],
        );
        assert!(one(&grey_alpha).contains("colour type 4"));
        // No IDAT.
        let mut none = SIGNATURE.to_vec();
        none.extend(chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]));
        none.extend(chunk(b"IEND", &[]));
        assert!(one(&none).contains("no IDAT"));
        // Image data: too short, too long, a bad filter type, a bad check
        // value, a truncated stream, a bad zlib header, trailing bytes.
        assert!(
            one(&png([0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0], &[], &[0; 3]))
                .contains("inflates to 3 bytes")
        );
        assert!(
            one(&png([0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0], &[], &[0; 5]))
                .contains("more than the 4 bytes")
        );
        assert!(one(&png(
            [0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0],
            &[],
            &[5, 0, 0, 0]
        ))
        .contains("filter type is 5"));
        let idat_with = |z: Vec<u8>| {
            let mut p = SIGNATURE.to_vec();
            p.extend(chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]));
            p.extend(chunk(b"IDAT", &z));
            p.extend(chunk(b"IEND", &[]));
            p
        };
        let mut z = zlib_stored(&[0; 4]);
        let n = z.len();
        z[n - 1] ^= 1;
        assert!(one(&idat_with(z.clone())).contains("Adler-32"));
        assert!(one(&idat_with(z[..n - 6].to_vec())).contains("ends before"));
        let mut zh = zlib_stored(&[0; 4]);
        zh[0] = 0x88;
        assert!(one(&idat_with(zh)).contains("window"));
        let mut dict = zlib_stored(&[0; 4]);
        dict[1] = 0xbb; // FDICT set, check bits still right
        assert!(one(&idat_with(dict)).contains("preset dictionary"));
        let mut check = zlib_stored(&[0; 4]);
        check[1] = 0x02;
        assert!(one(&idat_with(check)).contains("fails its check bits"));
        let mut extra = zlib_stored(&[0; 4]);
        extra.push(0);
        assert!(one(&idat_with(extra)).contains("after the end of its zlib"));
    }

    #[test]
    fn each_ihdr_fault_is_reported_on_its_own() {
        // A zero width, colour type 2 with bit depth 4, compression
        // method 1, filter method 2 and interlace method 3.
        let bad = png([0, 0, 0, 0, 0, 0, 0, 1, 4, 2, 1, 2, 3], &[], &[0]);
        let p = check(&bad, true);
        let subjects: Vec<Subject> = p.iter().map(|p| p.subject).collect();
        assert_eq!(
            subjects,
            [
                Subject::Ihdr(IhdrFault::Size),
                Subject::Ihdr(IhdrFault::DepthForColour),
                Subject::Ihdr(IhdrFault::Compression),
                Subject::Ihdr(IhdrFault::Filter),
                Subject::Ihdr(IhdrFault::Interlace),
            ]
        );
        assert_eq!(
            problems(&bad, true),
            [
                "has an IHDR size of 0 x 1",
                "has IHDR colour type 2 with bit depth 4, which PNG does not allow",
                "has IHDR compression method 1; PNG defines only 0",
                "has IHDR filter method 2; PNG defines only 0",
                "has IHDR interlace method 3; PNG defines 0 and 1",
            ]
        );
    }

    #[test]
    fn problems_are_the_texts_of_check() {
        let good = rgb1x1(&[]);
        let mut crc = good.clone();
        let n = crc.len();
        crc[n - 1] ^= 1;
        let mut tail = good.clone();
        tail.push(0);
        let cases: [(Vec<u8>, &[&str]); 6] = [
            (
                b"\xff\xd8\xff\xe0".to_vec(),
                &["starts with ffd8ffe0 instead of the PNG signature 89504e470d0a1a0a"],
            ),
            (
                crc,
                &["has chunk IEND at byte 60, whose CRC is ae426083; its type and data give ae426082"],
            ),
            (
                tail,
                &["has 1 bytes after its IEND chunk; nothing may follow IEND"],
            ),
            (
                good[..good.len() - 12].to_vec(),
                &["ends at byte 60 without an IEND chunk"],
            ),
            (
                rgb1x1(&[(b"PLTE", vec![0; 3]), (b"gAMA", vec![0; 4])]),
                &["has its gAMA chunk at byte 48 after PLTE; it goes before"],
            ),
            (
                png([0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0], &[], &[0; 3]),
                &["has image data that inflates to 3 bytes; its IHDR (1 x 1, 24 bits per pixel) gives 4, one filter type byte per scanline included"],
            ),
        ];
        for (bytes, want) in cases {
            assert_eq!(problems(&bytes, true), want);
            let texts: Vec<String> = check(&bytes, true).into_iter().map(|p| p.text).collect();
            assert_eq!(texts, want);
        }
    }

    #[test]
    fn interlaced_with_empty_passes() {
        // 1x1 16-bit RGBA, Adam7: only pass 1 holds a pixel, one scanline
        // of a filter type byte and 8 bytes; the other six passes are
        // empty and have no filter type byte.
        let ihdr = [0, 0, 0, 1, 0, 0, 0, 1, 16, 6, 0, 0, 1];
        assert_eq!(Ihdr::parse(&ihdr).unwrap().filtered_size(), 9);
        let p = png(ihdr, &[], &[0; 9]);
        assert!(problems(&p, true).is_empty(), "{:#?}", problems(&p, true));
    }

    #[test]
    fn a_huge_ihdr_is_inflated_only_to_the_budget() {
        // The largest size PNG allows, 64 bits per pixel: about 2^66
        // bytes of filtered image data.
        let ihdr = [
            0x7f, 0xff, 0xff, 0xff, 0x7f, 0xff, 0xff, 0xff, 16, 6, 0, 0, 0,
        ];
        let h = Ihdr::parse(&ihdr).unwrap();
        assert!(h.faults().is_empty());
        // A short stream ends early and is reported, without panicking.
        let short = png(ihdr, &[], &[0; 9]);
        assert!(one(&short).contains("inflates to 9 bytes"));
        // A stream longer than the budget stops quietly at the budget.
        let z = zlib_stored(&vec![0; 200_000]);
        let (a, b) = z.split_at(70_000);
        assert_eq!(image_data_problem(&h, &[a, b], 64 * 1024, None), None);
        // A bad filter type found within the budget is still reported.
        let mut raw = vec![0; 200_000];
        raw[0] = 9;
        let z = zlib_stored(&raw);
        let why = image_data_problem(&h, &[&z], 64 * 1024, None).unwrap();
        assert!(why.contains("filter type is 9"), "{why}");
    }

    #[test]
    fn idat_slices_count_trailing_bytes_across_chunks() {
        let mut z = zlib_stored(&[0; 4]);
        z.extend([0, 0, 0]);
        let h = Ihdr::parse(&[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]).unwrap();
        let (a, rest) = z.split_at(5);
        let (b, c) = rest.split_at(rest.len() - 2);
        let why = image_data_problem(&h, &[a, b, c], INFLATE_BUDGET, None).unwrap();
        assert!(why.contains("has 3 bytes of image data after"), "{why}");
    }

    #[test]
    fn an_incomplete_read_reports_only_what_it_holds() {
        let good = rgb1x1(&[]);
        assert!(problems(&good[..20], false).is_empty());
        assert!(problems(&good[..4], false).is_empty());
        let mut crc = good[..37].to_vec();
        crc[30] ^= 1;
        assert!(problems(&crc, false)[0].contains("CRC"));
        // The image data ends within the bytes read (IEND starts there),
        // so it is inflated.
        let short = png([0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0], &[], &[0; 3]);
        let p = problems(&short[..short.len() - 2], false);
        assert_eq!(p.len(), 1, "{p:#?}");
        assert!(p[0].contains("inflates to 3 bytes"));
    }

    /// 1x1 8-bit greyscale with `before` chunks.
    fn grey1x1(before: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        png([0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0], before, &[0; 2])
    }

    /// An 8-bit indexed-colour image `w` x `h` with `before` chunks (PLTE
    /// among them) and filtered image data `raw`.
    fn indexed(w: u8, h: u8, depth: u8, before: &[(&[u8; 4], Vec<u8>)], raw: &[u8]) -> Vec<u8> {
        png([0, 0, 0, w, 0, 0, 0, h, depth, 3, 0, 0, 0], before, raw)
    }

    fn with_zlib(head: &[u8], text: &[u8]) -> Vec<u8> {
        let mut d = head.to_vec();
        d.extend(zlib_stored(text));
        d
    }

    #[test]
    fn ancillary_field_values_that_conform_have_no_problems() {
        let ok = rgb1x1(&[
            (
                b"cHRM",
                [31270u32, 32900, 64000, 33000, 30000, 60000, 15000, 6000]
                    .iter()
                    .flat_map(|v| v.to_be_bytes())
                    .collect(),
            ),
            (b"gAMA", 45455u32.to_be_bytes().to_vec()),
            (b"sBIT", vec![5, 6, 8]),
            (b"sRGB", vec![3]),
            (b"bKGD", vec![0, 255, 0, 0, 0, 1]),
            (b"tRNS", vec![0, 1, 0, 2, 0, 3]),
            (b"pHYs", [0, 0, 0x0b, 0x13, 0, 0, 0x0b, 0x13, 1].to_vec()),
            (
                b"sPLT",
                [
                    b"Optimal 2\0\x08".as_slice(),
                    &[1, 2, 3, 4, 0, 9, 1, 2, 3, 4, 0, 9],
                ]
                .concat(),
            ),
            (b"sPLT", [b"other\0\x10".as_slice(), &[0; 10]].concat()),
            (b"tIME", vec![0x07, 0xe2, 12, 31, 23, 59, 60]),
            (b"tEXt", b"Title\0caf\xe9 au lait".to_vec()),
            (b"zTXt", with_zlib(b"Comment\0\0", b"some text")),
            (
                b"iTXt",
                b"Title\0\0\0en-uk\0Titel\0gr\xc3\xbc\xc3\x9fe".to_vec(),
            ),
            (
                b"iTXt",
                with_zlib(b"Title\0\x01\0x-klingon\0\0", "\u{e9}".as_bytes()),
            ),
            (b"iCCP", with_zlib(b"my profile\0\0", b"profile")),
        ]);
        assert!(problems(&ok, true).is_empty(), "{:#?}", problems(&ok, true));
        // A palette image with every index within the palette, its tRNS,
        // bKGD and hIST matching the palette, and a hIST entry of 0 for
        // the index no pixel uses.
        let p = indexed(
            4,
            1,
            2,
            &[
                (b"PLTE", vec![0; 9]),
                (b"tRNS", vec![0, 255]),
                (b"bKGD", vec![2]),
                (b"hIST", vec![0, 2, 0, 1, 0, 0]),
            ],
            &[0, 0b00_01_01_00],
        );
        assert!(problems(&p, true).is_empty(), "{:#?}", problems(&p, true));
    }

    #[test]
    fn ancillary_field_values_are_checked() {
        let rgb = |k: &'static [u8; 4], d: &[u8]| one(&rgb1x1(&[(k, d.to_vec())]));
        let cases: Vec<(String, &str)> = vec![
            // tRNS
            (rgb(b"tRNS", &[0; 4]), "tRNS chunk at byte 33 of 4 bytes; for colour type 2 it holds 6"),
            (one(&grey1x1(&[(b"tRNS", vec![1, 0])])), "with a sample value of 256; bit depth 8 holds 0 to 255"),
            (one(&indexed(1, 1, 8, &[(b"PLTE", vec![0; 6]), (b"tRNS", vec![0; 3])], &[0, 0])), "3 alpha values for 2 palette entries"),
            // cHRM, gAMA
            (rgb(b"cHRM", &[0; 31]), "cHRM chunk at byte 33 of 31 bytes"),
            (rgb(b"cHRM", &[[0x80, 0, 0, 0].as_slice(), &[0; 28]].concat()), "a value of 2147483648, over 2^31 - 1"),
            (rgb(b"gAMA", &[0; 3]), "gAMA chunk at byte 33 of 3 bytes"),
            // iCCP
            (rgb(b"iCCP", b"name"), "without the null separator after its profile name"),
            (rgb(b"iCCP", &with_zlib(b" name\0\0", b"x")), "profile name \" name\" has a leading, trailing or double space"),
            (rgb(b"iCCP", &with_zlib(b"name\0\x01", b"x")), "with compression method 1; PNG defines only 0"),
            (rgb(b"iCCP", b"name\0\0\x78\x01\x00"), "compressed profile's zlib datastream ends before it is complete"),
            (rgb(b"iCCP", &[with_zlib(b"name\0\0", b"x"), vec![0]].concat()), "followed by 1 more bytes"),
            (rgb(b"iCCP", b"name\0\0\x88\x01"), "a window of 2^16 bytes"),
            // sBIT
            (rgb(b"sBIT", &[0, 8, 8]), "with 0 significant bits"),
            (rgb(b"sBIT", &[8, 9, 8]), "with 9 significant bits; each is greater than zero and at most the sample depth, 8"),
            (rgb(b"sBIT", &[8, 8]), "of 2 bytes; for colour type 2 it holds 3"),
            // sRGB
            (rgb(b"sRGB", &[4]), "with rendering intent 4; PNG defines 0 to 3"),
            (rgb(b"sRGB", &[0, 0]), "sRGB chunk at byte 33 of 2 bytes"),
            // Keywords and text
            (rgb(b"tEXt", b"Title"), "without the null separator after its keyword"),
            (rgb(b"tEXt", b"\0text"), "keyword is 0 bytes long; it is 1 to 79 bytes"),
            (rgb(b"tEXt", &[[b'k'; 80].as_slice(), b"\0t"].concat()), "keyword is 80 bytes long"),
            (rgb(b"tEXt", b"no\xa0break\0t"), "holds byte 160, which is not a printable Latin-1 character"),
            (rgb(b"tEXt", b"two  spaces\0t"), "double space"),
            (rgb(b"tEXt", b"Title\0a\0b"), "whose text string holds a null character"),
            (rgb(b"zTXt", &with_zlib(b"Title\0\0", b"a\0b")), "whose text string holds a null character"),
            (rgb(b"zTXt", &with_zlib(b"Title\0\x02", b"ab")), "with compression method 2"),
            (rgb(b"zTXt", b"Title\0"), "without a compression method"),
            (rgb(b"iTXt", b"Title\0\x02\0\0\0t"), "with compression flag 2; it is 0 or 1"),
            (rgb(b"iTXt", &with_zlib(b"Title\0\x01\x01\0\0", b"t")), "with compression method 1; PNG defines only 0"),
            (rgb(b"iTXt", b"Title\0\0\0en_GB\0\0t"), "language tag \"en_GB\" is not hyphen-separated words"),
            (rgb(b"iTXt", b"Title\0\0\0toolongword\0\0t"), "language tag \"toolongword\""),
            (rgb(b"iTXt", b"Title\0\0\0en\0\xff\0t"), "translated keyword is not UTF-8"),
            (rgb(b"iTXt", b"Title\0\0\0en\0\0ok\xc3"), "whose text is not UTF-8 (from byte 2 of it)"),
            (rgb(b"iTXt", &with_zlib(b"Title\0\x01\0\0\0", b"a\0")), "whose text holds a null character"),
            (rgb(b"iTXt", b"Title\0\x01\0\0\0\x78\x01"), "compressed text's zlib datastream ends before"),
            (rgb(b"iTXt", b"Title\0\0\0en"), "without the null separator after its language tag"),
            (rgb(b"iTXt", b"Title\0\0"), "without its compression flag and method"),
            // bKGD
            (rgb(b"bKGD", &[0, 0, 1, 0, 0, 0]), "with a sample value of 256; bit depth 8 holds 0 to 255"),
            (rgb(b"bKGD", &[0, 0]), "of 2 bytes; for colour type 2 it holds 6"),
            (one(&indexed(1, 1, 8, &[(b"PLTE", vec![0; 6]), (b"bKGD", vec![2])], &[0, 0])), "with palette index 2, past its 2 palette entries"),
            // hIST
            (rgb(b"hIST", &[0, 1]), "has a hIST chunk without a PLTE chunk"),
            (one(&indexed(1, 1, 8, &[(b"PLTE", vec![0; 6]), (b"hIST", vec![0, 1])], &[0, 0])), "has a hIST chunk of 1 entries for 2 palette entries"),
            (rgb(b"hIST", &[0, 1, 2]), "hIST chunk at byte 33 of 3 bytes"),
            // pHYs
            (rgb(b"pHYs", &[0, 0, 0, 1, 0, 0, 0, 1, 2]), "with unit specifier 2; PNG defines 0 (unknown) and 1 (the metre)"),
            (rgb(b"pHYs", &[0; 8]), "pHYs chunk at byte 33 of 8 bytes; it holds 9"),
            (rgb(b"pHYs", &[0xff, 0, 0, 0, 0, 0, 0, 1, 0]), "with 4278190080 pixels per unit"),
            // sPLT
            (rgb(b"sPLT", b"p\0\x07"), "with sample depth 7; it is 8 or 16"),
            (rgb(b"sPLT", b"p\0\x08\0\0\0\0\0"), "whose 5 bytes of entries are not a whole number of 6-byte entries"),
            (rgb(b"sPLT", &[b"p\0\x08".as_slice(), &[0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 2]].concat()), "whose entry 2 has frequency 2 after one of 1"),
            (rgb(b"sPLT", b"p"), "without the null separator after its palette name"),
            (one(&rgb1x1(&[(b"sPLT", b"p\0\x08".to_vec()), (b"sPLT", b"p\0\x08".to_vec())])), "whose palette name \"p\" another sPLT chunk has"),
            // tIME
            (rgb(b"tIME", &[7, 0xe2, 13, 1, 0, 0, 0]), "with month 13; it is 1 to 12"),
            (rgb(b"tIME", &[7, 0xe2, 1, 0, 0, 0, 0]), "with day 0; it is 1 to 31"),
            (rgb(b"tIME", &[7, 0xe2, 1, 1, 24, 0, 0]), "with hour 24; it is 0 to 23"),
            (rgb(b"tIME", &[7, 0xe2, 1, 1, 0, 60, 0]), "with minute 60; it is 0 to 59"),
            (rgb(b"tIME", &[7, 0xe2, 1, 1, 0, 0, 61]), "with second 61; it is 0 to 60"),
            (rgb(b"tIME", &[0; 6]), "tIME chunk at byte 33 of 6 bytes; it holds 7"),
        ];
        for (got, want) in cases {
            assert!(got.contains(want), "{got:?} does not contain {want:?}");
        }
        // A chunk whose CRC is wrong is reported for that alone.
        let mut bad = rgb1x1(&[(b"sRGB", vec![9])]);
        bad[33 + 8 + 1] ^= 1;
        assert!(one(&bad).contains("CRC"));
        // What the text does not state as a requirement is not reported:
        // sRGB with iCCP, control characters in an iTXt text, a gAMA of 0
        // (no sRGB chunk); nor what binds only encoders: gAMA and cHRM
        // values other than the sRGB ones next to sRGB, a compression
        // method other than 0 on uncompressed iTXt text.
        let soft = rgb1x1(&[
            (b"gAMA", 45000u32.to_be_bytes().to_vec()),
            (
                b"cHRM",
                [1u32; 8].iter().flat_map(|v| v.to_be_bytes()).collect(),
            ),
            (b"iCCP", with_zlib(b"p\0\0", b"x")),
            (b"sRGB", vec![0]),
            (b"iTXt", b"Title\0\0\0\0\0a\x01b".to_vec()),
            (b"iTXt", b"Title\0\0\x01\0\0t".to_vec()),
        ]);
        assert!(
            problems(&soft, true).is_empty(),
            "{:#?}",
            problems(&soft, true)
        );
        assert!(problems(&grey1x1(&[(b"gAMA", vec![0; 4])]), true).is_empty());
    }

    #[test]
    fn field_faults_say_what_they_are_about() {
        let p = check(&rgb1x1(&[(b"tIME", vec![0; 7])]), true);
        assert_eq!(
            p[0].subject,
            Subject::Chunk {
                kind: *b"tIME",
                fault: ChunkFault::Content,
                relative_to: None
            }
        );
        let p = check(
            &indexed(
                1,
                1,
                8,
                &[(b"PLTE", vec![0; 6]), (b"bKGD", vec![2])],
                &[0, 0],
            ),
            true,
        );
        assert_eq!(
            p[0].subject,
            Subject::Chunk {
                kind: *b"bKGD",
                fault: ChunkFault::Content,
                relative_to: Some(*b"PLTE")
            }
        );
        let p = check(&indexed(1, 1, 8, &[(b"PLTE", vec![0; 3])], &[0, 1]), true);
        assert_eq!(p[0].subject, Subject::Palette);
    }

    #[test]
    fn palette_indices_are_checked_after_unfiltering() {
        let pal = |n: usize| (b"PLTE", vec![0u8; 3 * n]);
        let first = |b: &[u8]| {
            check(b, true)
                .into_iter()
                .map(|p| p.text)
                .collect::<Vec<_>>()
        };
        // 2 bits per index, 4 pixels in one byte: the second is index 3,
        // past a palette of 3.
        let p = first(&indexed(4, 1, 2, &[pal(3)], &[0, 0b00_11_00_00]));
        assert_eq!(
            p,
            ["has 1 pixel whose palette index is past its 3 PLTE entries (the first, index 3, at x 1, y 0); an out-of-range index is an error"]
        );
        // Sub: 1, 1+1, 2+1 -> the third pixel is index 3.
        assert!(
            first(&indexed(3, 1, 8, &[pal(3)], &[1, 1, 1, 1]))[0].contains("index 3, at x 2, y 0")
        );
        assert!(first(&indexed(3, 1, 8, &[pal(3)], &[1, 1, 1, 0])).is_empty());
        // Up: the second row adds the first.
        assert!(
            first(&indexed(1, 2, 8, &[pal(3)], &[0, 2, 2, 1]))[0].contains("index 3, at x 0, y 1")
        );
        // The first row of a reduced image adds nothing.
        assert!(first(&indexed(1, 1, 8, &[pal(3)], &[2, 2])).is_empty());
        // Average: floor((left + up) / 2).
        assert!(first(&indexed(2, 2, 8, &[pal(3)], &[0, 2, 0, 3, 2, 0]))[0]
            .contains("index 3, at x 0, y 1"));
        assert!(first(&indexed(2, 2, 8, &[pal(3)], &[0, 2, 0, 3, 0, 1])).is_empty());
        // Paeth: the second row predicts from above.
        let paeth = [0, 1, 2, 4, 0, 0];
        assert!(first(&indexed(2, 2, 8, &[pal(3)], &paeth)).is_empty());
        let p = first(&indexed(2, 2, 8, &[pal(2)], &paeth));
        assert!(
            p[0].starts_with("has 2 pixels") && p[0].contains("index 2, at x 1, y 0"),
            "{p:?}"
        );
        // Adam7: passes 1, 4, 6 and 7 of a 3x2 image; the pixel of pass 6
        // is at x 1, y 0.
        let raw = [0, 0, 0, 0, 0, 0b01_00_00_00, 0, 0];
        let interlaced = png([0, 0, 0, 3, 0, 0, 0, 2, 2, 3, 0, 0, 1], &[pal(1)], &raw);
        assert!(
            first(&interlaced)[0].contains("index 1, at x 1, y 0"),
            "{:?}",
            first(&interlaced)
        );
        // A palette as large as the bit depth can index is not unfiltered.
        assert!(first(&indexed(1, 1, 1, &[pal(2)], &[0, 0x80])).is_empty());
        // A bad filter type is reported on its own.
        let p = first(&indexed(1, 1, 8, &[pal(1)], &[7, 5]));
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(p[0].contains("filter type is 7"));
    }

    #[test]
    fn hist_entries_of_used_indices_are_nonzero() {
        let p = problems(
            &indexed(
                2,
                1,
                8,
                &[(b"PLTE", vec![0; 6]), (b"hIST", vec![0, 1, 0, 0])],
                &[0, 0, 1],
            ),
            true,
        );
        assert_eq!(
            p,
            ["has a hIST chunk with an entry of 0 for 1 palette index the pixels use (the first, index 1); an entry is nonzero when any pixel has that colour"]
        );
        // Image data that is not read to its end does not judge hIST.
        let short = indexed(
            2,
            1,
            8,
            &[(b"PLTE", vec![0; 6]), (b"hIST", vec![0, 1, 0, 0])],
            &[0, 0],
        );
        let p = problems(&short, true);
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(p[0].contains("inflates to 2 bytes"));
    }

    #[test]
    fn text_datastreams_are_inflated_within_their_budget() {
        let mut st = Ancillary {
            inflated: TEXT_INFLATE_BUDGET - 3,
            ..Ancillary::default()
        };
        assert_eq!(inflate_counted(&zlib_stored(b"abcd"), &mut st), Ok(None));
        assert_eq!(inflate_counted(&zlib_stored(b"a"), &mut st), Ok(None));
        let mut st = Ancillary::default();
        assert_eq!(
            inflate_counted(&zlib_stored(b"abcd"), &mut st),
            Ok(Some(b"abcd".to_vec()))
        );
        assert_eq!(st.inflated, 4);
    }
}
