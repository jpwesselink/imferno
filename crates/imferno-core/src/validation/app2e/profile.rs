//! The JPEG 2000 profiles of ITU-T T.800 | ISO/IEC 15444-1 that the
//! ST 2067-21 JPEG 2000 tables list: the Broadcast Contribution profiles
//! (Tables A.48 to A.50) and the IMF profiles (Tables A.51 to A.54), as
//! the Rsiz of a codestream (Table A.10) and the Picture Essence Coding
//! label of a descriptor (SMPTE Labels register) name them, which of them
//! each edition's table lists, and the constraints of each profile that
//! the main header and the tile-part headers of a codestream show.
//!
//! ST 2067-21:2020 cites ISO/IEC 15444-1:2016 (ITU-T T.800 (11/2015)),
//! 2023 and 2026 cite ISO/IEC 15444-1:2019 (ITU-T T.800 (06/2019)). Both
//! texts give these profiles the same Rsiz values and the same tables
//! A.48 to A.54. In the 2015 text every other Rsiz, among them any with
//! bit 14 or 15 set, is reserved; the 2019 text gives bit 15 to ISO/IEC
//! 15444-2 and bit 14 to extended capabilities identified by a CAP marker
//! segment (Table A.10 NOTE 1), and Rsiz 0FFFh to a profile in the PRF
//! marker, none of which is one of these profiles. Only 2023 and 2026 cite
//! ISO/IEC 15444-15, whose codestreams have Rsiz bit 14 and Pcap15 set in
//! the CAP marker (ITU-T T.814 A.2, A.3.1). ST 2067-21:2016 cites
//! ISO/IEC 15444-1:2004/Amd 7, read as its twin text ITU-T T.800 (2002)
//! Amendment 7 (10/2014): its Table A.10 rows for these profiles and its
//! Tables A.49 to A.54 are those of the 2015 text, but it has no Table
//! A.48 (the Broadcast Contribution restrictions, from Amd 3, which 2016
//! does not cite). ST 2067-20 cites ISO/IEC 15444-1:2004/Amd 3, whose text
//! imferno does not have: nothing here runs for it.

use crate::mxf::j2k::{self, Codestream};

/// A JPEG 2000 profile of T.800 Table A.10 that the ST 2067-21 tables can
/// list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Broadcast Contribution Single Tile Profile (Rsiz 01xxh).
    BcpSingleTile,
    /// Broadcast Contribution Multi-tile Profile (Rsiz 02xxh).
    BcpMultiTile,
    /// Broadcast Contribution Multi-tile Reversible Profile (Rsiz 0306h,
    /// 0307h).
    BcpMultiTileReversible,
    /// The 2k, 4k or 8k IMF Single Tile Lossy Profile (Rsiz 04xxh to
    /// 06xxh); the number is 2, 4 or 8.
    ImfLossy(u8),
    /// The 2k, 4k or 8k IMF Single/Multi Tile Reversible Profile (Rsiz
    /// 07xxh to 09xxh).
    ImfReversible(u8),
}

/// A profile with its operating level (Mainlevel; the Level of the
/// Broadcast Contribution profiles) and Sublevel (IMF profiles; 0 for the
/// others).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile {
    pub family: Family,
    pub mainlevel: u8,
    pub sublevel: u8,
}

/// The highest Sublevel Table A.53 allows at Mainlevel `ml` (1 to 11).
fn max_sublevel(ml: u8) -> u8 {
    if ml <= 3 {
        1
    } else {
        ml - 2
    }
}

/// The maximum components sampling rate of Mainlevel `ml` in MSamples/s,
/// the same in Tables A.49 and A.53: 65 times the level up to Mainlevel 4,
/// then 520, 1200 and doubling; `None` for Mainlevel 0 (unspecified) and
/// past 11.
fn level_sampling_rate(ml: u8) -> Option<u64> {
    match ml {
        1..=4 => Some(65 * u64::from(ml)),
        5 => Some(520),
        6..=11 => Some(1200 << (ml - 6)),
        _ => None,
    }
}

impl Family {
    /// The byte of Rsiz bits 8 to 15 (Table A.10).
    fn rsiz_high(self) -> u8 {
        match self {
            Family::BcpSingleTile => 0x01,
            Family::BcpMultiTile => 0x02,
            Family::BcpMultiTileReversible => 0x03,
            Family::ImfLossy(k) => 0x03 + k.ilog2() as u8,
            Family::ImfReversible(k) => 0x06 + k.ilog2() as u8,
        }
    }

    fn name(self) -> String {
        match self {
            Family::BcpSingleTile => "Broadcast Contribution Single Tile Profile".into(),
            Family::BcpMultiTile => "Broadcast Contribution Multi-tile Profile".into(),
            Family::BcpMultiTileReversible => {
                "Broadcast Contribution Multi-tile Reversible Profile".into()
            }
            Family::ImfLossy(k) => format!("{k}k IMF Single Tile Lossy Profile"),
            Family::ImfReversible(k) => format!("{k}k IMF Single/Multi Tile Reversible Profile"),
        }
    }

    pub(crate) fn is_imf(self) -> bool {
        matches!(self, Family::ImfLossy(_) | Family::ImfReversible(_))
    }

    /// The table of T.800 that gives its codestream restrictions.
    fn table(self) -> &'static str {
        match self {
            Family::ImfLossy(_) => "Table A.51",
            Family::ImfReversible(_) => "Table A.52",
            _ => "Table A.48",
        }
    }
}

impl Profile {
    /// The profile Rsiz `rsiz` names (T.800 Table A.10); `None` for an
    /// Rsiz of no Broadcast Contribution or IMF profile, among them every
    /// Rsiz with bit 14 or 15 set.
    pub fn from_rsiz(rsiz: u16) -> Option<Profile> {
        let [hi, lo] = rsiz.to_be_bytes();
        let (family, mainlevel, sublevel) = match hi {
            0x01 if lo >> 4 == 0 => (Family::BcpSingleTile, lo, 0),
            0x02 if lo >> 4 == 0 => (Family::BcpMultiTile, lo, 0),
            0x03 if lo == 6 || lo == 7 => (Family::BcpMultiTileReversible, lo, 0),
            0x04..=0x06 => (Family::ImfLossy(1 << (hi - 0x03)), lo & 0x0f, lo >> 4),
            0x07..=0x09 => (Family::ImfReversible(1 << (hi - 0x06)), lo & 0x0f, lo >> 4),
            _ => return None,
        };
        Some(Profile {
            family,
            mainlevel,
            sublevel,
        })
    }

    /// The Rsiz of the profile.
    pub fn rsiz(self) -> u16 {
        u16::from_be_bytes([
            self.family.rsiz_high(),
            (self.sublevel << 4) | self.mainlevel,
        ])
    }

    /// The table of T.800 that gives its codestream restrictions.
    pub fn table(self) -> &'static str {
        self.family.table()
    }

    /// The maximum components sampling rate of its level, in MSamples/s
    /// (Mega is 10^6), and the table of T.800 that gives it (Tables A.49,
    /// A.50, A.53); `None` when the table leaves it unspecified (Mainlevel
    /// 0) or has no such level.
    pub fn max_sampling_rate(self) -> Option<(u64, &'static str)> {
        match self.family {
            Family::BcpMultiTileReversible => Some((520, "Table A.50")),
            Family::BcpSingleTile | Family::BcpMultiTile => {
                level_sampling_rate(self.mainlevel).map(|r| (r, "Table A.49"))
            }
            Family::ImfLossy(_) | Family::ImfReversible(_) => {
                level_sampling_rate(self.mainlevel).map(|r| (r, "Table A.53"))
            }
        }
    }

    /// The maximum compressed bit rate of its level (Broadcast
    /// Contribution, Tables A.49 and A.50) or Sublevel (IMF, Table A.54),
    /// in Mbit/s, and that table; `None` when the table leaves it
    /// unspecified (Mainlevel 0, Level 7 of Table A.50, Sublevel 0) or has
    /// no such level. The tables give it as the maximum instantaneous bit
    /// rate: the size of the codestream of a frame times the frame rate
    /// (T.800 3.53).
    pub fn max_bit_rate(self) -> Option<(u64, &'static str)> {
        match self.family {
            Family::BcpMultiTileReversible => (self.mainlevel == 6).then_some((1600, "Table A.50")),
            Family::BcpSingleTile | Family::BcpMultiTile => match self.mainlevel {
                1..=3 => Some((200, "Table A.49")),
                l @ 4..=11 => Some((400 << (l - 4), "Table A.49")),
                _ => None,
            },
            Family::ImfLossy(_) | Family::ImfReversible(_) => match self.sublevel {
                s @ 1..=9 => Some((200 << (s - 1), "Table A.54")),
                _ => None,
            },
        }
    }

    /// "4k IMF Single Tile Lossy Profile Mainlevel 6 Sublevel 3".
    pub fn name(self) -> String {
        if self.family.is_imf() {
            format!(
                "{} Mainlevel {} Sublevel {}",
                self.family.name(),
                self.mainlevel,
                self.sublevel
            )
        } else {
            format!("{} Level {}", self.family.name(), self.mainlevel)
        }
    }
}

/// What a Picture Essence Coding label says of the coding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelCoding {
    /// A Broadcast Contribution or IMF profile, level and sublevel.
    Part1(Profile),
    /// HT-J2K (ISO/IEC 15444-15), 04010202.03010801.
    Ht,
}

/// The (Mainlevel, Sublevel) of the last byte of an IMF profile label:
/// the register numbers the combinations Table A.53 allows from 01h
/// (Mainlevel 0, Sublevel 0) on, Sublevel fastest.
fn label_level(index: u8) -> Option<(u8, u8)> {
    if index == 1 {
        return Some((0, 0));
    }
    let mut i = 2;
    for ml in 1..=11u8 {
        for sl in 0..=max_sublevel(ml) {
            if i == index {
                return Some((ml, sl));
            }
            i += 1;
        }
    }
    None
}

/// What the Picture Essence Coding label `ul` says of the coding: the
/// Broadcast Contribution and IMF profile labels (04010202.030101xx with
/// xx 11h to 17h, 04010202.0301ppxx with pp 02h to 07h) and the HT-J2K
/// label; `None` for any other label (the JPEG 2000 node labels, the
/// Digital Cinema profiles, other codings).
pub fn from_label(ul: &str) -> Option<LabelCoding> {
    let u = crate::assetmap::SmpteUl::parse(ul).ok()?.normalized().0;
    if u[..4] != [0x06, 0x0e, 0x2b, 0x34] || u[8..14] != [0x04, 0x01, 0x02, 0x02, 0x03, 0x01] {
        return None;
    }
    let (family, mainlevel, sublevel) = match (u[14], u[15]) {
        (0x01, l @ 0x11..=0x15) => (Family::BcpSingleTile, l - 0x10, 0),
        (0x01, l @ 0x16..=0x17) => (Family::BcpMultiTileReversible, l - 0x10, 0),
        (0x08, 0x01) => return Some(LabelCoding::Ht),
        (p @ 0x02..=0x04, i) => {
            let (ml, sl) = label_level(i)?;
            (Family::ImfLossy(1 << (p - 1)), ml, sl)
        }
        (p @ 0x05..=0x07, i) => {
            let (ml, sl) = label_level(i)?;
            (Family::ImfReversible(1 << (p - 4)), ml, sl)
        }
        _ => return None,
    };
    Some(LabelCoding::Part1(Profile {
        family,
        mainlevel,
        sublevel,
    }))
}

/// Whether `ul` is a label under the JPEG 2000 picture coding node
/// (04010202.0301xxxx).
pub fn is_j2k_label(ul: &str) -> bool {
    crate::assetmap::SmpteUl::parse(ul)
        .ok()
        .map(|u| u.normalized().0)
        .is_some_and(|u| {
            u[..4] == [0x06, 0x0e, 0x2b, 0x34] && u[8..14] == [0x04, 0x01, 0x02, 0x02, 0x03, 0x01]
        })
}

/// The coding a JPEG 2000 table entry is checked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coding {
    Part1(Profile),
    /// HT-J2K: from 2023 on, an Rsiz with bit 14 (and not bit 15) set and
    /// a CAP marker segment with Pcap15 set, or the HT-J2K label.
    Ht,
}

/// Pcap15, the bit of ISO/IEC 15444-15 in Pcap (ITU-T T.814 A.3.1: "the
/// 15th most significant bit of the Pcap field").
const PCAP15: u32 = 1 << 17;

/// One column of a JPEG 2000 table: its image frame widths and heights.
struct Column {
    width: std::ops::RangeInclusive<u32>,
    height: std::ops::RangeInclusive<u32>,
    /// Whether the column lists the coding.
    lists: fn(Coding, ht: bool) -> bool,
}

fn imf_level(p: Profile, k: u8, max_ml: u8) -> bool {
    let ml_ok = (1..=max_ml).contains(&p.mainlevel);
    match p.family {
        // "Sublevel 0 only".
        Family::ImfReversible(x) if x == k => ml_ok && p.sublevel == 0,
        // "All allowed at a given Mainlevel with the exception of
        // Sublevel 0": those Table A.53 allows at the Mainlevel.
        Family::ImfLossy(x) if x == k => {
            ml_ok && (1..=max_sublevel(p.mainlevel)).contains(&p.sublevel)
        }
        _ => false,
    }
}

const BCP_COLUMN: Column = Column {
    width: 1..=3840,
    height: 1..=2160,
    lists: |c, ht| match c {
        Coding::Ht => ht,
        Coding::Part1(p) => match p.family {
            Family::BcpSingleTile => (1..=5).contains(&p.mainlevel),
            Family::BcpMultiTileReversible => true,
            _ => false,
        },
    },
};
const IMF_2K_COLUMN: Column = Column {
    width: 1..=2048,
    height: 1..=1556,
    lists: |c, ht| match c {
        Coding::Ht => ht,
        Coding::Part1(p) => imf_level(p, 2, 6),
    },
};
const IMF_4K_COLUMN: Column = Column {
    width: 2049..=4096,
    height: 1..=3112,
    lists: |c, ht| match c {
        Coding::Ht => ht,
        Coding::Part1(p) => imf_level(p, 4, 8),
    },
};
const IMF_8K_COLUMN: Column = Column {
    width: 4097..=8192,
    height: 1..=6224,
    lists: |c, ht| match c {
        Coding::Ht => ht,
        Coding::Part1(p) => imf_level(p, 8, 10),
    },
};

/// Which JPEG 2000 table of ST 2067-21 applies: 2016 Table 5, 2020
/// Table 6 (the same combinations), 2023 Table 6 (adds HT-J2K), 2026
/// Table 5 (adds HT-J2K and the 8k column).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Table {
    V2016,
    V2020,
    V2023,
    V2026,
}

impl Table {
    pub fn name(self) -> &'static str {
        match self {
            Table::V2020 | Table::V2023 => "Table 6",
            Table::V2016 | Table::V2026 => "Table 5",
        }
    }

    /// The ITU-T T.800 | ISO/IEC 15444-1 text the edition cites.
    pub fn t800(self) -> &'static str {
        match self {
            Table::V2016 => "ITU-T T.800 (2002) Amd 7 (10/2014) | ISO/IEC 15444-1:2004/Amd 7:2015",
            Table::V2020 => "ITU-T T.800 (11/2015) | ISO/IEC 15444-1:2016",
            Table::V2023 | Table::V2026 => "ITU-T T.800 (06/2019) | ISO/IEC 15444-1:2019",
        }
    }

    /// The coding a codestream of Rsiz `rsiz` and CAP Pcap `pcap` (`None`
    /// without a CAP marker segment) has, as the edition's texts give it:
    /// a Broadcast Contribution or IMF profile (Table A.10), or, from 2023
    /// on, HT-J2K: Rsiz bits 15 and 14 01 (extended capabilities identified
    /// by the CAP marker segment, T.800 (06/2019) Table A.10 NOTE 1) with
    /// Pcap15 set (ITU-T T.814 A.2, A.3.1). 2020 cites neither the 2019
    /// text nor ISO/IEC 15444-15: an Rsiz with bit 14 set is a value its
    /// Table A.10 reserves.
    pub fn coding(self, rsiz: u16, pcap: Option<u32>) -> Option<Coding> {
        let ht = rsiz & 0xc000 == 0x4000 && pcap.is_some_and(|p| p & PCAP15 != 0);
        if ht && self.cites_ht() {
            Some(Coding::Ht)
        } else {
            Profile::from_rsiz(rsiz).map(Coding::Part1)
        }
    }

    /// What Rsiz `rsiz`, with CAP Pcap `pcap`, says of the coding, as the
    /// edition's ITU-T T.800 text gives it.
    pub fn describe(self, rsiz: u16, pcap: Option<u32>) -> String {
        match self.coding(rsiz, pcap) {
            Some(Coding::Part1(p)) => return p.name(),
            Some(Coding::Ht) => {
                return "HT-J2K (Rsiz bit 14, and Pcap15 in the CAP marker segment)".into()
            }
            None => {}
        }
        if rsiz == 0 {
            return "no profile (the capabilities of ISO/IEC 15444-1 without restriction)".into();
        }
        if rsiz <= 7 {
            return "a profile other than the Broadcast Contribution and IMF profiles".into();
        }
        let reserved = format!("a value that {} Table A.10 reserves", self.t800());
        if !self.cites_ht() {
            return reserved;
        }
        match rsiz >> 14 {
            0b10 | 0b11 => "ISO/IEC 15444-2 capabilities (Rsiz bit 15)".into(),
            0b01 => match pcap {
                None => "extended capabilities (Rsiz bit 14) with no CAP marker segment to \
                         identify them"
                    .into(),
                Some(p) => format!(
                    "extended capabilities (Rsiz bit 14) that the CAP marker segment does not \
                     identify as ISO/IEC 15444-15 (Pcap {p:08X}h, Pcap15 not set)"
                ),
            },
            _ if rsiz == 0x0fff => "a profile signalled in the PRF marker segment".into(),
            _ => reserved,
        }
    }

    /// Whether the edition cites ISO/IEC 15444-15 (HT-J2K) and a T.800 text
    /// that gives Rsiz bit 14 a meaning: 2023 and 2026.
    pub fn cites_ht(self) -> bool {
        matches!(self, Table::V2023 | Table::V2026)
    }

    /// Whether the edition's ISO/IEC 15444-1 text has Table A.48, the
    /// codestream restrictions of the Broadcast Contribution profiles: not
    /// the Amd 7 of 2016, which adds the IMF profiles to a text that Amd 3
    /// gave them (2016 does not cite Amd 3).
    pub fn has_bcp_restrictions(self) -> bool {
        self != Table::V2016
    }

    /// Whether the table lists `coding` for an image frame of `width` by
    /// `height`.
    pub fn lists(self, coding: Coding, width: u32, height: u32) -> bool {
        let (columns, ht): (&[Column], bool) = match self {
            Table::V2016 | Table::V2020 => (&[BCP_COLUMN, IMF_2K_COLUMN, IMF_4K_COLUMN], false),
            Table::V2023 => (&[BCP_COLUMN, IMF_2K_COLUMN, IMF_4K_COLUMN], true),
            Table::V2026 => (
                &[BCP_COLUMN, IMF_2K_COLUMN, IMF_4K_COLUMN, IMF_8K_COLUMN],
                true,
            ),
        };
        columns.iter().any(|c| {
            c.width.contains(&width) && c.height.contains(&height) && (c.lists)(coding, ht)
        })
    }
}

/// The coding parameters of a COD or COC marker segment that the profiles
/// constrain (T.800 A.6.1, A.6.2).
#[derive(Clone, Copy)]
struct Spcod<'a> {
    precincts_defined: bool,
    levels: u8,
    xcb: u8,
    ycb: u8,
    style: u8,
    transform: u8,
    precincts: &'a [u8],
}

/// `scod` and the SPcod (or SPcoc) bytes `sp`.
fn spcod(scod: u8, sp: &[u8]) -> Option<Spcod<'_>> {
    Some(Spcod {
        precincts_defined: scod & 1 == 1,
        levels: *sp.first()?,
        xcb: sp.get(1)? + 2,
        ycb: sp.get(2)? + 2,
        style: *sp.get(3)?,
        transform: *sp.get(4)?,
        precincts: sp.get(5..).unwrap_or_default(),
    })
}

fn transform_name(t: u8) -> &'static str {
    match t {
        0 => "9-7 irreversible",
        1 => "5-3 reversible",
        _ => "unknown",
    }
}

/// Whether the sub-sampling (XRsiz, YRsiz per component) is one the
/// profile allows: XRsiz 1 for all components, or XRsiz 1 for the first
/// component (and, Broadcast Contribution, the fourth) and 2 for the
/// others, with YRsiz 1 throughout. The tables' "XRsiz1", "XRsiz4" count
/// the components from one: XRsiz1 is the first component (Y' or R',
/// component 0 of the ST 2067-21 component ordering table, which numbers
/// from zero). Counted from zero, XRsiz1 would be C'B and Y' would be
/// sub-sampled: no usable layout.
fn sub_sampling_ok(components: &[(u8, u8, u8)], bcp: bool) -> bool {
    if components.iter().any(|c| c.2 != 1) {
        return false;
    }
    let xr: Vec<u8> = components.iter().map(|c| c.1).collect();
    xr.iter().all(|&x| x == 1)
        || xr.iter().enumerate().all(|(i, &x)| {
            let n = i + 1;
            let full = n == 1 || (bcp && n == 4);
            x == if full { 1 } else { 2 }
        })
}

/// The constraints of `p` (T.800 Tables A.48 to A.54) that the main header
/// and the tile-part headers of `cs` break, one line each. Not here: the
/// maximum components sampling rate and compressed bit rate of the level,
/// which need the frame rate and the size of each frame
/// ([`Profile::max_sampling_rate`], [`Profile::max_bit_rate`]). Not
/// checked: that every image of the codestream has the same decomposition
/// levels.
#[cfg(test)]
pub fn breaches(p: Profile, cs: &Codestream) -> Vec<String> {
    breaches_in(p, cs, true)
}

/// [`breaches`], with the Broadcast Contribution restrictions of Table A.48
/// only when `a48`: a text without it (ISO/IEC 15444-1:2004/Amd 7, which
/// ST 2067-21:2016 cites) gives their levels (Tables A.49, A.50) and no
/// more.
pub fn breaches_in(p: Profile, cs: &Codestream, a48: bool) -> Vec<String> {
    let mut out = Vec::new();
    let s = &cs.siz;
    let bcp = !p.family.is_imf();

    // The level and sublevel the profile allows (Tables A.49, A.50,
    // A.53, A.54).
    match p.family {
        Family::BcpSingleTile | Family::BcpMultiTile if p.mainlevel > 11 => out.push(format!(
            "Rsiz {:04X}h: Table A.49 has no Mainlevel {}",
            p.rsiz(),
            p.mainlevel
        )),
        Family::ImfLossy(_) | Family::ImfReversible(_) => {
            if p.mainlevel > 11 {
                out.push(format!(
                    "Rsiz {:04X}h: Table A.53 has no Mainlevel {}",
                    p.rsiz(),
                    p.mainlevel
                ));
            } else if p.mainlevel > 0 && p.sublevel > max_sublevel(p.mainlevel) {
                out.push(format!(
                    "Rsiz {:04X}h: Table A.53 allows Sublevels 0 to {} at Mainlevel {}, not \
                     Sublevel {}",
                    p.rsiz(),
                    max_sublevel(p.mainlevel),
                    p.mainlevel,
                    p.sublevel
                ));
            }
        }
        _ => {}
    }
    if bcp && !a48 {
        return out;
    }

    // SIZ.
    let k = match p.family {
        Family::ImfLossy(k) | Family::ImfReversible(k) => Some(u32::from(k)),
        _ => None,
    };
    if let Some(k) = k {
        let (w, h) = (1024 * k, [0, 0, 1556, 0, 3112, 0, 0, 0, 6224][k as usize]);
        if s.xsiz > w || s.ysiz > h {
            out.push(format!(
                "Image size: Xsiz {} and Ysiz {}; the profile allows Xsiz up to {w} and Ysiz up \
                 to {h}",
                s.xsiz, s.ysiz
            ));
        }
    }
    if s.xosiz != 0 || s.yosiz != 0 || s.xtosiz != 0 || s.ytosiz != 0 {
        out.push(format!(
            "Image and tile origin: XOsiz {}, YOsiz {}, XTOsiz {}, YTOsiz {}; all are 0",
            s.xosiz, s.yosiz, s.xtosiz, s.ytosiz
        ));
    }
    let one_tile = s.xtsiz as u64 + s.xtosiz as u64 >= s.xsiz as u64
        && s.ytsiz as u64 + s.ytosiz as u64 >= s.ysiz as u64;
    let tiles_x = (s.xsiz.saturating_sub(s.xtosiz)).div_ceil(s.xtsiz.max(1));
    let tiles_y = (s.ysiz.saturating_sub(s.ytosiz)).div_ceil(s.ytsiz.max(1));
    let tiles = u64::from(tiles_x) * u64::from(tiles_y);
    let tiling = format!(
        "Tiles: XTsiz {}, YTsiz {} ({tiles} tile{})",
        s.xtsiz,
        s.ytsiz,
        if tiles == 1 { "" } else { "s" }
    );
    match p.family {
        Family::BcpSingleTile | Family::ImfLossy(_) if !one_tile => {
            out.push(format!(
                "{tiling}; the profile has one tile for the whole image"
            ));
        }
        Family::BcpMultiTile | Family::BcpMultiTileReversible if !one_tile => {
            let x = u64::from(s.xtsiz) + u64::from(s.xtosiz);
            let y = u64::from(s.ytsiz) + u64::from(s.ytosiz);
            let four = tiles == 4
                && (u64::from(s.xsiz)..=2 * u64::from(s.xsiz)).contains(&(2 * x))
                && (u64::from(s.ysiz)..=4 * u64::from(s.ysiz)).contains(&(4 * y))
                && s.xsiz
                    .saturating_sub(s.xtosiz)
                    .is_multiple_of(s.xtsiz.max(1))
                && s.ysiz
                    .saturating_sub(s.ytosiz)
                    .is_multiple_of(s.ytsiz.max(1));
            if !four {
                out.push(format!(
                    "{tiling}; the profile has 1 tile, or 4 tiles of the same size with \
                     Xsiz/2 <= XTsiz + XTOsiz <= Xsiz and Ysiz/4 <= YTsiz + YTOsiz <= Ysiz"
                ));
            }
        }
        Family::ImfReversible(k) if !one_tile => {
            let sizes: &[u32] = match k {
                2 => &[1024],
                4 => &[1024, 2048],
                _ => &[1024, 2048, 4096],
            };
            if !(s.xtsiz == s.ytsiz && sizes.contains(&s.xtsiz)) {
                out.push(format!(
                    "{tiling}; the profile has one tile for the whole image or tiles of \
                     XTsiz = YTsiz = {}",
                    sizes
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(" or ")
                ));
            }
        }
        _ => {}
    }
    if !sub_sampling_ok(&s.components, bcp) {
        out.push(format!(
            "Sub-sampling: (XRsiz, YRsiz) {}; the profile has XRsiz 1 for all components, or 1 \
             for the first{} and 2 for the others, and YRsiz 1",
            s.components
                .iter()
                .map(|c| format!("({}, {})", c.1, c.2))
                .collect::<Vec<_>>()
                .join(" "),
            if bcp { " and the fourth" } else { "" }
        ));
    }
    let max_components = if bcp { 4 } else { 3 };
    if s.components.len() > max_components {
        out.push(format!(
            "Number of components: Csiz {}; the profile allows up to {max_components}",
            s.components.len()
        ));
    }
    let max_ssiz = if bcp { 11 } else { 15 };
    if s.components.iter().any(|c| !(7..=max_ssiz).contains(&c.0)) {
        out.push(format!(
            "Bit depth: Ssiz {}; the profile has 7 <= Ssiz <= {max_ssiz} (8 to {} bits, \
             unsigned)",
            s.components
                .iter()
                .map(|c| format!("{:02X}h", c.0))
                .collect::<Vec<_>>()
                .join(", "),
            max_ssiz + 1
        ));
    }

    // Markers.
    if cs.in_main(j2k::RGN) || cs.in_tile_parts(j2k::RGN) {
        out.push("RGN marker segment present; the profile has no region of interest".into());
    }
    if cs.in_main(j2k::PPM) || cs.in_tile_parts(j2k::PPT) {
        out.push("Packed packet headers (PPM or PPT) present; the profile has none".into());
    }
    let in_tiles: Vec<String> = [j2k::COD, j2k::COC, j2k::QCD, j2k::QCC]
        .into_iter()
        .filter(|m| cs.in_tile_parts(*m))
        .map(j2k::marker_name)
        .collect();
    if !in_tiles.is_empty() {
        out.push(format!(
            "Marker locations: {} in a tile-part header; the profile has COD, COC, QCD and QCC \
             in the main header only",
            in_tiles.join(", ")
        ));
    }
    if cs.in_main(j2k::POC) || cs.in_tile_parts(j2k::POC) {
        out.push("POC marker segment present; the profile does not allow one".into());
    }
    if !cs.in_main(j2k::TLM) {
        out.push("Tile-part lengths: no TLM marker segment in the main header".into());
    }

    // COD and COC.
    let Some(cod) = cs.main_segment(j2k::COD) else {
        return out;
    };
    if let Some(&prog) = cod.get(1) {
        if prog != 4 {
            out.push(format!(
                "Progression order: {}; the profile has CPRL",
                super::progression_name(prog)
            ));
        }
    }
    if let Some(layers) = cod.get(2..4).map(|b| u16::from_be_bytes([b[0], b[1]])) {
        if layers != 1 {
            out.push(format!(
                "Number of layers: {layers}; the profile has exactly 1"
            ));
        }
    }
    let Some(default) = cod.first().and_then(|&scod| spcod(scod, cod.get(5..)?)) else {
        return out;
    };
    let wide = s.components.len() > 256;
    let mut codings = vec![("COD".to_string(), default)];
    for coc in cs.main_segments(j2k::COC) {
        let (comp, rest) = if wide {
            (
                coc.get(..2).map(|b| u16::from_be_bytes([b[0], b[1]])),
                coc.get(2..),
            )
        } else {
            (coc.first().map(|&b| u16::from(b)), coc.get(1..))
        };
        if let Some(c) = comp.zip(rest).and_then(|(comp, rest)| {
            spcod(*rest.first()?, rest.get(1..)?).map(|sp| (format!("COC of component {comp}"), sp))
        }) {
            codings.push(c);
        }
    }

    let max_levels = match p.family {
        Family::ImfLossy(k) => Some(match k {
            2 => 5,
            4 => 6,
            _ => 7,
        }),
        // The row of the largest XTsiz the tile reaches; none below 1024.
        Family::ImfReversible(k) => [(8192, 7, 8), (4096, 6, 4), (2048, 5, 2), (1024, 4, 2)]
            .into_iter()
            .find(|&(t, _, from)| s.xtsiz >= t && k >= from)
            .map(|(_, l, _)| l),
        _ => Some(5),
    };
    let transform = match p.family {
        Family::BcpMultiTileReversible | Family::ImfReversible(_) => 1,
        _ => 0,
    };
    for (what, c) in &codings {
        let mut rows = Vec::new();
        match max_levels {
            Some(max) if !(1..=max).contains(&c.levels) => rows.push(format!(
                "{} decomposition levels (the profile allows 1 to {max}{})",
                c.levels,
                if matches!(p.family, Family::ImfReversible(_)) {
                    format!(" for XTsiz {}", s.xtsiz)
                } else {
                    String::new()
                }
            )),
            None if c.levels < 1 => rows.push(format!(
                "{} decomposition levels (the profile allows at least 1)",
                c.levels
            )),
            _ => {}
        }
        if c.levels != default.levels {
            rows.push(format!(
                "{} decomposition levels where COD has {} (every component has the same number)",
                c.levels, default.levels
            ));
        }
        let block_ok = if bcp {
            (5..=7).contains(&c.xcb) && (5..=6).contains(&c.ycb) && c.xcb + c.ycb <= 12
        } else {
            c.xcb == 5 && c.ycb == 5
        };
        if !block_ok {
            rows.push(format!(
                "code-block size xcb {}, ycb {} (the profile has {})",
                c.xcb,
                c.ycb,
                if bcp {
                    "5 <= xcb <= 7, 5 <= ycb <= 6 and xcb + ycb <= 12"
                } else {
                    "xcb = ycb = 5"
                }
            ));
        }
        if block_ok && (c.xcb, c.ycb) != (default.xcb, default.ycb) {
            rows.push("a code-block size other than COD's (the same for all components)".into());
        }
        if c.style != 0 {
            rows.push(format!(
                "code-block style {:02X}h (the profile has 00h)",
                c.style
            ));
        }
        if c.transform != transform {
            rows.push(format!(
                "the {} transform (the profile has the {} transform)",
                transform_name(c.transform),
                transform_name(transform)
            ));
        }
        let precincts_ok = c.precincts_defined
            && c.precincts.len() == usize::from(c.levels) + 1
            && c.precincts
                .iter()
                .enumerate()
                .all(|(i, &pp)| pp == if i == 0 { 0x77 } else { 0x88 });
        if !precincts_ok {
            rows.push(format!(
                "precincts {} (the profile has PPx = PPy = 7 for the NLLL band and 8 above)",
                if c.precincts_defined {
                    c.precincts
                        .iter()
                        .map(|b| format!("{b:02X}h"))
                        .collect::<Vec<_>>()
                        .join(" ")
                } else {
                    "not defined (PPx = PPy = 15)".into()
                }
            ));
        }
        for row in rows {
            out.push(format!("{what}: {row}"));
        }
    }

    // Tile-parts: one per component of each tile, and at most 4 (Broadcast
    // Contribution single tile), 16 (multi-tile) or 3 (IMF single tile).
    let csiz = s.components.len();
    let mut per_tile = std::collections::BTreeMap::<u16, usize>::new();
    for t in &cs.tile_parts {
        *per_tile.entry(t.isot).or_default() += 1;
    }
    let max_parts = match p.family {
        Family::BcpSingleTile => Some(4),
        Family::BcpMultiTile | Family::BcpMultiTileReversible => Some(16),
        Family::ImfLossy(_) => Some(3),
        Family::ImfReversible(_) => None,
    };
    let wrong: Vec<String> = per_tile
        .iter()
        .filter(|(_, n)| **n != csiz)
        .map(|(t, n)| format!("tile {t} has {n}"))
        .collect();
    if !wrong.is_empty() {
        out.push(format!(
            "Tile-parts: one for each component of each tile ({csiz}); {}",
            wrong.join(", ")
        ));
    }
    if let Some(max) = max_parts.filter(|m| cs.tile_parts.len() > *m) {
        out.push(format!(
            "Tile-parts: {} in the codestream; the profile allows up to {max}",
            cs.tile_parts.len()
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rates of Tables A.49, A.50, A.53 and A.54.
    #[test]
    fn levels_give_the_rates_of_the_tables() {
        let rates = |rsiz: u16| {
            let p = Profile::from_rsiz(rsiz).unwrap();
            (
                p.max_sampling_rate().map(|r| r.0),
                p.max_bit_rate().map(|r| r.0),
            )
        };
        // Broadcast Contribution Single Tile and Multi-tile (Table A.49).
        assert_eq!(rates(0x0100), (None, None));
        assert_eq!(rates(0x0101), (Some(65), Some(200)));
        assert_eq!(rates(0x0103), (Some(195), Some(200)));
        assert_eq!(rates(0x0104), (Some(260), Some(400)));
        assert_eq!(rates(0x0105), (Some(520), Some(800)));
        assert_eq!(rates(0x0206), (Some(1200), Some(1600)));
        assert_eq!(rates(0x020b), (Some(38400), Some(51200)));
        assert_eq!(rates(0x010c), (None, None));
        // Multi-tile Reversible (Table A.50).
        assert_eq!(rates(0x0306), (Some(520), Some(1600)));
        assert_eq!(rates(0x0307), (Some(520), None));
        // IMF: Mainlevel (Table A.53), Sublevel (Table A.54).
        assert_eq!(rates(0x0411), (Some(65), Some(200)));
        assert_eq!(rates(0x0436), (Some(1200), Some(800)));
        assert_eq!(rates(0x0706), (Some(1200), None));
        assert_eq!(rates(0x069b), (Some(38400), Some(51200)));
        assert_eq!(rates(0x0400), (None, None));
    }

    #[test]
    fn rsiz_names_the_profiles_of_table_a10() {
        let p = Profile::from_rsiz(0x0536).unwrap();
        assert_eq!(p.family, Family::ImfLossy(4));
        assert_eq!((p.mainlevel, p.sublevel), (6, 3));
        assert_eq!(p.rsiz(), 0x0536);
        assert_eq!(
            p.name(),
            "4k IMF Single Tile Lossy Profile Mainlevel 6 Sublevel 3"
        );
        for rsiz in [
            0x0103u16, 0x0205, 0x0306, 0x0307, 0x0611, 0x0705, 0x0806, 0x0907,
        ] {
            assert_eq!(Profile::from_rsiz(rsiz).unwrap().rsiz(), rsiz, "{rsiz:04x}");
        }
        assert_eq!(
            Profile::from_rsiz(0x0103).unwrap().name(),
            "Broadcast Contribution Single Tile Profile Level 3"
        );
        // No profile: Part 1 only, Digital Cinema, a reserved value, HT.
        for rsiz in [
            0x0000u16, 0x0003, 0x0305, 0x0113, 0x0a00, 0x4000, 0x4536, 0x0fff,
        ] {
            assert_eq!(Profile::from_rsiz(rsiz), None, "{rsiz:04x}");
        }
    }

    /// Every JPEG 2000 profile label of the SMPTE Labels register this
    /// crate carries is read as the profile, Mainlevel and Sublevel its
    /// name gives.
    #[test]
    fn labels_are_read_as_the_register_names_them() {
        let xml = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/resources/registers/Labels.xml"
        ));
        let mut seen = 0;
        for entry in xml.split("<Entry>").skip(1) {
            let field = |tag: &str| {
                let open = format!("<{tag}>");
                let at = entry.find(&open)? + open.len();
                Some(&entry[at..at + entry[at..].find('<')?])
            };
            let (Some(ul), Some(name)) = (field("UL"), field("Name")) else {
                continue;
            };
            if !ul.contains(".04010202.0301") {
                continue;
            }
            let expected =
                if let Some(rest) = name.strip_prefix("JPEG 2000 Broadcast Contribution ") {
                    let level: u8 = rest.rsplit(' ').next().unwrap().parse().unwrap();
                    let family = if rest.starts_with("Single Tile") {
                        Family::BcpSingleTile
                    } else {
                        Family::BcpMultiTileReversible
                    };
                    Some(LabelCoding::Part1(Profile {
                        family,
                        mainlevel: level,
                        sublevel: 0,
                    }))
                } else if name.contains(" IMF ") && name.contains("(Mainlevel") {
                    let k = name[..1].parse::<u8>().unwrap();
                    let nums: Vec<u8> = name
                        .split(|c: char| !c.is_ascii_digit())
                        .filter(|t| !t.is_empty())
                        .skip(1)
                        .map(|t| t.parse().unwrap())
                        .collect();
                    let family = if name.contains("Lossy") {
                        Family::ImfLossy(k)
                    } else {
                        Family::ImfReversible(k)
                    };
                    Some(LabelCoding::Part1(Profile {
                        family,
                        mainlevel: nums[0],
                        sublevel: nums[1],
                    }))
                } else if name == "Generic HTJ2K codestream" {
                    Some(LabelCoding::Ht)
                } else {
                    None
                };
            assert_eq!(from_label(ul), expected, "{ul} {name}");
            seen += usize::from(expected.is_some());
        }
        // 7 Broadcast Contribution, 6 x 59 IMF, 1 HT-J2K.
        assert_eq!(seen, 7 + 6 * 59 + 1);
    }

    #[test]
    fn the_tables_list_the_profiles_of_their_columns() {
        let p = |rsiz| Coding::Part1(Profile::from_rsiz(rsiz).unwrap());
        // 2k lossy M6S3 at HD: every edition.
        for t in [Table::V2020, Table::V2023, Table::V2026] {
            assert!(t.lists(p(0x0436), 1920, 1080));
            // Lossy Sublevel 0, reversible Sublevel 1, Mainlevel 7 at 2k.
            assert!(!t.lists(p(0x0406), 1920, 1080));
            assert!(!t.lists(p(0x0716), 1920, 1080));
            assert!(!t.lists(p(0x0437), 1920, 1080));
            // The 4k profile below 2049 pixels wide.
            assert!(!t.lists(p(0x0536), 1920, 1080));
            assert!(t.lists(p(0x0536), 3840, 2160));
            // Broadcast Contribution: single tile levels 1 to 5, the
            // multi-tile reversible levels 6 and 7, not multi-tile.
            assert!(t.lists(p(0x0105), 3840, 2160));
            assert!(!t.lists(p(0x0106), 1920, 1080));
            assert!(t.lists(p(0x0307), 1920, 1080));
            assert!(!t.lists(p(0x0203), 1920, 1080));
            assert!(!t.lists(p(0x0103), 4096, 2160));
        }
        assert!(!Table::V2020.lists(Coding::Ht, 1920, 1080));
        assert!(Table::V2023.lists(Coding::Ht, 3840, 2160));
        assert!(!Table::V2023.lists(Coding::Ht, 7680, 4320));
        assert!(Table::V2026.lists(Coding::Ht, 7680, 4320));
        assert!(!Table::V2023.lists(p(0x0611), 7680, 4320));
        assert!(Table::V2026.lists(p(0x0611), 7680, 4320));
        assert!(!Table::V2026.lists(p(0x080a), 8192, 6224));
        assert!(Table::V2026.lists(p(0x090a), 8192, 6224));
        assert!(!Table::V2026.lists(p(0x090b), 8192, 6224));
    }

    /// SOC, SIZ, COD, QCD, TLM and three tile-parts of an IMF 2k lossy
    /// codestream that keeps the profile, then `edit` made to it.
    fn imf2k(rsiz: u16, edit: impl Fn(&mut Vec<(u16, Vec<u8>)>)) -> Codestream {
        let mut siz = rsiz.to_be_bytes().to_vec();
        for v in [1920u32, 1080, 0, 0, 1920, 1080, 0, 0] {
            siz.extend(v.to_be_bytes());
        }
        siz.extend([0, 3, 9, 1, 1, 9, 2, 1, 9, 2, 1]);
        let mut cod = vec![0x01, 0x04, 0x00, 0x01, 0x00, 5, 3, 3, 0x00, 0x00, 0x77];
        cod.extend([0x88; 5]);
        let mut segs = vec![
            (j2k::SIZ, siz),
            (j2k::COD, cod),
            (j2k::QCD, vec![0x22, 0x48, 0x00]),
            (j2k::TLM, vec![0x00, 0x50]),
        ];
        edit(&mut segs);
        let mut c = vec![0xff, 0x4f];
        for (m, body) in &segs {
            c.extend(m.to_be_bytes());
            c.extend((body.len() as u16 + 2).to_be_bytes());
            c.extend(body);
        }
        for i in 0..3u8 {
            c.extend([0xff, 0x90, 0x00, 0x0a, 0x00, 0x00]);
            c.extend(18u32.to_be_bytes());
            c.extend([i, 3, 0xff, 0x93, 1, 2, 3, 4]);
        }
        c.extend([0xff, 0xd9]);
        j2k::parse(&c).unwrap()
    }

    fn rows(rsiz: u16, edit: impl Fn(&mut Vec<(u16, Vec<u8>)>)) -> Vec<String> {
        breaches(Profile::from_rsiz(rsiz).unwrap(), &imf2k(rsiz, edit))
    }

    #[test]
    fn a_codestream_of_the_profile_breaks_nothing() {
        assert_eq!(rows(0x0436, |_| {}), Vec::<String>::new());
        // Broadcast Contribution single tile, the same parameters.
        assert_eq!(rows(0x0103, |_| {}), Vec::<String>::new());
    }

    #[test]
    fn header_constraints_of_the_profile_are_checked() {
        let cod = |f: fn(&mut Vec<u8>)| {
            move |s: &mut Vec<(u16, Vec<u8>)>| {
                f(&mut s.iter_mut().find(|x| x.0 == j2k::COD).unwrap().1)
            }
        };
        let one = |r: Vec<String>, what: &str| {
            assert_eq!(r.len(), 1, "{r:?}");
            assert!(r[0].contains(what), "{r:?}");
        };
        one(rows(0x0436, cod(|c| c[1] = 2)), "Progression order: RPCL");
        one(rows(0x0436, cod(|c| c[3] = 2)), "Number of layers: 2");
        one(rows(0x0436, cod(|c| c[6] = 4)), "code-block size xcb 6");
        one(rows(0x0436, cod(|c| c[8] = 1)), "code-block style 01h");
        one(rows(0x0436, cod(|c| c[9] = 1)), "5-3 reversible transform");
        one(rows(0x0436, cod(|c| c[10] = 0x88)), "precincts 88h");
        one(rows(0x0436, cod(|c| c[0] = 0)), "not defined");
        // 6 levels at 2k lossy.
        one(
            rows(
                0x0436,
                cod(|c| {
                    c[5] = 6;
                    c.push(0x88);
                }),
            ),
            "6 decomposition levels (the profile allows 1 to 5)",
        );
        one(rows(0x0436, |s| s.retain(|x| x.0 != j2k::TLM)), "no TLM");
        one(rows(0x0436, |s| s.push((j2k::RGN, vec![0, 0, 3]))), "RGN");
        one(
            rows(0x0436, |s| s.push((j2k::POC, vec![0, 0, 0, 1, 3, 4]))),
            "POC",
        );
        one(
            rows(0x0436, |s| s.push((j2k::PPM, vec![0, 0, 0, 0, 0]))),
            "PPM or PPT",
        );
        // A COC with another code-block size.
        one(
            rows(0x0436, |s| {
                let mut coc = vec![1u8, 0x01, 5, 4, 4, 0, 0, 0x77];
                coc.extend([0x88; 5]);
                s.push((j2k::COC, coc));
            }),
            "COC of component 1: code-block size xcb 6",
        );
        // 2k: Xsiz 2049.
        let siz = |f: fn(&mut Vec<u8>)| {
            move |s: &mut Vec<(u16, Vec<u8>)>| {
                f(&mut s.iter_mut().find(|x| x.0 == j2k::SIZ).unwrap().1)
            }
        };
        let r = rows(
            0x0436,
            siz(|b| b[2..6].copy_from_slice(&2049u32.to_be_bytes())),
        );
        assert!(r.iter().any(|r| r.starts_with("Image size")), "{r:?}");
        // Ssiz of the first component (byte 36 of SIZ).
        one(rows(0x0436, siz(|b| b[36] = 16)), "Bit depth");
        assert!(rows(0x0436, siz(|b| b[36] = 15)).is_empty());
        one(rows(0x0103, siz(|b| b[36] = 12)), "Bit depth");
        // Without Table A.48 (ISO/IEC 15444-1:2004/Amd 7, ST 2067-21:2016)
        // the Broadcast Contribution restrictions are not read; their
        // levels are (Table A.49 has no Mainlevel 12).
        let bcp = |rsiz: u16| Profile::from_rsiz(rsiz).unwrap();
        let deep = imf2k(0x0103, siz(|b| b[36] = 12));
        assert!(breaches_in(bcp(0x0103), &deep, false).is_empty());
        assert_eq!(
            breaches_in(bcp(0x010c), &imf2k(0x010c, |_| {}), false).len(),
            1
        );
        // XRsiz at bytes 37, 40, 43: the components count from one, so
        // (2, 1, 2), 4:2:2 read from zero, sub-samples Y'; all 1 passes; a
        // YRsiz of 2 does not.
        one(
            rows(
                0x0436,
                siz(|b| {
                    b[37] = 2;
                    b[40] = 1;
                    b[43] = 2;
                }),
            ),
            "Sub-sampling",
        );
        assert!(rows(
            0x0436,
            siz(|b| {
                b[40] = 1;
                b[43] = 1;
            })
        )
        .is_empty());
        one(rows(0x0436, siz(|b| b[38] = 2)), "Sub-sampling");
        // Rsiz: Sublevel 5 at Mainlevel 6.
        one(rows(0x0456, |_| {}), "Table A.53 allows Sublevels 0 to 4");
    }

    /// The showcase title cards of imferno-builder keep the restrictions
    /// of the profile their Rsiz names (the Broadcast Contribution card
    /// read against ITU-T T.800 (11/2015) Table A.48, a later text than the
    /// Amendment 3 its App #2 edition cites).
    #[test]
    fn the_showcase_cards_keep_their_profiles() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../imferno-builder/showcase/");
        for (card, rsiz) in [
            ("imf2k-hd-ycc422-b10.j2c", 0x0436),
            ("imf4k-uhd-rgb-b12.j2c", 0x0536),
            ("bcst-hd-ycc422-b10.j2c", 0x0103),
        ] {
            let bytes = std::fs::read(format!("{dir}{card}")).unwrap();
            let cs = j2k::parse(&bytes).unwrap();
            assert_eq!(cs.siz.rsiz, rsiz, "{card}");
            let p = Profile::from_rsiz(rsiz).unwrap();
            assert_eq!(breaches(p, &cs), Vec::<String>::new(), "{card}");
        }
    }

    #[test]
    fn reversible_levels_follow_the_tile_width() {
        // 2k reversible: 5-3, XTsiz 1920: NL up to 4.
        let rev = |levels: u8| {
            rows(0x0706, move |s| {
                let cod = &mut s.iter_mut().find(|x| x.0 == j2k::COD).unwrap().1;
                cod[5] = levels;
                cod[9] = 1;
                cod.truncate(11);
                cod.extend(std::iter::repeat_n(0x88, levels as usize));
            })
        };
        assert!(rev(4).is_empty(), "{:?}", rev(4));
        let r = rev(5);
        assert_eq!(r.len(), 1, "{r:?}");
        assert!(r[0].contains("1 to 4 for XTsiz 1920"), "{r:?}");
    }

    #[test]
    fn tile_parts_are_one_per_component() {
        // Three tile-parts, two components.
        let r = rows(0x0436, |s| {
            let siz = &mut s[0].1;
            siz[35] = 2;
            siz.truncate(42);
        });
        assert!(r.iter().any(|r| r.contains("tile 0 has 3")), "{r:?}");
    }
}
