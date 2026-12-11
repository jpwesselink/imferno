//! Requirements of SMPTE ST 382 (Mapping AES3 and Broadcast Wave Audio
//! into the MXF Generic Container), editions 2007, 2007-Am1-Am2 and 2023
//! (clause per edition, in that order).
//!
//! 2007-Am1-Am2 is the 2007 text as its two amendments change it, which
//! is what ST 2067-2:2013 cites: Amendment 1:2012 replaces Annex E (its
//! Channel ID and Mono Source Track IDs requirements give way to one on
//! how Channel ID is read) and Amendment 2:2013 adds constant duration
//! custom wrapping to 6.4. ST 2067-2:2016 and :2020 cite the 2007 text
//! without them. The 2023 edition takes both amendments in.
//!
//! ST 2067-2 §5.3 makes ST 382 apply to IMF Audio Track Files (Wave
//! clip-wrapped PCM), and the ST 2067-2 and ST 2067-5 rules on those files
//! check most of what this list names; the ST 382 rules check the rest
//! that the files show (tracks per stream, element numbers, the length of
//! the clip, Sample Rate), against the edition the package's ST 2067-2
//! edition cites. ADM Audio Track Files (ST 2067-204) comply with ST
//! 2067-2:2020 §5.3.2 to §5.3.5, which cite 2007, and are checked against
//! 2007. What ST 382 asks of frame-wrapped, custom-wrapped or AES3 audio
//! is not checked.
//!
//! No IMF edition cites the 2023 edition (ST 2067-204 names ST 382 only in
//! its informative Bibliography), so no file is checked against it: every
//! 2023 row is not checked.

use super::ReqStrength::{Shall, ShallNot, Should, ShouldNot};
use super::{c, na, nc, nm, part, Entry, Uncounted};
use super::{ESSENCE, FREE_TEXT, READERS};

/// Frame wrapping.
const FRAME: &str = "applies to frame-wrapped audio; imferno checks that IMF audio is clip-wrapped, not how frame-wrapped audio is laid out";
/// Custom wrapping.
const CUSTOM: &str = "applies to custom-wrapped audio, which imferno does not check beyond reporting that IMF audio is not clip-wrapped";
/// The source BWF file.
const BWF_SOURCE: &str = "concerns the BWF file the audio came from, which is not delivered; whether its metadata was carried over cannot be seen in the MXF file";
/// Annex D restates AES31-2.
const BWF_INFO: &str = "restates, for information, what AES31-2 asks of a field of a BWF chunk; the MXF file does not carry the chunk, so there is nothing in the files to check";
/// A field or layout of a BWF chunk.
const BWF_CHUNK: &str = "defines a BWF chunk; the MXF file carries its fields as descriptor items, not the chunk itself, so there is nothing in the files to check";
/// Advice to the reader of the standard.
const DOC_READERS: &str = "advice to the reader of the standard, not a requirement on the files";
/// ST 337 data in AES3 audio.
const ST337: &str =
    "needs the ST 337 data bursts in the essence to be read, which imferno does not do";
/// AES3 Audio Essence Descriptor items.
const AES3_ITEMS: &str =
    "the items of the AES3 Audio Essence Descriptor are not read; software could compare them";
/// Wave Audio Physical Descriptor items.
const QLTY_ITEMS: &str = "the <qlty> items of a Wave Audio Physical Descriptor are not read; software could check their text";
/// The Bext Coding History item.
const CODING_HISTORY: &str = "Table 3 carries the coding history as the Bext Coding History item of a Wave Audio Physical Descriptor, which is not read; software could check its text";
/// The 2023 edition, which no IMF edition cites.
const NOT_CITED: &str = "no IMF edition cites ST 382:2023 (ST 2067-2 cites 2007, with its amendments in 2013; ST 2067-204 names ST 382 only in its informative Bibliography), so no file is checked against this edition; the 2007 rows say what is checked";
/// Annex E of the 2007 text, which applications choose to follow.
const ANNEX_E: &str = "applies to applications that follow Annex E; whether a file was written by one is not recorded";

pub(crate) static ENTRIES: &[Entry] = &[
    // 6 Packaging of audio samples
    part(&["6", "6", ""], Shall, "The top-level File Package has one track per wave audio stream it maps", "the sound tracks of the top-level File Package are counted against the streams of sound elements (by Essence Element Number) of the Wave PCM Audio Track Files of a package, ADM Audio Track Files (ST 2067-204) included", &["SoundTrackPerStream"]),
    nc(&["", "", "6"], Shall, "The top-level File Package has one track per wave audio stream it maps", NOT_CITED),
    part(&["6", "6", ""], Shall, "Each sample takes the fewest whole bytes that hold it, least significant byte first", "checked on IMF Audio Track Files: Block Align against Channel Count × the whole bytes Quantization Bits needs, and that the Wave clip-wrapped element holds whole sample frames of that size (of Block Align bytes when Channel Count or Quantization Bits is absent); the byte order of the samples is not read", &["ST2067-2/WaveBlockAlign", "ST2067-2/WaveClipNotWholeSamples"]),
    nc(&["", "", "6"], Shall, "Each sample takes the fewest whole bytes that hold it, least significant byte first", NOT_CITED),
    nc(&["6", "6", "6"], Shall, "Samples are aligned to the most significant bit, with the unused bits zero", ESSENCE),
    part(&["6", "6", ""], Should, "Encoders set Channel Assignment to the register label that describes the channels", "checked on IMF Audio Track Files as ST 2067-2 §5.3.4.2 asks (present, and the MCA label); other audio is not checked", &["ST2067-2/ChannelAssignmentMissing", "ST2067-2/ChannelAssignmentNotMCA"]),
    nc(&["", "", "6"], Should, "Encoders set Channel Assignment to the register label that describes the channels", NOT_CITED),
    // 6.1 Sample validity
    na(&["6.1", "6.1", "6.1"], Shall, "Readers treat audio without a validity bit as valid (bit zero)", READERS),
    na(&["6.1", "6.1", "6.1"], Shall, "Readers treat packed wave audio as valid, as it carries no validity bit", READERS),
    // 6.2 Frame wrapping
    nc(&["6.2", "6.2", "6.2"], Shall, "Locked audio whose rate is a whole multiple of the frame rate has elements of one size in every content package", FRAME),
    nc(&["6.2", "6.2", "6.2"], Shall, "Otherwise the samples per element vary so that the overall rate is right", FRAME),
    nc(&["6.2", "6.2", "6.2"], Shall, "Without interleaved picture, one frame for frame wrapping is the edit unit of the top-level File Package track", FRAME),
    // 6.4 Custom wrapping
    part(&["6.4", "6.4", ""], Shall, "Audio elements that are neither frame- nor clip-wrapped use custom-wrapping keys", "an IMF Audio Track File whose audio is in more than one element is reported as not clip-wrapped, which catches clip-wrapped keys on split audio; whether frame-wrapped elements are each about one edit unit long is not checked", &["ST2067-2/AudioElementNotClipWrapped", "ST2067-5/AudioEssenceNotClipWrapped"]),
    nc(&["", "", "6.4"], Shall, "Audio elements that are neither frame- nor clip-wrapped use custom-wrapping keys", NOT_CITED),
    nm(&["6.4", "6.4", "6.4"], Shall, "Wrapping that follows outside criteria, so samples per element are not about constant, uses custom-wrapping keys", "whether the wrapping followed outside criteria is not recorded; elements that are not about constant are the row before"),
    // Constant duration custom wrapping (2007: added by Amendment 2:2013)
    nc(&["", "6.4", "6.4"], Shall, "Constant duration custom wrapping: every element but the first and last holds the same number of samples", CUSTOM),
    nc(&["", "6.4", "6.4"], Shall, "Constant duration custom-wrapped elements use custom-wrapping keys and the constant duration container label of Table 6", CUSTOM),
    // 6.5 KLV coding
    part(&["6.5.4", "6.5.4", ""], Shall, "Each element of an item has its own element number (key byte 16), 0 to 7Fh, the same throughout the container", "checked on the sound element keys of the Wave PCM Audio Track Files of a package, ADM Audio Track Files (ST 2067-204) included: no number above 7Fh, and no more different numbers than the Essence Element Count allows; which element of an item carries which number is not compared", &["WaveElementNumber"]),
    nc(&["", "", "6.5.4"], Shall, "Each element of an item has its own element number (key byte 16), 0 to 7Fh, the same throughout the container", NOT_CITED),
    nc(&["6.5.5", "6.5.5", "6.5.5"], Shall, "Frame-wrapped elements have a 4-byte BER length (83h)", FRAME),
    part(&["6.5.5", "6.5.5", ""], Shall, "Clip-wrapped elements have an 8-byte BER length (87h)", "checked for Wave clip-wrapped elements (key byte 15 02h) of IMF Audio Track Files; AES clip-wrapped elements (04h) are not checked", &["ST2067-2/WaveClipLengthNotEightBytes"]),
    nc(&["", "", "6.5.5"], Shall, "Clip-wrapped elements have an 8-byte BER length (87h)", NOT_CITED),
    nc(&["6.5.5", "6.5.5", "6.5.5"], Shall, "Custom-wrapped elements have a length within the range ST 377 allows", CUSTOM),
    part(&["6.5.6", "6.5.6", ""], Shall, "A clip-wrapped element holds all of the wave audio data", "checked as one sound element in an IMF Audio Track File, and that element against the Duration of the File Package's sound track (a shorter element is a warning: the files do not tell whether the element or the Duration is wrong)", &["ST2067-2/AudioElementNotClipWrapped", "ST2067-5/AudioEssenceNotClipWrapped", "WaveClipShorterThanTrack"]),
    nc(&["", "", "6.5.6"], Shall, "A clip-wrapped element holds all of the wave audio data", NOT_CITED),
    nm(&["6.5.6", "6.5.6", "6.5.6"], Shall, "In frame-wrapped uncompressed audio, the first sample starts with the synchronized picture frame", "when the audio was sampled relative to the picture is not recorded in the files"),
    nm(&["6.5.6", "6.5.6", "6.5.6"], Should, "Where exact alignment is impossible, the picture starts within the first sample or audio frame of the element", "when the audio was sampled relative to the picture is not recorded in the files"),
    // 6.6 KAG
    part(&["6.6", "6.6", ""], Shall, "Files follow the KAG rules of ST 377 and of the specifications of their essence container and operational pattern", "the KAG size of an IMF Track File is checked to be 1 (ST 2067-5), at which every item is aligned; the ST 377 alignment rules for larger KAG sizes are not checked", &["ST2067-5/KagSizeNotOne"]),
    nc(&["", "", "6.6"], Shall, "Files follow the KAG rules of ST 377 and of the specifications of their essence container and operational pattern", NOT_CITED),
    // 7.1 BWF metadata
    nm(&["7.1", "7.1", "7.1"], Shall, "A minimum implementation maps every RIFF chunk AES31-2 requires", BWF_SOURCE),
    nm(&["7.1", "7.1", "7.1"], Shall, "A transparent implementation maps every RIFF chunk of the BWF file", BWF_SOURCE),
    // 7.2 <fmt> chunk
    na(&["7.2", "7.2", "7.2"], Should, "Readers look up the <fmt> parameters in AES31-2 Annex A", DOC_READERS),
    na(&["7.2", "7.2", "7.2"], Shall, "Software derives the AES subframe count of ST 337 data from Block Align and Quantization Bits", READERS),
    nc(&["7.2", "7.2", "7.2"], Shall, "Quantization Bits is zero where the <fmt> field is not needed (audio that is not PCM)", "not checked; IMF audio is PCM, where the field is needed"),
    part(&["7.2", "7.2", ""], Should, "In an audio-only file, Sample Rate equals Audio Sampling Rate", "compared on the Track File's own descriptor of the Wave PCM Audio Track Files of a package, and under ST 2067-2:2020 on the CPL's copies too; under ST 2067-2:2020, and always for an ADM Audio Track File (ST 2067-204), which complies with it, a differing Track File descriptor is reported by ST 2067-2 Table 4 as a \"shall\" in place of the ST 382 warning", &["SampleRateNotAudioSamplingRate", "ST2067-2/SampleRateNotAudioSampleRate"]),
    nc(&["", "", "7.2"], Should, "In an audio-only file, Sample Rate equals Audio Sampling Rate", NOT_CITED),
    // 7.2.1 Sound Essence Coding
    c(&["7.2.1", "7.2.1", ""], Should, "Uncompressed PCM packed as AES31-2 leaves Sound Essence Coding out", &["ST2067-2/SoundEssenceCodingPresent"]),
    nc(&["", "", "7.2.1"], Should, "Uncompressed PCM packed as AES31-2 leaves Sound Essence Coding out", NOT_CITED),
    nc(&["7.2.1", "7.2.1", "7.2.1"], Shall, "Other codings carry their Sound Essence Coding label from the register", "an absent item means PCM; whether the audio really is PCM needs the essence, which imferno does not decode"),
    na(&["7.2.1", "7.2.1", "7.2.1"], Shall, "Readers take an absent Sound Essence Coding as uncompressed PCM (04.02.02.01.01)", READERS),
    // 7.3 <bext> chunk
    na(&["7.3", "7.3", "7.3"], Should, "Readers look up the <bext> fields in AES31-2", DOC_READERS),
    na(&["7.3", "7.3", "7.3"], Shall, "In the <bext> chunk, a basic UMID leaves the last 32 bytes zero", BWF_CHUNK),
    nm(&["7.3", "7.3", "7.3"], Shall, "Where a <bext> chunk was present, its required fields map exactly to File Package items (Table 3)", BWF_SOURCE),
    nm(&["7.3", "7.3", "7.3"], Shall, "The <bext> UMID is the Package UID of the package holding the Wave Audio Physical Descriptor", BWF_SOURCE),
    // 7.4.1 <levl> chunk
    nm(&["7.4.1", "7.4.1", "7.4.1"], Shall, "Encoders copy every <levl> parameter to the Wave Audio Essence Descriptor", BWF_SOURCE),
    na(&["7.4.1", "7.4.1", "7.4.1"], Shall, "Decoders making a BWF file rebuild or pass on the <levl> chunk", READERS),
    nc(&["7.4.1", "7.4.1", "7.4.1"], ShallNot, "Peak Envelope Data stays little-endian, not reordered to MXF byte order", "would need the peak values worked out from the audio essence; imferno reads neither Peak Envelope Data nor the samples"),
    na(&["7.4.1", "7.4.1", "7.4.1"], Shall, "Readers treat the <levl> data as a plain string of bytes", READERS),
    // 7.4.2 <qlty> chunk
    nc(&["7.4.2", "7.4.2", "7.4.2"], Shall, "Encoders keep the <bext> coding history and every <qlty> field as items of a Wave Audio Physical Descriptor in a lower-level physical package", "where a Wave Audio Physical Descriptor sits (a lower-level Physical Package) is not checked; whether every field of the source BWF was kept needs that file, which is not delivered"),
    nm(&["7.4.2", "7.4.2", "7.4.2"], ShallNot, "Encoders wrapping audio straight to MXF create no Wave Audio Physical Descriptor", "whether the audio came from a BWF file or was encoded directly is not recorded"),
    na(&["7.4.2", "7.4.2", "7.4.2"], Should, "Decoders making a BWF file build new <bext> and <qlty> chunks from the descriptive metadata", READERS),
    // 7.4.3 Other chunks
    na(&["7.4.3", "7.4.3", "7.4.3"], ShouldNot, "Decoders keep the items that carry BWF chunks as dark metadata", READERS),
    na(&["7.4.3", "7.4.3", "7.4.3"], Should, "Decoders making a BWF file rebuild or pass on those chunks", READERS),
    // 7.4.4 Unknown chunks
    nm(&["7.4.4", "7.4.4", "7.4.4"], Should, "Encoders carry unknown BWF chunks in Unknown Chunk sets", "which chunks the encoder did not know is not recorded"),
    nm(&["7.4.4", "7.4.4", "7.4.4"], Should, "Each unknown chunk is its own Unknown Chunk set in the header metadata", "which chunks the encoder did not know is not recorded"),
    nc(&["7.4.4", "7.4.4", "7.4.4"], Shall, "Unknown BWF Chunks of the Wave Audio Physical Descriptor references every Unknown Chunk set of the essence", "Unknown Chunk sets and the Unknown BWF Chunks item are not read"),
    // 8 ST 339 time stamps, V-sync and user data
    nc(&["8", "8", "8"], Should, "Time stamp data goes in the timecode sets of a File Package timecode track", ST337),
    nc(&["8", "8", "8"], Should, "The File Package has a timecode track for each time-stamped ST 337 data stream", ST337),
    nc(&["8", "8", "8"], Should, "Encoders show breaks in the time stamps as successive Timecode Segments", ST337),
    nc(&["8", "8", "8"], Shall, "The extra precision of words 4 and 8 of the time stamp goes in the Origin of the File Package sound track", ST337),
    nc(&["8", "8", "8"], Shall, "That Origin is words 4 and 8 added, in Origin units", ST337),
    nc(&["8", "8", "8"], Shall, "V-sync bursts mark where edit units start", ST337),
    nc(&["8", "8", "8"], Shall, "Those points set the wrapping and indexing of the file", ST337),
    nm(&["8", "8", "8"], ShallNot, "V-sync bursts are not removed from the essence", "whether bursts were removed cannot be seen without the source stream"),
    nc(&["8", "8", "8"], ShallNot, "ST 337 user data streams (data_stream_number other than 7) are not described by this mapping", ST337),
    // 9 AES3 channel status and user data
    nm(&["9.2", "9.2", "9.2"], Shall, "Block Start Offset is the sample offset of the first Z preamble of the original AES3 input", "the original AES3 stream is not delivered"),
    na(&["9.3.4", "9.3.4", "9.3.4"], Should, "Users know the AES3 sample address codes are not the MXF Timecode Track", DOC_READERS),
    na(&["9.3.5", "9.3.5", "9.3.5"], ShouldNot, "Readers do not take AES3 status bytes 14 to 21 as the Timecode Track", READERS),
    nm(&["9.4", "9.4", "9.4"], Shall, "User Data Mode gives, per channel, the extraction method the encoder chose", "which method the encoder chose is recorded only in this item"),
    nc(&["9.4", "9.4", "9.4"], Shall, "User Data Mode equals bits 4 to 7 of channel status byte 1", AES3_ITEMS),
    // Annex A Descriptor sets
    na(&["A", "A", "A"], Should, "Readers use a table's Default for an item that is not encoded", READERS),
    nm(&["A.2", "A.2", "A.2"], Shall, "The AES3 Audio Essence Descriptor is used when AES3 audio is mapped to keep its channel status and other parameters", "whether the source was AES3 and its parameters were meant to be kept is not recorded"),
    // Annex D AES31-2 terms
    na(&["D", "D", "D"], Should, "Readers look up the AES31-2 terms in AES31-2", DOC_READERS),
    na(&["D.2", "D.2", "D.2"], Should, "<fmt>: nSamplesPerSec is the rate at which each channel is played back", BWF_INFO),
    na(&["D.2", "D.2", "D.2"], Should, "<fmt>: nAvgBytesPerSec is the average rate at which the data is transferred", BWF_INFO),
    na(&["D.2", "D.2", "D.2"], Shall, "<fmt>: every channel has the same nBitsPerSample", BWF_INFO),
    na(&["D.2", "D.2", "D.2"], Shall, "<fmt>: nBitsPerSample is present when wFormatTag is PCM (0001h)", BWF_INFO),
    nc(&["D.2", "D.2", "D.2"], Should, "Where nBitsPerSample is absent, Quantization Bits is 0", "not checked; IMF audio is PCM, where the field is present"),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> Description: the first unused character is a null", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Should, "<bext> Description: a summary is in the first 64 characters", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> Originator: the first unused character is a null", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> OriginatorReference: the first unused character is a null", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> OriginationDate is a Gregorian date", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> OriginationDate is 1858-11-17 when unknown", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> OriginationDate year is 0000 to 9999", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> OriginationDate month is 1 to 12", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> OriginationDate day is 1 to 31", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> OriginationDate has all its parts", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> OriginationDate parts are separated by hyphens", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Should, "Players also accept underscore, colon, space and period in the date", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> OriginationTime is 00:00:00 when unknown", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> OriginationTime hour is 00 to 23", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> OriginationTime minute is 00 to 59", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> OriginationTime second is 00 to 59", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> OriginationTime has all its parts", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> OriginationTime parts are separated by colons", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Should, "Players also accept underscore, hyphen, space and period in the time", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> TimeReference is the sample count since midnight of the first sample", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> Version is 0001h for version 1", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> UMID: a basic UMID is followed by 32 zero bytes", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> UMID: all 64 bytes are zero when there is no UMID", BWF_INFO),
    na(&["D.3", "D.3", "D.3"], Shall, "<bext> Reserved: the 190 bytes are zero", BWF_INFO),
    nc(&["D.3", "D.3", "D.3"], Shall, "<bext> CodingHistory: the first unused character is a null", CODING_HISTORY),
    nm(&["D.3", "D.3", "D.3"], Shall, "<bext> CodingHistory: each string describes a coding process applied to the audio", FREE_TEXT),
    nm(&["D.3", "D.3", "D.3"], Should, "<bext> CodingHistory: each new coding process adds a string", "which coding processes were applied to the audio is not recorded anywhere else in the files"),
    // Annex E Simple audio channel mapping (2007; Amendment 1:2012
    // replaces it with Channel ID semantics, which the 2023 edition keeps)
    na(&["E", "", ""], Should, "Applications that follow Annex E say that they implement it", "concerns what an application states about itself, which is not in the files"),
    nm(&["E.1", "", ""], Shall, "Applications that follow Annex E add Channel ID to material package source clips to select one or two channels", ANNEX_E),
    na(&["E.1", "", ""], Shall, "Channel ID of ST 337 audio in AES pairs is read as the structured number of Table E.1", READERS),
    nm(&["E.2", "", ""], Shall, "Applications that follow Annex E add Mono Source Track IDs to source clips that combine single-channel tracks", ANNEX_E),
    nc(&["E.2", "", ""], ShallNot, "No source clip carries both Channel ID and Mono Source Track IDs", "the Channel IDs and Mono Source Track IDs items of source clips are not read; software could check that both are not present"),
    na(&["E.2", "", ""], Shall, "Readers that follow Annex E ignore Source Track ID when Mono Source Track IDs is present", READERS),
    na(&["", "E", "E"], Shall, "Channel ID of ST 337 audio in AES pairs is read as the structured number of Table E.1", READERS),
    // Annex F Several ST 339 time stamps
    nc(&["F.1", "F.1", "F.1"], Shall, "With several Timecode Tracks, Linked Timecode Track ID is the Track ID of the one made from the time stamps", "the AES3 Audio Essence Descriptor items are not read; that the item names a Timecode Track of the package could be checked, which track came from the time stamps cannot"),
    nc(&["F.1", "F.1", "F.1"], Shall, "To tie a Timecode Track to the essence, Linked Timecode Track ID is set to its Track ID", AES3_ITEMS),
    nc(&["F.1", "F.1", "F.1"], Shall, "Each described ST 337 data stream has its own descriptor with its data_stream_number in SMPTE 337 Data Stream Number", ST337),
    // Annex G <levl> chunk
    nc(&["G.1", "G.1", "G.1"], Should, "Positive and negative peak points are found separately (Points Per Peak Value 2)", "Points Per Peak Value is not read"),
    na(&["G.2", "G.2", "G.2"], Shall, "The <levl> chunk has the layout given", BWF_CHUNK),
    na(&["G.2", "G.2", "G.2"], ShallNot, "<levl> ckSize leaves out the 8 bytes of ckID and ckSize", BWF_CHUNK),
    // Annex H <qlty> chunk
    nc(&["H.1", "H.1", "H.1"], Should, "Each <qlty> row ends with CR LF", QLTY_ITEMS),
    nc(&["H.1", "H.1", "H.1"], Shall, "<qlty> variable strings are ASCII", QLTY_ITEMS),
    nc(&["H.1", "H.1", "H.1"], Should, "<qlty> variable strings contain no commas", QLTY_ITEMS),
    nc(&["H.1", "H.1", "H.1"], Should, "Semicolons separate the parts of a <qlty> variable string", QLTY_ITEMS),
    na(&["H.2", "H.2", "H.2"], Shall, "The <qlty> chunk has the layout given", BWF_CHUNK),
    na(&["H.2", "H.2", "H.2"], ShallNot, "<qlty> ckSize leaves out the 8 bytes of ckID and ckSize", BWF_CHUNK),
];

/// Every ST 382 rule states a "shall" or a "should" of its edition.
pub(crate) static UNCOUNTED: &[Uncounted] = &[];
