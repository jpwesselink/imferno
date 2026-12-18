//! Packages that span several volumes (ST 429-9:2007 §5.4, §7, §8): one
//! folder per volume, `vol1/`, `vol2/`, …, each with the same Asset Map and
//! a VOLINDEX.xml giving its Index (Annex A.4, A.5). In most, the picture
//! Track File is split into chunks across them. Splitting an asset is the
//! general structure of §7; the file-system Basic Map Profile of Annex A
//! does not allow it (A.6), so those packages follow another Map Profile.
//! One keeps every Track File whole on one volume, as Annex A does. Committed
//! as `corpus/recipes/volumes/<name>.toml`; the corpus tests check what
//! imferno reports for each, given both volumes and given volume 1 alone.
//!
//! ST 2067-2:2016 and 2020 deliver under ST 429-9:2014, which allows one
//! volume and one chunk only, each chunk's Length the size of the asset
//! (§7.4, for each chunk); ST 2067-2:2013 references no edition of ST
//! 429-9.

/// App #2E 2020, the picture split over volumes 1 and 2.
pub const APP2E_2020: &str = r#"
format = 10
name = "app2e2020-two-volumes"
case = "volumes/app2e2020-two-volumes"
seed = 5
description = "The App #2E 2020 base package written on two volumes in the multi-volume form of ST 429-9:2007 (§5.4, §7, §8), each volume a folder with the same Asset Map and a VOLINDEX.xml: the picture Track File is split into two chunks, the first on volume 1 and the second on volume 2. Splitting an asset is the general structure of §7; the file-system Basic Map Profile of its Annex A does not allow it (A.6). ST 2067-2:2020 delivers under ST 429-9:2014, which allows one volume and one chunk, so the Asset Map breaks five of its rules: the volume count, the chunk count, the volume and the offset of chunk 2 once each, and the Length of each chunk, which is not the size of the picture (§7.4). The joined picture is checked in full."
expect = "ST429-9:2014:5.4/VolumeCountNotOne Error; ST429-9:2014:6.4/ChunkCountNotOne Error; ST429-9:2014:7.2/ChunkVolumeIndexNotOne Error; ST429-9:2014:7.3/ChunkOffsetNotZero Error; ST429-9:2014:7.4/ChunkLengthMismatch Error; ST429-9:2014:7.4/ChunkLengthMismatch Error; IMFERNO:Package/MultiVolumePackage Info"

[[track_file]]
role = "picture"
kind = "picture"

[[track_file]]
role = "audio"
kind = "audio"

[[track_file]]
role = "timed-text"
kind = "timed-text"

[[cpl]]
app = "app2e2020"
track_files = ["picture", "audio", "timed-text"]

[volumes]
count = 2
split = { picture = [1, 2] }
"#;

/// App #2 2016, the picture split over volumes 1 and 2.
pub const APP2_2016: &str = r#"
format = 10
name = "app2v2016-two-volumes"
case = "volumes/app2v2016-two-volumes"
seed = 2
description = "The App #2 2016 base package written on two volumes in the multi-volume form of ST 429-9:2007 (§5.4, §7, §8), each volume a folder with the same Asset Map and a VOLINDEX.xml: the picture Track File is split into two chunks, the first on volume 1 and the second on volume 2. Splitting an asset is the general structure of §7; the file-system Basic Map Profile of its Annex A does not allow it (A.6). ST 2067-2:2016 delivers under ST 429-9:2014, which allows one volume and one chunk, so the Asset Map breaks five of its rules: the volume count, the chunk count, the volume and the offset of chunk 2 once each, and the Length of each chunk, which is not the size of the picture (§7.4). The joined picture is checked in full."
expect = "ST429-9:2014:5.4/VolumeCountNotOne Error; ST429-9:2014:6.4/ChunkCountNotOne Error; ST429-9:2014:7.2/ChunkVolumeIndexNotOne Error; ST429-9:2014:7.3/ChunkOffsetNotZero Error; ST429-9:2014:7.4/ChunkLengthMismatch Error; ST429-9:2014:7.4/ChunkLengthMismatch Error; IMFERNO:Package/MultiVolumePackage Info"

[[track_file]]
role = "picture"
kind = "picture"

[[track_file]]
role = "audio"
kind = "audio"

[[track_file]]
role = "timed-text"
kind = "timed-text"

[[cpl]]
app = "app2v2016"
track_files = ["picture", "audio", "timed-text"]

[volumes]
count = 2
split = { picture = [1, 2] }
"#;

/// App #2 2013, the picture split over volumes 1 and 2 and the audio on
/// volume 2.
pub const APP2_2013: &str = r#"
format = 10
name = "app2v2013-two-volumes"
case = "volumes/app2v2013-two-volumes"
seed = 1
description = "The App #2 2013 base package written on two volumes in the multi-volume form of ST 429-9:2007 (§5.4, §7, §8), each volume a folder with the same Asset Map and a VOLINDEX.xml: the picture Track File is split into two chunks, the first on volume 1 and the second on volume 2, and the audio Track File is on volume 2. Splitting an asset is the general structure of §7; the file-system Basic Map Profile of its Annex A does not allow it (A.6). ST 2067-2:2013 references no edition of ST 429-9 and sets no delivery rules, so no rule is broken; imferno joins the picture and checks every file in full."
expect = "IMFERNO:Package/MultiVolumePackage Info; IMFERNO:Package/DeliveryNotChecked Info"

[[track_file]]
role = "picture"
kind = "picture"

[[track_file]]
role = "audio"
kind = "audio"

[[track_file]]
role = "timed-text"
kind = "timed-text"

[[cpl]]
app = "app2v2013"
track_files = ["picture", "audio", "timed-text"]

[volumes]
count = 2
place = { audio = 2 }
split = { picture = [1, 2] }
"#;

/// App #2 2013 on two volumes, each Track File whole on one of them: the
/// picture on volume 1, the audio and the timed text on volume 2. The form
/// of the file-system Basic Map Profile (ST 429-9:2007 Annex A): assets
/// spread over the volumes, none split (A.6).
pub const APP2_2013_NO_SPLIT: &str = r#"
format = 10
name = "app2v2013-two-volumes-no-split"
case = "volumes/app2v2013-two-volumes-no-split"
seed = 3
description = "The App #2 2013 base package written on two volumes in the multi-volume form of ST 429-9:2007 (§5.4, §7, §8), each volume a folder with the same Asset Map and a VOLINDEX.xml (Annex A.4, A.5): the picture Track File and the documents are on volume 1, the audio and timed text Track Files on volume 2, each whole in one chunk. This is the form of the file-system Basic Map Profile of Annex A, which lets a package span volumes but not split an asset (A.6). ST 2067-2:2013 references no edition of ST 429-9 and sets no delivery rules, so no rule is broken; imferno reads both volumes and checks every file in full."
expect = "IMFERNO:Package/MultiVolumePackage Info; IMFERNO:Package/DeliveryNotChecked Info"

[[track_file]]
role = "picture"
kind = "picture"

[[track_file]]
role = "audio"
kind = "audio"

[[track_file]]
role = "timed-text"
kind = "timed-text"

[[cpl]]
app = "app2v2013"
track_files = ["picture", "audio", "timed-text"]

[volumes]
count = 2
place = { audio = 2, timed-text = 2 }
"#;

/// App #2 2013 on three volumes: the picture split over all three, the
/// audio on volume 2 and the timed text on volume 3.
pub const APP2_2013_THREE: &str = r#"
format = 10
name = "app2v2013-three-volumes"
case = "volumes/app2v2013-three-volumes"
seed = 4
description = "The App #2 2013 base package written on three volumes in the multi-volume form of ST 429-9:2007 (§5.4, §7, §8), each volume a folder with the same Asset Map and a VOLINDEX.xml: the picture Track File is split into three chunks, one on each volume in order, the audio Track File is on volume 2 and the timed text Track File on volume 3. Splitting an asset is the general structure of §7; the file-system Basic Map Profile of its Annex A does not allow it (A.6). ST 2067-2:2013 references no edition of ST 429-9 and sets no delivery rules, so no rule is broken; imferno joins the three chunks of the picture and checks every file in full."
expect = "IMFERNO:Package/MultiVolumePackage Info; IMFERNO:Package/DeliveryNotChecked Info"

[[track_file]]
role = "picture"
kind = "picture"

[[track_file]]
role = "audio"
kind = "audio"

[[track_file]]
role = "timed-text"
kind = "timed-text"

[[cpl]]
app = "app2v2013"
track_files = ["picture", "audio", "timed-text"]

[volumes]
count = 3
place = { audio = 2, timed-text = 3 }
split = { picture = [1, 2, 3] }
"#;

/// Every committed multi-volume case.
pub const VOLUME_CASES: &[&str] = &[
    APP2E_2020,
    APP2_2016,
    APP2_2013,
    APP2_2013_NO_SPLIT,
    APP2_2013_THREE,
];
