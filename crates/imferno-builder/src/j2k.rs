//! JPEG 2000 coding parameters (ISO/IEC 15444-1 Annex A) for the
//! JPEG2000SubDescriptor and a tiny codestream that carries them.
//!
//! The codestream is a main header (SOC, SIZ, COD, QCD), one tile-part of a
//! few bytes of dummy data and EOC: enough for a reader of the markers, not
//! a decodable picture.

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
/// sub-band (3 per decomposition level plus the LL band).
pub fn quantization(levels: u8) -> Vec<u8> {
    let bands = 3 * levels as usize + 1;
    let mut v = vec![0x22];
    for b in 0..bands {
        // Exponent decreasing with the band index, a fixed mantissa.
        let exponent = 0x13u16.saturating_sub((b / 3) as u16);
        let step = (exponent << 11) | 0x0500;
        v.extend_from_slice(&step.to_be_bytes());
    }
    v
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

    /// A codestream of one tile with `payload` bytes of dummy tile data.
    pub fn codestream(&self, payload: usize, seed: u8) -> Vec<u8> {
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
