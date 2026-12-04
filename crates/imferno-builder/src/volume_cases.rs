//! Packages that span two volumes (ST 429-9:2007 §5.4, §7, §8): one folder
//! per volume, `vol1/` and `vol2/`, each with the same Asset Map and a
//! VOLINDEX.xml giving its Index, the picture Track File split into two
//! chunks across them. Committed as `corpus/recipes/volumes/<case ID>.toml`;
//! the corpus tests check what imferno reports for each, given both
//! volumes and given volume 1 alone.
//!
//! ST 2067-2:2016 and 2020 deliver under ST 429-9:2014, which allows one
//! volume only; ST 2067-2:2013 references no edition of ST 429-9.

/// App #2E 2020, the picture split over volumes 1 and 2.
pub const APP2E_2020: &str = r#"
format = 2
name = "app2e2020-two-volumes"
seed = 5
description = "The App #2E 2020 base package written on two volumes, as ST 429-9:2007 describes: the picture Track File is split into two chunks, the first on volume 1 and the second on volume 2. ST 2067-2:2020 delivers under ST 429-9:2014, which allows one volume, so the Asset Map breaks four of its rules, each once; the joined picture is checked in full."
expect = "ST429-9:2014:5.4/VolumeCountNotOne Error; ST429-9:2014:6.4/ChunkCountNotOne Error; ST429-9:2014:7.2/ChunkVolumeIndexNotOne Error; ST429-9:2014:7.3/ChunkOffsetNotZero Error; IMFERNO:Package/MultiVolumePackage Info"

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
format = 2
name = "app2v2016-two-volumes"
seed = 2
description = "The App #2 2016 base package written on two volumes, as ST 429-9:2007 describes: the picture Track File is split into two chunks, the first on volume 1 and the second on volume 2. ST 2067-2:2016 delivers under ST 429-9:2014, which allows one volume, so the Asset Map breaks four of its rules, each once; the joined picture is checked in full."
expect = "ST429-9:2014:5.4/VolumeCountNotOne Error; ST429-9:2014:6.4/ChunkCountNotOne Error; ST429-9:2014:7.2/ChunkVolumeIndexNotOne Error; ST429-9:2014:7.3/ChunkOffsetNotZero Error; IMFERNO:Package/MultiVolumePackage Info"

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
format = 2
name = "app2v2013-two-volumes"
seed = 1
description = "The App #2 2013 base package written on two volumes, as ST 429-9:2007 describes: the picture Track File is split into two chunks, the first on volume 1 and the second on volume 2, and the audio Track File is on volume 2. ST 2067-2:2013 references no edition of ST 429-9 and sets no delivery rules, so nothing is wrong; imferno joins the picture and checks every file in full."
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

/// Every committed multi-volume case.
pub const VOLUME_CASES: &[&str] = &[APP2E_2020, APP2_2016, APP2_2013];
