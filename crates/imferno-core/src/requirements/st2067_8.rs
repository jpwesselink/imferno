//! Requirements of SMPTE ST 2067-8:2013 (Common Audio Labels).
//!
//! ST 2067-8 has no rules of its own: the labels it defines are checked by
//! the ST 2067-2 rules on §5.3.6.6 (Table 8), which read the MCA labels of
//! Wave PCM Audio Track Files.

use super::ReqStrength::{Shall, Should};
use super::{na, part, Entry, Uncounted};
use super::{DEF, SPECS};

/// What the ST 2067-2 Table 8 check reads of a label UL.
const UL_LAYOUT: &str = "checked on the MCA labels of Wave PCM Audio Track Files: a UL with this standard's bytes 1 to 12 must name an entry of its table, with the reserved bytes zero; the labels of ADM Audio Track Files (ST 2067-204) are not read, and byte 8 is not compared: the tables give it as the registry version at the point the label was registered, the ST 298 version byte, which says when a label entered the register and not which label it is, so labels are matched with byte 8 masked and a UL with another version byte names the same entry";

pub(crate) static ENTRIES: &[Entry] = &[
    // 4 Parameters
    na(&["4"], Shall, "Audio Channels, Soundfield Groups and Groups of Soundfield Groups are described by the parameters of ST 428-12", DEF),
    // 5 Audio Channels
    na(&["5.1"], Shall, "The Audio Channels of this standard are those of Table 1 and of ST 428-12", DEF),
    part(&["5.2"], Shall, "An Audio Channel UL of this standard is laid out as Table 2 gives it", UL_LAYOUT, &["ST2067-2/MCALabelNotPerTable8"]),
    // 6 Soundfield Groups
    na(&["6"], Shall, "The Soundfield Groups of this standard are those of Table 3 and of ST 428-12", DEF),
    part(&["6"], Shall, "A Soundfield Group UL of this standard is laid out as Table 4 gives it", UL_LAYOUT, &["ST2067-2/MCALabelNotPerTable8"]),
    // 7 Group of Soundfield Groups
    na(&["7"], Shall, "The Groups of Soundfield Groups of this standard are those of Table 5", DEF),
    part(&["7"], Shall, "A Group of Soundfield Groups UL of this standard is laid out as Table 6 gives it", UL_LAYOUT, &["ST2067-2/MCALabelNotPerTable8"]),
    // Annex B (normative): guidelines for further labels
    na(&["B"], Should, "Specifications that define new channels or soundfield groups follow ST 428-12 Annex D", SPECS),
    na(&["B"], Should, "A specification that defines a Group of Soundfield Groups gives it a Name that says what it is for", SPECS),
    na(&["B"], Should, "The Symbol of such a group is a mnemonic of its Name and follows ST 428-12 §5.4", SPECS),
];

/// ST 2067-8 has no rules of its own.
pub(crate) static UNCOUNTED: &[Uncounted] = &[];
