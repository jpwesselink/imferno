//! Rule table: SMPTE ST 382 (Mapping AES3 and Broadcast Wave Audio into
//! the MXF Generic Container).
//!
//! What ST 2067-2 §5.3 makes apply of ST 382 (clip wrapping, the Wave
//! Audio Essence Descriptor) is checked by ST 2067-2 rules. The rules here
//! check what ST 382 asks beyond that of the Wave PCM Audio Track Files of
//! a package. ST 2067-2:2013 cites the 2007 edition with its Amendments
//! 1:2012 and 2:2013 (`2007-Am1-Am2`); ST 2067-2:2016 and :2020 cite the
//! 2007 edition without them. A Track File is checked against the edition
//! the ST 2067-2 edition of its package cites. An ADM Audio Track File
//! (ST 2067-204) complies with ST 2067-2:2020 §5.3.2 to §5.3.5, which
//! cite ST 382:2007, so it is checked against 2007; ST 2067-204 names ST
//! 382 only in its informative Bibliography.
//!
//! No IMF edition cites ST 382:2023, so no rule has a 2023 row: nothing
//! checks a file against that edition.
//!
//! The clauses these rules check read the same in 2007 and 2007-Am1-Am2.

#![allow(non_upper_case_globals)]

use crate::diagnostics::rule::Strength::{Shall, Should};
use crate::diagnostics::rule::{absent, checked, AnyRule, Rule};
use crate::diagnostics::{Category, Severity};

crate::diagnostics::rule::editions! {
    /// Editions of SMPTE ST 382 imferno knows.
    pub enum St382Edition for crate::diagnostics::rule::Spec::St382 {
        V2007 => "2007",
        /// The 2007 edition as Amendment 1:2012 and Amendment 2:2013
        /// change it.
        V2007Am1Am2 => "2007-Am1-Am2",
        V2023 => "2023",
    }
}

type E = St382Edition;

/// The scope note every row ends with.
macro_rules! scope {
    () => {
        " Applied to the Wave PCM Audio Track Files of a package (a Wave or AES3 Audio Essence Descriptor), against the ST 382 edition the package's ST 2067-2 edition cites: 2007 with its amendments for ST 2067-2:2013, 2007 for :2016 and :2020. An ADM Audio Track File (ST 2067-204) is checked against 2007, which the ST 2067-2:2020 clauses it complies with cite."
    };
}

/// Why no rule has a 2023 row.
const NOT_CITED: &str = "No IMF edition cites ST 382:2023: ST 2067-2 cites 2007 (with its amendments in 2013), and ST 2067-204 names ST 382 only in its informative Bibliography, its ADM Audio Track Files complying with ST 2067-2:2020. No file is checked against this edition.";

/// The same row in 2007 and 2007-Am1-Am2; none in 2023.
macro_rules! every {
    ($clause:literal, $strength:expr, $text:expr) => {
        &[
            checked(E::V2007, $clause, $strength).interpret($text, None),
            checked(E::V2007Am1Am2, $clause, $strength).interpret($text, None),
            absent(E::V2023).interpret(NOT_CITED, None),
        ]
    };
}

/// §6: the top-level File Package has one track per wave audio stream.
pub static SoundTrackPerStream: Rule<E> = Rule {
    name: "SoundTrackPerStream",
    category: Category::Audio,
    description: "The top-level File Package of a Wave audio Track File does not have one sound track per audio stream of its essence: the sound elements carry another number of streams than the package has sound tracks.",
    example: Some("File Package: two Timeline Tracks with Sound data definition; essence: one sound element stream"),
    editions: every!("6", Shall, concat!(
        "The streams are the sound elements of the Generic Container told apart by their Essence Element Number (key byte 16), the plaintext key of an encrypted triplet counted as its element. The tracks are the Timeline Tracks of the top-level File Package whose Sequence has the Sound data definition. Not compared when no sound element was read.",
        scope!()
    )),
};

/// §6.5.4: the element numbers of the sound elements.
pub static WaveElementNumber: Rule<E> = Rule {
    name: "WaveElementNumber",
    category: Category::Audio,
    description: "The Essence Element Number (key byte 16) of a sound element is above 7Fh, or the sound elements carry more different numbers than the Essence Element Count (key byte 14) leaves room for, so a number does not stay the same throughout the container.",
    example: Some("sound element keys …16010201 then …16010202  <!-- one element per item, two numbers -->"),
    editions: every!("6.5.4", Shall, concat!(
        "Each element of an item has its own number from 00h to 7Fh that stays the same throughout the container, so the keys carry at most as many different numbers as the Essence Element Count (byte 14) gives. Read from the keys of the sound elements of the essence partitions, the plaintext key of an encrypted triplet counted as its element; at most five places are named.",
        scope!()
    )),
};

/// §6.5.6: a clip-wrapped element holds all the audio.
pub static WaveClipShorterThanTrack: Rule<E> = Rule {
    name: "WaveClipShorterThanTrack",
    category: Category::Audio,
    description: "The Wave clip-wrapped element of an audio Track File holds fewer sample frames than the Duration of its File Package sound track asks for, so it is not the complete audio of the track.",
    example: Some("element of 287 997 bytes (95 999 sample frames of 3 bytes); track: Duration 48 000 at EditRate 24/1 (96 000 sample frames at 48 kHz)"),
    editions: &[
        checked(E::V2007, "6.5.6", Shall).severity(Severity::Warning).reason(SHORT).interpret(SHORT_HOW, None),
        checked(E::V2007Am1Am2, "6.5.6", Shall).severity(Severity::Warning).reason(SHORT).interpret(SHORT_HOW, None),
        absent(E::V2023).interpret(NOT_CITED, None),
    ],
};

/// Why WaveClipShorterThanTrack is a warning.
const SHORT: &str = "§6.5.6 asks that a clip-wrapped element be the complete wave audio data; that the File Package track's Duration says how much that is comes from ST 377-1, not from this clause. A short element breaks either §6.5.6 or the track's Duration, and the files do not tell which, so it is reported as a warning.";

/// How WaveClipShorterThanTrack compares.
const SHORT_HOW: &str = concat!(
    "The element's sample frames are its length divided by the bytes of one sample of each channel (Channel Count times the whole bytes Quantization Bits needs, else Block Align). The track's are the Duration of the Sequence of the File Package's essence track, in its Edit Rate, at the Audio Sample Rate of the descriptor. Only a clip-wrapped file with one Wave Clip-Wrapped element is compared; an element longer than the track is not reported.",
    " Applied to the Wave PCM Audio Track Files of a package (a Wave or AES3 Audio Essence Descriptor), against the ST 382 edition the package's ST 2067-2 edition cites: 2007 with its amendments for ST 2067-2:2013, 2007 for :2016 and :2020. An ADM Audio Track File (ST 2067-204) is checked against 2007, which the ST 2067-2:2020 clauses it complies with cite."
);

/// §7.2: in an audio-only file, Sample Rate is the Audio Sampling Rate.
pub static SampleRateNotAudioSamplingRate: Rule<E> = Rule {
    name: "SampleRateNotAudioSamplingRate",
    category: Category::Audio,
    description: "The Sample Rate of the Wave Audio Essence Descriptor of an audio-only Track File is not its Audio Sampling Rate, which §7.2 recommends it be set to.",
    example: Some("<SampleRate>24/1</SampleRate><AudioSampleRate>48000/1</AudioSampleRate>"),
    editions: every!("7.2", Should, concat!(
        "Compared as rationals on the Track File's own descriptor. An audio-only file is one whose essence elements are all sound elements. Under ST 2067-2:2020, whose Table 4 makes the same equality a \"shall\" on the Track File's descriptor and on the CPL's copies, a differing value is reported as ST 2067-2 SampleRateNotAudioSampleRate and not also as this warning; that is always the case for an ADM Audio Track File.",
        scope!()
    )),
};

/// Every rule of this spec.
pub static ALL: &[&dyn AnyRule] = &[
    &SoundTrackPerStream,
    &WaveElementNumber,
    &WaveClipShorterThanTrack,
    &SampleRateNotAudioSamplingRate,
];
