//! Later editions whose schema element declares the same as an earlier one.
//!
//! imferno validates a Packing List of ST 2067-2:2020 against the ST
//! 2067-2:2016 Annex K schema, the MaxCLL / MaxFALL of ST 2067-21:2020,
//! 2023 and 2026 against the ST 2067-21:2016 schema, and the Audio Routing
//! and Mixing Macro of ST 2067-103:2021 against the ST 2067-103:2014 schema,
//! and reports a finding in the edition of the package, Application or OPL
//! (`xsd::in_edition`). That is
//! the same check as validating against the edition's own element only
//! while the two declare the same. Each of those elements is vendored; this
//! test holds it to the schema imferno validates with.

#[path = "support/xsd_model.rs"]
mod xsd_model;

use std::path::PathBuf;

use xsd_model::SOURCES;

fn specs_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("specs")
}

fn read(file: &str) -> String {
    let path = specs_dir().join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The ST 2067-2:2020 Annex J element breaks the `urn:uuid:` pattern of the
/// Packing List `Id` over two lines; the 2016 element has it on one. With
/// the line break no UUID matches the pattern, so it is read as the one-line
/// pattern of every other SMPTE schema.
const PKL_2020_UUID_BREAK: (&str, &str) = (
    "-[0-9a-fA-F]{4}-\n[0-9a-fA-F]{12}\"/>",
    "-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}\"/>",
);

#[test]
fn later_editions_declare_the_same_as_the_validated_schema() {
    let mut checked = 0;
    for source in SOURCES {
        let validated = format!("{:?}", xsd_model::parse(&read(source.file)));
        for (label, _, file) in source.also {
            // (SMPTE publishes these elements with CRLF line ends.)
            let mut text = read(file).replace("\r\n", "\n");
            if *file == "st2067-2b-2020.xsd" {
                assert!(
                    text.contains(PKL_2020_UUID_BREAK.0),
                    "{file}: the known line break in the UUID pattern is gone; drop the fix-up"
                );
                text = text.replace(PKL_2020_UUID_BREAK.0, PKL_2020_UUID_BREAK.1);
            }
            let own = format!("{:?}", xsd_model::parse(&text));
            assert_eq!(
                own, validated,
                "{} {label}: {file} does not declare the same as {}",
                source.spec, source.file
            );
            checked += 1;
        }
    }
    assert_eq!(
        checked, 5,
        "ST 2067-21 2020, 2023, 2026, ST 2067-2 2020 and ST 2067-103 2021"
    );
}
