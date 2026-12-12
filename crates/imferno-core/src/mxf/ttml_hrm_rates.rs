//! The per-character rates of the Hypothetical Render Model (IMSC 1.0
//! §9.5, 1.1 §10.5): GCpy, which depends on the Unicode Script property of
//! the character, and Ren, which depends on its Unicode block.
//!
//! imferno carries no Unicode Character Database data. GCpy is worked out
//! from a short hand-written list of code point ranges that hold letters of
//! scripts other than Latin, Greek, Cyrillic and Hebrew (see
//! [`SLOW_COPY`]); every other character gets the fast copy. The list is
//! deliberately incomplete and leans to the fast side, so the model is
//! never slower than the text asks: what it reports fails even so.

/// Code point ranges of characters that copy at GCpy 3, written by hand
/// for imferno, sorted and not overlapping. Each range lies within the
/// Unicode blocks named beside it, which belong to scripts other than
/// Latin, Greek, Cyrillic and Hebrew. Punctuation and signs that scripts
/// share are kept out of the ranges (the Arabic comma, semicolon, question
/// mark and tatweel, the Devanagari dandas, the Thai baht sign, the kana
/// voiced sound marks, middle dot and prolonged sound mark, the byte order
/// mark and the like), and so are parts of a block imferno is not sure of.
/// The list is not complete: scripts and blocks that are not on it get the
/// fast copy.
#[rustfmt::skip]
const SLOW_COPY: &[(u32, u32)] = &[
    (0x0531, 0x0588),   // Armenian letters
    (0x0620, 0x063F),   // Arabic letters
    (0x0641, 0x065F),   // Arabic letters and marks
    (0x066E, 0x06D3),   // Arabic letters
    (0x0700, 0x074F),   // Syriac
    (0x0750, 0x077F),   // Arabic Supplement
    (0x0780, 0x07BF),   // Thaana
    (0x07C0, 0x07FF),   // NKo
    (0x0800, 0x083F),   // Samaritan
    (0x0840, 0x085F),   // Mandaic
    (0x08A0, 0x08C9),   // Arabic Extended-A letters
    (0x0904, 0x0939),   // Devanagari letters
    (0x0980, 0x09FF),   // Bengali
    (0x0A00, 0x0A7F),   // Gurmukhi
    (0x0A80, 0x0AFF),   // Gujarati
    (0x0B00, 0x0B7F),   // Oriya
    (0x0B80, 0x0BFF),   // Tamil
    (0x0C00, 0x0C7F),   // Telugu
    (0x0C80, 0x0CFF),   // Kannada
    (0x0D00, 0x0D7F),   // Malayalam
    (0x0D80, 0x0DFF),   // Sinhala
    (0x0E01, 0x0E3A),   // Thai letters and vowels
    (0x0E80, 0x0EFF),   // Lao
    (0x0F40, 0x0FBC),   // Tibetan letters and subjoined letters
    (0x1000, 0x109F),   // Myanmar
    (0x10A0, 0x10FA),   // Georgian letters
    (0x1100, 0x11FF),   // Hangul Jamo
    (0x1200, 0x139F),   // Ethiopic and Ethiopic Supplement
    (0x13A0, 0x13FF),   // Cherokee
    (0x1400, 0x167F),   // Unified Canadian Aboriginal Syllabics
    (0x1780, 0x17FF),   // Khmer
    (0x1820, 0x1878),   // Mongolian letters
    (0x3041, 0x3096),   // Hiragana letters
    (0x30A1, 0x30FA),   // Katakana letters
    (0x3105, 0x312F),   // Bopomofo
    (0x3131, 0x318E),   // Hangul Compatibility Jamo
    (0x3400, 0x4DBF),   // CJK Unified Ideographs Extension A
    (0x4E00, 0x9FFF),   // CJK Unified Ideographs
    (0xA000, 0xA4CF),   // Yi Syllables and Yi Radicals
    (0xAC00, 0xD7A3),   // Hangul Syllables
    (0xF900, 0xFAFF),   // CJK Compatibility Ideographs
    (0xFB50, 0xFD3D),   // Arabic Presentation Forms-A
    (0xFE70, 0xFEFC),   // Arabic Presentation Forms-B
    (0xFF71, 0xFF9D),   // Halfwidth Katakana letters
    (0xFFA0, 0xFFDC),   // Halfwidth Hangul
    (0x20000, 0x2A6DF), // CJK Unified Ideographs Extension B
    (0x2A700, 0x2EBEF), // CJK Unified Ideographs Extensions C to F
    (0x2F800, 0x2FA1F), // CJK Compatibility Ideographs Supplement
    (0x30000, 0x323AF), // CJK Unified Ideographs Extensions G and H
];

/// GCpy (IMSC 1.0 §9.5, 1.1 §10.5): 3 for a character in [`SLOW_COPY`],
/// else 12. The text gives 12 for a character whose Script is Latin,
/// Greek, Cyrillic, Hebrew or Common (IMSC 1.0), or "base" (IMSC 1.1), and
/// 3 for any other; without the Unicode Character Database imferno takes
/// 3 only where it is certain, so a character it does not place (also a
/// mark, a digit or a sign of another script) gets the faster copy.
pub(crate) fn glyph_copy_rate(c: char) -> f64 {
    let c = u32::from(c);
    let slow = SLOW_COPY
        .binary_search_by(|&(a, b)| {
            if b < c {
                std::cmp::Ordering::Less
            } else if a > c {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok();
    if slow {
        3.0
    } else {
        12.0
    }
}

/// Ren (IMSC 1.0 §9.5, 1.1 §10.5): 0.6 for a character of the CJK Unified
/// Ideographs block (U+4E00 to U+9FFF), else 1.2. The extension blocks
/// have other names, and count as any other block.
pub(crate) fn render_rate(c: char) -> f64 {
    if ('\u{4e00}'..='\u{9fff}').contains(&c) {
        0.6
    } else {
        1.2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_copy_is_sorted() {
        for w in SLOW_COPY.windows(2) {
            assert!(w[0].0 <= w[0].1 && w[0].1 < w[1].0, "{w:x?}");
        }
    }

    #[test]
    fn rates_of_the_render_model() {
        for c in ['a', ' ', '1', 'é', 'ж', 'ש', 'α', '\u{301}', '€', '—'] {
            assert_eq!(glyph_copy_rate(c), 12.0, "{c}");
        }
        for c in ['ب', '漢', 'あ', 'ア', '한', 'क', 'ก', '\u{20000}'] {
            assert_eq!(glyph_copy_rate(c), 3.0, "{c}");
        }
        // Shared punctuation and marks get the fast copy.
        for c in [
            '\u{60c}', '\u{61f}', '\u{640}', '\u{964}', '\u{e3f}', '・', 'ー', '\u{feff}',
        ] {
            assert_eq!(glyph_copy_rate(c), 12.0, "{c}");
        }
        assert_eq!(render_rate('漢'), 0.6);
        assert_eq!(render_rate('\u{3400}'), 1.2);
        assert_eq!(render_rate('a'), 1.2);
    }
}
