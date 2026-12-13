//! Validation options as the JS bindings (NAPI, WASM) receive them: one
//! strict parser, so both bindings accept and reject exactly the same input.
//!
//! A key that is present must have the right type; a key the entry point
//! does not take is an error. `null` on a known option counts as absent
//! (JS `undefined` in an object reaches Rust as `null`), also on one the
//! entry point does not take; an unknown key is an error even as `null`,
//! so a typo (`skipHash`) never passes silently.

use super::{RulesConfig, ValidationOptions};
use crate::validation::{
    parse_app_spec_targets, parse_core_spec_target, parse_cpl_spec_target, parse_iab_spec_target,
};

/// Which entry point the options are for; it decides the accepted keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionScope {
    /// In-memory XML (`validatePackage` given the XML alone, `validateDocument`
    /// and the typed document functions): no disk, so no disk keys.
    InMemory,
    /// A package directory (`validatePackage` given `{ path }`, or in WASM
    /// the package files):
    /// adds `skipDiskChecks` and `skipHashes`.
    Path,
    /// A URI (`validatePackage` given `{ uri }`): adds `credentials`,
    /// which the binding parses itself.
    Uri,
    /// One document (`validateDocument` and the typed document
    /// functions): the in-memory keys without `with`, which only a package
    /// has.
    Document,
}

const COMMON: &[&str] = &[
    "rules",
    "coreSpec",
    "cplSpec",
    "iabSpec",
    "app2eSpec",
    "aggregateRepeats",
    "with",
];
const DISK: &[&str] = &["skipDiskChecks", "skipHashes"];
/// The IMSC version and profile of a timed text document validated on its
/// own: one document only.
const TIMED_TEXT: &[&str] = &["imsc", "imscProfile"];

impl OptionScope {
    /// Whether the disk keys are taken.
    fn disk(self) -> bool {
        matches!(self, OptionScope::Path | OptionScope::Uri)
    }

    fn accepts(self, key: &str) -> bool {
        (COMMON.contains(&key) && !(self == OptionScope::Document && key == "with"))
            || (self.disk() && DISK.contains(&key))
            || (self == OptionScope::Uri && key == "credentials")
            || (self == OptionScope::Document && TIMED_TEXT.contains(&key))
    }

    fn keys(self) -> Vec<&'static str> {
        let mut keys = COMMON.to_vec();
        if self == OptionScope::Document {
            keys.retain(|k| *k != "with");
        }
        if self.disk() {
            keys.extend_from_slice(DISK);
        }
        if self == OptionScope::Uri {
            keys.push("credentials");
        }
        if self == OptionScope::Document {
            keys.extend_from_slice(TIMED_TEXT);
        }
        keys
    }
}

/// Parse a bindings options object into [`ValidationOptions`].
///
/// `None` or `null` gives the defaults. Errors name the offending key.
pub fn parse_binding_options(
    value: Option<&serde_json::Value>,
    scope: OptionScope,
) -> Result<ValidationOptions, String> {
    let obj = match value {
        None | Some(serde_json::Value::Null) => return Ok(defaults(scope)),
        Some(serde_json::Value::Object(obj)) => obj,
        Some(other) => {
            return Err(format!(
                "options must be an object, got {}",
                type_name(other)
            ))
        }
    };

    // A key no entry point knows is an error, even as `null` (a typo).
    // `null` on a known key is "not set", also when this entry point does
    // not take the key; any other value must be in scope.
    for (key, value) in obj {
        // The URI scope takes every known key but those of one document.
        let known = value.is_null()
            && (OptionScope::Uri.accepts(key) || OptionScope::Document.accepts(key));
        if !known && !scope.accepts(key) {
            return Err(format!(
                "unknown option `{key}` (expected one of: {})",
                scope.keys().join(", ")
            ));
        }
    }
    let obj: serde_json::Map<String, serde_json::Value> = obj
        .iter()
        .filter(|(_, v)| !v.is_null())
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    let get = |key: &str| obj.get(key);
    let string = |key: &str| -> Result<Option<&str>, String> {
        match get(key) {
            None => Ok(None),
            Some(serde_json::Value::String(s)) => Ok(Some(s)),
            Some(v) => Err(format!(
                "option `{key}` must be a string, got {}",
                type_name(v)
            )),
        }
    };
    let boolean = |key: &str| -> Result<bool, String> {
        match get(key) {
            None => Ok(false),
            Some(serde_json::Value::Bool(b)) => Ok(*b),
            Some(v) => Err(format!(
                "option `{key}` must be a boolean, got {}",
                type_name(v)
            )),
        }
    };

    let rules: RulesConfig = match get("rules") {
        None => RulesConfig::default(),
        Some(v) => serde_json::from_value(v.clone()).map_err(|e| format!("Invalid rules: {e}"))?,
    };

    Ok(ValidationOptions {
        rules,
        core_spec: string("coreSpec")?
            .map(parse_core_spec_target)
            .transpose()?
            .flatten(),
        cpl_spec: string("cplSpec")?
            .map(parse_cpl_spec_target)
            .transpose()?
            .flatten(),
        iab_spec: string("iabSpec")?
            .map(parse_iab_spec_target)
            .transpose()?
            .flatten(),
        app_specs: string("app2eSpec")?
            .map(parse_app_spec_targets)
            .transpose()?
            .flatten(),
        aggregate_repeats: boolean("aggregateRepeats")?,
        // In-memory XML has no package files: the disk checks cannot run.
        // The report says the files were not given (`DiskChecksNotRun`) and
        // is not fully validated.
        skip_disk_checks: !scope.disk() || boolean("skipDiskChecks")?,
        xml_only: !scope.disk(),
        skip_hashes: boolean("skipHashes")?,
        dependencies: dependencies(get("with"))?,
        imsc: string("imsc")?
            .map(str::parse::<crate::mxf::ttml_standalone::ImscVersion>)
            .transpose()
            .map_err(|e| format!("option `imsc`: {e}"))?,
        imsc_profile: string("imscProfile")?
            .map(str::parse::<crate::mxf::ttml_standalone::ImscProfile>)
            .transpose()
            .map_err(|e| format!("option `imscProfile`: {e}"))?,
    })
}

/// The `with` option: the packages the validated package depends on, each
/// a package directory (a string) or its XML files (an object of file name
/// to XML text, as `validatePackage` takes them). A package that cannot be read is
/// an error naming it.
fn dependencies(
    value: Option<&serde_json::Value>,
) -> Result<Vec<std::sync::Arc<super::Imferno>>, String> {
    let items = match value {
        None => return Ok(Vec::new()),
        Some(serde_json::Value::Array(items)) => items,
        Some(v) => {
            return Err(format!(
                "option `with` must be an array of package directories or file maps, got {}",
                type_name(v)
            ))
        }
    };
    items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let n = i + 1;
            let files = match item {
                serde_json::Value::String(dir) => super::read_dir(dir).map_err(|e| {
                    format!("option `with`: package {n} ('{dir}') could not be read: {e}")
                })?,
                serde_json::Value::Object(map) => map
                    .iter()
                    .map(|(k, v)| match v {
                        serde_json::Value::String(xml) => Ok((k.clone(), xml.clone())),
                        other => Err(format!(
                            "option `with`: file '{k}' of package {n} must be a string, got {}",
                            type_name(other)
                        )),
                    })
                    .collect::<Result<_, String>>()?,
                other => {
                    return Err(format!(
                        "option `with`: package {n} must be a directory or a file map, got {}",
                        type_name(other)
                    ))
                }
            };
            super::Imferno::parse(files)
                .map(std::sync::Arc::new)
                .map_err(|e| format!("option `with`: package {n} could not be parsed: {e}"))
        })
        .collect()
}

fn defaults(scope: OptionScope) -> ValidationOptions {
    ValidationOptions {
        skip_disk_checks: !scope.disk(),
        xml_only: !scope.disk(),
        ..ValidationOptions::default()
    }
}

fn type_name(v: &serde_json::Value) -> &'static str {
    match v {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "a boolean",
        serde_json::Value::Number(_) => "a number",
        serde_json::Value::String(_) => "a string",
        serde_json::Value::Array(_) => "an array",
        serde_json::Value::Object(_) => "an object",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parse(v: serde_json::Value, scope: OptionScope) -> Result<ValidationOptions, String> {
        parse_binding_options(Some(&v), scope)
    }

    #[test]
    fn absent_and_null_give_defaults() {
        assert!(parse_binding_options(None, OptionScope::Path).is_ok());
        let o = parse(
            json!({"coreSpec": null, "skipHashes": null}),
            OptionScope::Path,
        )
        .unwrap();
        assert!(o.core_spec.is_none() && !o.skip_hashes);
    }

    #[test]
    fn non_string_edition_is_an_error() {
        for key in ["coreSpec", "cplSpec", "iabSpec", "app2eSpec"] {
            for bad in [json!(2016), json!(["v2016"]), json!(true)] {
                let err = parse(json!({ key: bad }), OptionScope::InMemory).unwrap_err();
                assert!(err.contains(key), "{err}");
            }
        }
    }

    #[test]
    fn non_bool_flag_is_an_error() {
        for key in ["aggregateRepeats", "skipDiskChecks", "skipHashes"] {
            let err = parse(json!({ key: "yes" }), OptionScope::Path).unwrap_err();
            assert!(err.contains(key), "{err}");
        }
    }

    #[test]
    fn unknown_key_is_an_error() {
        for key in ["core_spec", "appSpec", "verifyHashes"] {
            let err = parse(json!({ key: "v2013" }), OptionScope::Uri).unwrap_err();
            assert!(err.contains(key), "{err}");
        }
    }

    #[test]
    fn disk_keys_only_where_there_is_a_disk() {
        assert!(parse(json!({"skipHashes": true}), OptionScope::InMemory).is_err());
        assert!(parse(json!({"skipDiskChecks": true}), OptionScope::InMemory).is_err());
        assert!(parse(json!({"credentials": {}}), OptionScope::Path).is_err());
        let o = parse(
            json!({"skipHashes": true, "skipDiskChecks": true}),
            OptionScope::Path,
        )
        .unwrap();
        assert!(o.skip_hashes && o.skip_disk_checks);
        assert!(parse(json!({"credentials": null}), OptionScope::Uri).is_ok());
    }

    /// `null` is "not set" for every key, before the scope check: JS
    /// `undefined` in an options object arrives as `null`.
    #[test]
    fn null_is_not_set_for_every_key_in_every_scope() {
        for scope in [OptionScope::InMemory, OptionScope::Path, OptionScope::Uri] {
            let o = parse(
                json!({"skipHashes": null, "skipDiskChecks": null, "credentials": null, "coreSpec": null}),
                scope,
            )
            .unwrap_or_else(|e| panic!("{scope:?}: {e}"));
            assert!(!o.skip_hashes, "{scope:?}");
        }
    }

    /// An unknown key is an error even when `null`: a typo (`skipHash`)
    /// must not pass silently.
    #[test]
    fn null_unknown_key_is_an_error() {
        for scope in [OptionScope::InMemory, OptionScope::Path, OptionScope::Uri] {
            for key in ["skipHash", "core_spec", "verifyHashes"] {
                let err = parse(json!({ key: null }), scope).unwrap_err();
                assert!(err.contains(key), "{scope:?}: {err}");
            }
        }
    }

    /// In-memory XML has no package files: the disk checks are off by
    /// construction, and marked as "files not given" (`xml_only`) so the
    /// `DiskChecksNotRun` notice does not say the caller turned them off.
    #[test]
    fn in_memory_scope_turns_disk_checks_off() {
        for o in [
            parse(json!({}), OptionScope::InMemory).unwrap(),
            parse_binding_options(None, OptionScope::InMemory).unwrap(),
        ] {
            assert!(o.skip_disk_checks && o.xml_only);
        }
        for o in [
            parse(json!({}), OptionScope::Path).unwrap(),
            parse_binding_options(None, OptionScope::Uri).unwrap(),
        ] {
            assert!(!o.skip_disk_checks && !o.xml_only);
        }
        let o = parse(json!({"skipDiskChecks": true}), OptionScope::Path).unwrap();
        assert!(o.skip_disk_checks && !o.xml_only);
    }

    /// One document has no packages it depends on (`with`) and no disk.
    #[test]
    fn document_scope_takes_the_in_memory_keys_but_with() {
        let err = parse(json!({"with": [{}]}), OptionScope::Document).unwrap_err();
        assert!(err.contains("`with`"), "{err}");
        assert!(parse(json!({"skipHashes": true}), OptionScope::Document).is_err());
        let o = parse(
            json!({"coreSpec": "v2016", "aggregateRepeats": true, "with": null}),
            OptionScope::Document,
        )
        .unwrap();
        assert!(o.aggregate_repeats && o.skip_disk_checks && o.xml_only);
        assert!(
            parse_binding_options(None, OptionScope::Document)
                .unwrap()
                .xml_only
        );
    }

    #[test]
    fn options_must_be_an_object() {
        assert!(parse(json!("v2013"), OptionScope::InMemory).is_err());
    }
}
