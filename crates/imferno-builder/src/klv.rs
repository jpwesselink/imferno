//! Low-level KLV encoding (ST 336): Universal Labels, BER lengths, triplets,
//! local sets with a Primer Pack, and the value encodings of ST 377-1.
//!
//! Kept separate from the MXF model so a KLV editor can re-serialize items
//! it read without going through the builder.

use std::collections::BTreeMap;
use std::fmt;

/// A 16-byte SMPTE Universal Label (or any 16-byte key).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ul(pub [u8; 16]);

impl Ul {
    /// Parse `urn:smpte:ul:060e2b34.…` or the bare dotted hex form.
    pub fn parse_urn(s: &str) -> Option<Self> {
        let hex: String = s
            .trim()
            .trim_start_matches("urn:smpte:ul:")
            .chars()
            .filter(|c| *c != '.')
            .collect();
        if hex.len() != 32 {
            return None;
        }
        let mut out = [0u8; 16];
        for (i, b) in out.iter_mut().enumerate() {
            *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
        }
        Some(Ul(out))
    }

    /// `urn:smpte:ul:…` form.
    pub fn urn(&self) -> String {
        format!("urn:smpte:ul:{self}")
    }
}

impl fmt::Display for Ul {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, b) in self.0.iter().enumerate() {
            if i > 0 && i % 4 == 0 {
                f.write_str(".")?;
            }
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for Ul {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Ul({self})")
    }
}

/// How the length of a triplet is BER-encoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BerLength {
    /// The shortest form that fits.
    Shortest,
    /// The long form in exactly `n` bytes in all (1 length-of-length byte
    /// and `n - 1` length bytes), e.g. 4 or 8 as MXF writers use.
    Fixed(u8),
}

/// BER-encode `len` (ST 336 §6.4).
pub fn ber(len: u64, form: BerLength) -> Vec<u8> {
    match form {
        BerLength::Shortest if len < 0x80 => vec![len as u8],
        BerLength::Shortest => {
            let bytes = len.to_be_bytes();
            let skip = bytes.iter().take_while(|b| **b == 0).count();
            let mut out = vec![0x80 | (8 - skip) as u8];
            out.extend_from_slice(&bytes[skip..]);
            out
        }
        BerLength::Fixed(n) => {
            assert!((2..=9).contains(&n), "BER long form of {n} bytes");
            let k = (n - 1) as usize;
            assert!(
                k >= 8 || len < (1u64 << (8 * k)),
                "length {len} does not fit {k} bytes"
            );
            let mut out = vec![0x80 | k as u8];
            out.extend_from_slice(&len.to_be_bytes()[8 - k.min(8)..]);
            out
        }
    }
}

/// One KLV triplet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Klv {
    pub key: Ul,
    pub length: BerLength,
    pub value: Vec<u8>,
}

impl Klv {
    /// A triplet with a 4-byte BER length, the common MXF form.
    pub fn new(key: Ul, value: Vec<u8>) -> Self {
        Klv {
            key,
            length: BerLength::Fixed(4),
            value,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.value.len() + 24);
        self.encode_into(&mut out);
        out
    }

    pub fn encode_into(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.key.0);
        out.extend(ber(self.value.len() as u64, self.length));
        out.extend_from_slice(&self.value);
    }

    /// Bytes this triplet takes once encoded.
    pub fn encoded_len(&self) -> u64 {
        16 + ber(self.value.len() as u64, self.length).len() as u64 + self.value.len() as u64
    }
}

/// A KLV Fill item (ST 377-1 §7.2) of exactly `total` bytes, key and length
/// included. `total` must be at least 20 (key and a 4-byte length).
pub fn fill(fill_key: Ul, total: u64) -> Klv {
    assert!(total >= 20, "a fill item takes at least 20 bytes");
    Klv::new(fill_key, vec![0u8; (total - 20) as usize])
}

/// The item of a local set: the element UL and its encoded value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub ul: Ul,
    pub value: Vec<u8>,
}

/// A local set (2-byte tags, 2-byte lengths), its items in write order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalSet {
    pub key: Ul,
    pub items: Vec<Item>,
}

impl LocalSet {
    pub fn new(key: Ul) -> Self {
        LocalSet {
            key,
            items: Vec::new(),
        }
    }

    /// Append or replace the item `ul`.
    pub fn set(&mut self, ul: Ul, value: Vec<u8>) -> &mut Self {
        match self.items.iter_mut().find(|i| i.ul == ul) {
            Some(i) => i.value = value,
            None => self.items.push(Item { ul, value }),
        }
        self
    }

    pub fn with(mut self, ul: Ul, value: Vec<u8>) -> Self {
        self.set(ul, value);
        self
    }

    pub fn get(&self, ul: &Ul) -> Option<&[u8]> {
        self.items
            .iter()
            .find(|i| i.ul == *ul)
            .map(|i| i.value.as_slice())
    }

    /// Remove the item `ul`; whether it was there.
    pub fn remove(&mut self, ul: &Ul) -> bool {
        let before = self.items.len();
        self.items.retain(|i| i.ul != *ul);
        before != self.items.len()
    }

    /// Encode with the tags of `primer`.
    pub fn encode(&self, primer: &Primer) -> Klv {
        let mut v = Vec::new();
        for item in &self.items {
            let tag = primer
                .tag_of(&item.ul)
                .unwrap_or_else(|| panic!("no local tag for {}", item.ul));
            v.extend_from_slice(&tag.to_be_bytes());
            let len = u16::try_from(item.value.len()).expect("local set item over 65535 bytes");
            v.extend_from_slice(&len.to_be_bytes());
            v.extend_from_slice(&item.value);
        }
        Klv::new(self.key, v)
    }
}

/// A Primer Pack (ST 377-1 §9.2): local tag to UL.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Primer {
    /// In tag order.
    pub entries: BTreeMap<u16, Ul>,
}

impl Primer {
    /// The primer of `sets`: the static tag the register gives an element,
    /// or a dynamic tag (counting down from FFFFh) for one it gives none.
    pub fn for_sets<'a>(sets: impl IntoIterator<Item = &'a LocalSet>) -> Self {
        let reg = crate::register::register();
        let mut p = Primer::default();
        let mut next_dynamic: u16 = 0xffff;
        for set in sets {
            for item in &set.items {
                if p.tag_of(&item.ul).is_some() {
                    continue;
                }
                match reg.static_tag(&item.ul) {
                    Some(t) => {
                        p.entries.insert(t, item.ul);
                    }
                    None => {
                        while p.entries.contains_key(&next_dynamic) {
                            next_dynamic -= 1;
                        }
                        p.entries.insert(next_dynamic, item.ul);
                        next_dynamic -= 1;
                    }
                }
            }
        }
        p
    }

    pub fn tag_of(&self, ul: &Ul) -> Option<u16> {
        self.entries
            .iter()
            .find(|(_, u)| **u == *ul)
            .map(|(t, _)| *t)
    }

    /// The Primer Pack triplet.
    pub fn encode(&self, key: Ul) -> Klv {
        let mut v = Vec::new();
        v.extend_from_slice(&(self.entries.len() as u32).to_be_bytes());
        v.extend_from_slice(&18u32.to_be_bytes());
        for (tag, ul) in &self.entries {
            v.extend_from_slice(&tag.to_be_bytes());
            v.extend_from_slice(&ul.0);
        }
        Klv::new(key, v)
    }
}

/// Value encodings of ST 377-1 §4.3 (all big-endian).
pub mod val {
    use super::Ul;

    pub fn u8(v: u8) -> Vec<u8> {
        vec![v]
    }
    pub fn u16(v: u16) -> Vec<u8> {
        v.to_be_bytes().to_vec()
    }
    pub fn u32(v: u32) -> Vec<u8> {
        v.to_be_bytes().to_vec()
    }
    pub fn i32(v: i32) -> Vec<u8> {
        v.to_be_bytes().to_vec()
    }
    pub fn u64(v: u64) -> Vec<u8> {
        v.to_be_bytes().to_vec()
    }
    pub fn i64(v: i64) -> Vec<u8> {
        v.to_be_bytes().to_vec()
    }
    pub fn bool(v: bool) -> Vec<u8> {
        vec![u8::from(v)]
    }
    /// Rational: numerator and denominator as Int32.
    pub fn rational(n: i32, d: i32) -> Vec<u8> {
        let mut v = n.to_be_bytes().to_vec();
        v.extend_from_slice(&d.to_be_bytes());
        v
    }
    pub fn ul(u: Ul) -> Vec<u8> {
        u.0.to_vec()
    }
    pub fn uuid(u: uuid::Uuid) -> Vec<u8> {
        u.as_bytes().to_vec()
    }
    /// UTF-16BE string without terminator.
    pub fn utf16(s: &str) -> Vec<u8> {
        s.encode_utf16().flat_map(|c| c.to_be_bytes()).collect()
    }
    /// Timestamp: year, month, day, hour, minute, second, quarter-msec.
    pub fn timestamp(t: crate::Timestamp) -> Vec<u8> {
        let mut v = t.year.to_be_bytes().to_vec();
        v.extend_from_slice(&[t.month, t.day, t.hour, t.minute, t.second, 0]);
        v
    }
    /// Batch or array of fixed-size items: count, item size, items.
    pub fn batch(items: &[Vec<u8>], item_size: u32) -> Vec<u8> {
        let mut v = (items.len() as u32).to_be_bytes().to_vec();
        v.extend_from_slice(&item_size.to_be_bytes());
        for i in items {
            assert_eq!(i.len() as u32, item_size, "batch item of the wrong size");
            v.extend_from_slice(i);
        }
        v
    }
    pub fn ul_batch(uls: &[Ul]) -> Vec<u8> {
        batch(&uls.iter().map(|u| u.0.to_vec()).collect::<Vec<_>>(), 16)
    }
    /// `ul_batch` with `ul` added to the ULs of the batch `v` (none when
    /// `v` is not a batch of ULs), unless it is one of them.
    pub fn ul_batch_with(v: Option<&[u8]>, ul: Ul) -> Vec<u8> {
        let mut uls: Vec<Ul> = v
            .and_then(|v| v.get(8..))
            .map(|b| b.as_chunks::<16>().0.iter().map(|c| Ul(*c)).collect())
            .unwrap_or_default();
        if !uls.contains(&ul) {
            uls.push(ul);
        }
        ul_batch(&uls)
    }
    pub fn uuid_batch(ids: &[uuid::Uuid]) -> Vec<u8> {
        batch(
            &ids.iter()
                .map(|u| u.as_bytes().to_vec())
                .collect::<Vec<_>>(),
            16,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ber_forms() {
        assert_eq!(ber(5, BerLength::Shortest), vec![5]);
        assert_eq!(ber(300, BerLength::Shortest), vec![0x82, 1, 44]);
        assert_eq!(ber(5, BerLength::Fixed(4)), vec![0x83, 0, 0, 5]);
        assert_eq!(ber(5, BerLength::Fixed(8)), vec![0x87, 0, 0, 0, 0, 0, 0, 5]);
        assert_eq!(ber(5, BerLength::Fixed(9))[0], 0x88);
    }

    #[test]
    fn ul_round_trip() {
        let s = "urn:smpte:ul:060e2b34.04010101.0d010201.01010100";
        assert_eq!(Ul::parse_urn(s).unwrap().urn(), s);
    }
}
