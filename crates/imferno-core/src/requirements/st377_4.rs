//! Requirements of SMPTE ST 377-4 (MXF Multichannel Audio Labeling
//! Framework), editions 2012 and 2021 (clause per edition, in that order).
//!
//! The label checks read the MCA label sub-descriptors of Wave PCM Audio
//! Track Files (the three subclasses of this standard) and the IAB
//! Soundfield label of ST 2067-201, a subclass of the same framework. They
//! do not read the ADM soundfield group labels of ST 2131 (ADM Audio Track
//! Files, ST 2067-204) or the MGA soundfield group labels of ST 2127-1 (MGA
//! S-ADM Track Files, ST 2067-203), which are subclasses of this
//! standard's soundfield group label too, so the rules on every label are
//! `part`. Links between labels are resolved among the labels of the whole
//! file, not per File Package.

use super::ReqStrength::{Shall, ShallNot, Should, ShouldNot};
use super::{c, na, nc, nm, nm_part, part, Entry, Uncounted};
use super::{FREE_TEXT, MEANING, READERS, SPECS};

/// Membership is recorded only by the links.
const LINK_ONLY: &str = "whether a channel belongs to a soundfield group, or a soundfield group to a group of soundfield groups, is recorded only by the link item itself; nothing else in the files says so";
/// Membership, where ST 2067-2 makes the link required.
const LINK_ONLY_IMF: &str = "ST 2067-2 Table 7 requires the link on every channel label of IMF Wave audio, which is checked; outside that, whether a channel belongs to a soundfield group is recorded only by the link itself";
/// Dialog in the essence.
const DIALOG: &str =
    "whether the content has dialog, and in which languages, is in the audio essence, which imferno does not listen to";
/// Required items of Table 3 on a subclass.
const REQUIRED_ITEMS: &str = "of the items Table 3 requires, only the MCA Link ID is checked on the three label kinds of this standard in Wave PCM Audio Track Files, not on the ADM (ST 2131) or MGA (ST 2127-1) soundfield group labels; the MCA Label Dictionary ID and MCA Tag Symbol are checked to be present only on the ST 2067-201 IAB label";
/// The label item rules read the labels of Wave PCM and IAB audio only.
const ITEM_SCOPE: &str = "checked on every label of Wave PCM Audio Track Files and on the ST 2067-201 IAB Soundfield label; the ADM soundfield group labels of ST 2131 (ADM Audio Track Files) and the MGA soundfield group labels of ST 2127-1 (MGA S-ADM Track Files), subclasses of this standard's soundfield group label, are not read by the rule";
/// The two channel-association rules of ST 2067-2.
const CHANNEL_ID: &str = "for IMF Wave audio ST 2067-2's MCAChannelIDConflict reports a channel ID of 0 or above the channel count and two labels naming one channel; whether the ID is the position of the labelled audio among the packed channels depends on the audio, which imferno does not listen to";

pub(crate) static ENTRIES: &[Entry] = &[
    // 5.1.1 AudioChannelLabelSubDescriptor (2021: 5.1.1.1 constraints)
    nm(&["5.1.1", ""], Shall, "A channel label gives the intended routing destination of its channel", MEANING),
    nm(&["", "5.1.1.1"], Shall, "A channel label gives the channel's intended routing destination in its MCA Label Dictionary ID", MEANING),
    part(&["5.1.1", "5.1.1.1"], Shall, "Each channel label is associated with one audio channel", "for IMF Wave audio ST 2067-2's MCAChannelIDConflict reports two labels naming one channel and a channel ID outside the file's channels; elsewhere (and in a file with several File Packages) not checked", &["ST2067-2/MCAChannelIDConflict"]),
    nm_part(&["5.1.1", "5.1.1.1"], Shall, "The label of a channel in a soundfield group carries the SoundfieldGroupLinkID of that group", LINK_ONLY_IMF, &["ST2067-2/SoundfieldGroupLinkIDMissing"]),
    nm(&["", "5.1.1.1"], ShallNot, "The label of a channel in no soundfield group carries no SoundfieldGroupLinkID", LINK_ONLY),
    part(&["", "5.1.1.1"], Shall, "A channel is in at most one soundfield group", "a channel label links one group; two labels for one channel are reported for IMF Wave audio by ST 2067-2's MCAChannelIDConflict, whatever groups they link, and not elsewhere", &["ST2067-2/MCAChannelIDConflict"]),
    // 5.1.1.2 precedence (2021)
    na(&["", "5.1.1.2"], Shall, "Readers take an optional item missing from a channel label from its linked soundfield group label", READERS),
    na(&["", "5.1.1.2"], Shall, "Readers give a channel label's value precedence over its soundfield group label's", READERS),
    // 5.1.2 SoundfieldGroupLabelSubDescriptor (2021: 5.1.2.1 constraints)
    nm(&["5.1.2", ""], Shall, "A soundfield group label gives the intended soundfield configuration of its channels", MEANING),
    nm(&["", "5.1.2.1"], Shall, "A soundfield group label gives the intended soundfield configuration in its MCA Label Dictionary ID", MEANING),
    nm(&["5.1.2", ""], Shall, "Each soundfield group label is associated with a soundfield group of its own", MEANING),
    nm(&["", "5.1.2.1"], Shall, "All channels of a soundfield group carry the same SoundfieldGroupLinkID", LINK_ONLY),
    nm(&["5.1.2", "5.1.2.1"], Shall, "The label of a soundfield group in a group of soundfield groups carries the GroupOfSoundfieldGroupsLinkID of that group", LINK_ONLY),
    nm(&["", "5.1.2.1"], ShallNot, "The label of a soundfield group in no group of soundfield groups carries no GroupOfSoundfieldGroupsLinkID", LINK_ONLY),
    // Not read on ADM or MGA labels, but ST 2131 §10.3 and ST 2127-1 let
    // their soundfield group labels be referenced by zero channel labels.
    c(&["5.1.2", "5.1.2.1"], Shall, "Each soundfield group label is referenced by one or more channel labels", &["SoundfieldGroupUnreferenced"]),
    // 5.1.2.2 precedence (2021)
    na(&["", "5.1.2.2"], Should, "Readers take an optional item missing from a soundfield group label from its channel labels when they agree", READERS),
    na(&["", "5.1.2.2"], Should, "Readers take an optional item missing from a soundfield group label from its linked group of soundfield groups", READERS),
    na(&["", "5.1.2.2"], Shall, "Readers give a soundfield group label's value precedence over its group of soundfield groups'", READERS),
    // 5.1.3 GroupOfSoundfieldGroupsLabelSubDescriptor (2021: 5.1.3.1)
    nm(&["5.1.3", ""], Should, "A group of soundfield groups label gives the intended use of its soundfield groups", MEANING),
    nm(&["", "5.1.3.1"], Should, "A group of soundfield groups label gives the intended use of its soundfield groups in its MCA Label Dictionary ID", MEANING),
    nm(&["5.1.3", ""], Shall, "Each group of soundfield groups label is associated with a group of soundfield groups of its own", MEANING),
    nm(&["", "5.1.3.1"], Shall, "All soundfield groups of a group of soundfield groups carry the same link to it", LINK_ONLY),
    nc(&["5.1.3", "5.1.3.1"], Shall, "Each group of soundfield groups label is referenced by one or more soundfield group labels", "not checked: no rule looks for a group of soundfield groups label whose MCA Link ID no soundfield group label lists"),
    // 5.1.3.2 precedence (2021)
    na(&["", "5.1.3.2"], Should, "Readers take an optional item missing from a group of soundfield groups label from its soundfield groups when a single value follows", READERS),
    na(&["", "5.1.3.2"], Shall, "Readers give a group of soundfield groups label's value precedence over its soundfield group labels'", READERS),
    na(&["", "5.1.3.2"], Shall, "Readers give a group of soundfield groups label's value precedence over a value found from its channel labels", READERS),
    // 5.2 MCA Label Dictionary ID semantics (2012; 2021 has no shall)
    na(&["5.2", ""], Shall, "Documents that use the framework define a UL for the MCA Label Dictionary ID of each label", SPECS),
    na(&["5.2", ""], Should, "Documents that use the framework also define the MCA Tag Symbol values", SPECS),
    // 5.3 Extension
    na(&["5.3", "5.3"], Shall, "Labels are extended only by registering items, registering new subclasses or ST 377-1 §9 application metadata", "concerns how other documents define extensions; an unknown item in a file is allowed"),
    na(&["5.3", "5.3"], Shall, "Readers ignore extension items they do not recognise", READERS),
    // 6.1 Object model
    nc(&["6.1", "6.1"], Shall, "The framework consists of instances of the three concrete subclasses, never of the abstract MCALabelSubDescriptor", "not checked: a set with the abstract class's key (byte 15 6Ah) is not read as a label and not reported"),
    nc(&["6.1", "6.1"], Shall, "All labels of the audio a File Package describes are in that File Package", "not checked: labels are read from the whole file, not per File Package"),
    nc(&["6.1", "6.1"], Shall, "A soundfield group label links only groups of soundfield groups in its own File Package", "not checked: the GroupOfSoundfieldGroupsLinkID is not resolved at all (see 6.5.1)"),
    part(&["6.1", "6.1"], Shall, "A channel label links only soundfield groups in its own File Package", "the link is checked to name a soundfield group label of the same file, not of the same File Package; in a file with one File Package (an IMF Track File) that is the same", &["SoundfieldGroupLinkIDMismatch"]),
    // 6.2 KLV set keys
    nc(&["6.2", "6.2"], Shall, "Labels are encoded as ST 336 KLV local sets as ST 377-1 specifies", "not checked as a rule of its own: the header metadata parser reads the sets, but a label set that is not a well-formed local set is not reported against this clause"),
    nc(&["6.2", "6.2"], Shall, "The set keys are as Table 1 gives them", "not checked: a label set is recognised by its key, so a label written with another key is not read as a label and not reported"),
    nc(&["6.2", "6.2"], Shall, "Bytes 14 and 15 of the set keys are as Table 2 gives them", "not checked: a label set is recognised by its key, so a label written with other bytes 14 and 15 is not read as a label and not reported"),
    // 6.3 MCALabelSubDescriptor
    part(&["6.3", "6.3"], Shall, "Table 3: every label carries an MCA Label Dictionary ID", "checked only on the ST 2067-201 IAB Soundfield label; a channel, soundfield group or group of soundfield groups label without one is not reported", &["ST2067-201/MCALabelDictionaryIDMissing"]),
    part(&["6.3", "6.3"], Shall, "Table 3: every label carries an MCA Link ID", ITEM_SCOPE, &["MCALinkIDMissing"]),
    part(&["6.3", "6.3"], Shall, "Table 3: every label carries an MCA Tag Symbol", "checked only on the ST 2067-201 IAB Soundfield label; a channel, soundfield group or group of soundfield groups label without one is not reported", &["ST2067-201/MCATagSymbolMissing"]),
    part(&["6.3.1", "6.3.1"], Shall, "The MCA Label Dictionary ID is a registered UL that says what the label means", "labels in ST 2067-8's own UL range are compared with its tables (ST 2067-2 §5.3.6.6) and the IAB label with its one UL; other values are not checked to be a UL listed in the SMPTE Labels register; what a label means is the application's", &["ST2067-2/MCALabelNotPerTable8", "ST2067-201/MCALabelDictionaryIDInvalid"]),
    part(&["6.3.2", "6.3.2"], Shall, "The MCA Link ID identifies its label instance uniquely", ITEM_SCOPE, &["MCALinkIDNotUnique"]),
    part(&["6.3.3", "6.3.3"], Shall, "The MCA Tag Symbol is 2 to 8 alphanumeric characters, starting with a letter", ITEM_SCOPE, &["MCATagSymbolSyntax"]),
    nm(&["6.3.3", "6.3.3"], Should, "The MCA Tag Symbol is readable and a mnemonic of the label's meaning", FREE_TEXT),
    nm(&["6.3.4", ""], Shall, "An MCA Tag Name, when present, describes what the label stands for", FREE_TEXT),
    nm_part(&["6.3.5", ""], Shall, "The MCA Channel ID is the number of the channel within the essence, as ST 377-1 Am1 defines it", CHANNEL_ID, &["ST2067-2/MCAChannelIDConflict"]),
    nm_part(&["", "6.3.5"], Shall, "The MCA Channel ID is the channel's position in the packing order of the file's channels", CHANNEL_ID, &["ST2067-2/MCAChannelIDConflict"]),
    part(&["6.3.6", ""], Shall, "The RFC 5646 Spoken Language is an RFC 5646 language tag", ITEM_SCOPE, &["RFC5646SpokenLanguageSyntax"]),
    nm(&["", "6.3.6"], Should, "An RFC 5646 Spoken Language is present when the content has dialog", DIALOG),
    nm(&["", "6.3.6"], ShallNot, "No RFC 5646 Spoken Language is present when the content has no dialog", DIALOG),
    nm(&["6.3.7", ""], Shall, "The MCA Title names the overall program the audio belongs to", FREE_TEXT),
    nm(&["6.3.8", ""], Shall, "The MCA Title Version names the version of the program", FREE_TEXT),
    part(&["6.3.8", "6.3.8"], Should, "The MCA Title Version is included even when only one version is known", "ST 2067-2 Table 7 requires it on the soundfield group and group of soundfield groups labels of IMF Wave audio, which is checked; a channel label or an IAB label without it is not reported", &["ST2067-2/SoundfieldGroupMissingMCATitleVersion", "ST2067-2/GroupOfSoundfieldGroupsMissingMCATitleVersion"]),
    nm(&["6.3.9", ""], Shall, "The MCA Title Sub-Version names the sub-version of the program", FREE_TEXT),
    nc(&["6.3.9", "6.3.9"], Should, "The MCA Title Sub-Version is included even when only one sub-version is known", "not checked: no rule reports a label without an MCA Title Sub-Version"),
    nm(&["6.3.10", ""], Shall, "The MCA Episode says which episode of the title it is", FREE_TEXT),
    nm(&["6.3.10", ""], Shall, "The MCA Episode value holds the title of that program instance", FREE_TEXT),
    nm(&["6.3.11", ""], Shall, "The MCA Partition Kind names the kind of partition of the program", FREE_TEXT),
    nm(&["6.3.12", ""], Shall, "The MCA Partition Number gives the position of the partition in the program", FREE_TEXT),
    part(&["", "6.3.12"], Shall, "MCA Partition Number is present if and only if MCA Partition Kind is", ITEM_SCOPE, &["MCAPartitionNumberKindUnpaired"]),
    nc(&["", "6.3.12"], Should, "MCA Partition Number values use only the characters 0-9, A-Z and a-z", "not checked: the characters of the value are not looked at"),
    nc(&["6.3.13", ""], Shall, "The MCA Audio Content Kind gives the kind of content as RP 428-4 describes it", "not checked: RP 428-4:2010 gives no list of values to compare with, only examples of the content of an audio file (dialog, music, effects, narration, commentary, time code); checking it would take judging whether the words of the value describe the audio, which the files do not show"),
    nc(&["", "6.3.13"], ShouldNot, "The legacy MCA Audio Content Kind is not present", "not checked: no rule reports a label that carries it (ST 2067-2 Table 7 even requires it on IMF soundfield group labels)"),
    nm(&["", "6.3.13"], Shall, "The MCA Audio Content Kind gives the kind of content in the audio", MEANING),
    nc(&["6.3.14", ""], Shall, "The MCA Audio Element Kind gives the kind of audio element as RP 428-4 describes it", "not checked: RP 428-4:2010 gives no list of values to compare with, only examples of the type of an audio file (printmaster, stem, music and effects, composite mix, visually or hearing impaired); checking it would take judging whether the words of the value describe the audio, which the files do not show"),
    nc(&["", "6.3.14"], ShouldNot, "The legacy MCA Audio Element Kind is not present", "not checked: no rule reports a label that carries it (ST 2067-2 Table 7 even requires it on IMF soundfield group labels)"),
    nm(&["", "6.3.14"], Shall, "The MCA Audio Element Kind gives the kind of audio element in the audio", MEANING),
    part(&["", "6.3.15"], Shall, "MCA Content is present only together with MCA Use Class", ITEM_SCOPE, &["MCAContentWithoutUseClass"]),
    part(&["", "6.3.16"], Shall, "MCA Use Class is present only together with MCA Content", ITEM_SCOPE, &["MCAUseClassWithoutContent"]),
    nm(&["", "6.3.18"], Shall, "MCA Content Differentiator is present only where it is needed to tell audio apart", "whether other audio with the same label values exists, in this delivery or elsewhere, is not in the files"),
    part(&["", "6.3.19"], ShallNot, "No MCA Spoken Language Attribute without an RFC 5646 Spoken Language", ITEM_SCOPE, &["SpokenLanguageAttributeWithoutLanguage"]),
    nm(&["", "6.3.20"], Shall, "RFC 5646 Additional Spoken Languages is present when the dialog has languages besides the primary one", DIALOG),
    part(&["", "6.3.20"], Shall, "RFC 5646 Additional Spoken Languages lists RFC 5646 tags separated by white space", ITEM_SCOPE, &["AdditionalSpokenLanguagesSyntax"]),
    part(&["", "6.3.20"], ShallNot, "No RFC 5646 Additional Spoken Languages without an RFC 5646 Spoken Language", ITEM_SCOPE, &["AdditionalSpokenLanguagesWithoutLanguage"]),
    part(&["", "6.3.21"], ShallNot, "No MCA Additional Spoken Language Attributes without RFC 5646 Additional Spoken Languages", ITEM_SCOPE, &["AdditionalLanguageAttributesWithoutLanguages"]),
    part(&["", "6.3.21"], Shall, "There is an attribute entry for each additional spoken language", "the sentence names the MCA Spoken Language Attribute, which holds the primary language's attribute; it is checked as read for the MCA Additional Spoken Language Attributes (entries counted against the additional languages, reported as a warning), and only when both items are present: a label with Additional Spoken Languages but no Additional Spoken Language Attributes item is not reported; the literal reading is not checked; ADM (ST 2131) and MGA (ST 2127-1) labels are not read", &["AdditionalLanguageAttributesCount"]),
    part(&["", "6.3.21"], Shall, "The attribute entries are separated by white space", "the entries are split at white space and counted; a value with another separator is reported only when the count then differs from the number of additional languages; ADM (ST 2131) and MGA (ST 2127-1) labels are not read", &["AdditionalLanguageAttributesCount"]),
    // 6.4 AudioChannelLabelSubDescriptor
    part(&["6.4", "6.4"], Shall, "A channel label carries the required items of Table 4", REQUIRED_ITEMS, &["MCALinkIDMissing"]),
    nm_part(&["6.4.1", "6.4.1"], Shall, "The label of a channel in a soundfield group carries a SoundfieldGroupLinkID", LINK_ONLY_IMF, &["ST2067-2/SoundfieldGroupLinkIDMissing"]),
    // Channel labels occur only in Wave audio: ST 2067-203 and ST 2067-204
    // forbid them in MGA and ADM files, ST 2067-201 in IAB files.
    c(&["6.4.1", "6.4.1"], Shall, "A SoundfieldGroupLinkID is the MCA Link ID of the channel's soundfield group label", &["SoundfieldGroupLinkIDMismatch"]),
    // 6.5 SoundfieldGroupLabelSubDescriptor
    part(&["6.5", "6.5"], Shall, "A soundfield group label carries the required items of Table 5", REQUIRED_ITEMS, &["MCALinkIDMissing"]),
    nc(&["6.5.1", "6.5.1"], Shall, "A GroupOfSoundfieldGroupsLinkID lists MCA Link IDs of the groups of soundfield groups the group belongs to", "not checked: the listed IDs are not compared with the MCA Link IDs of the file's group of soundfield groups labels"),
    // 6.6 GroupOfSoundfieldGroupsLabelSubDescriptor
    part(&["6.6", "6.6"], Shall, "A group of soundfield groups label carries the required items of Table 6", REQUIRED_ITEMS, &["MCALinkIDMissing"]),
    // 7 Textual representation (2012; removed in 2021)
    na(&["7", ""], Should, "Implementations offer a textual form of the labels", READERS),
    na(&["7", ""], Should, "That textual form is a Unicode string", "concerns a text form implementations offer, which is not in the files"),
    na(&["7", ""], Shall, "That textual form is a valid RFC 5646 Language Tag", "concerns a text form implementations offer, which is not in the files"),
];

/// Rules that check what an edition states without a "shall".
pub(crate) static UNCOUNTED: &[Uncounted] = &[
    Uncounted { rule: "RFC5646SpokenLanguageSyntax", why: "2021 §6.3.6 says the item is an RFC 5646 tag without a shall (2012 §6.3.6 has one); the rule reports a value that is not a tag as a warning" },
];
