//! The examples of the docs playground, built in the browser.
//!
//! `corpus/recipes/examples.json` (written by `cargo xtask build-case
//! --write-recipes`) lists each example with its recipe and the outcome the
//! corpus tests assert for it; [`build_example_js`] builds its package with
//! `imferno-builder`, in memory, byte for byte as `cargo xtask build-case`
//! writes it. Validation is left to `imferno-wasm`.

use wasm_bindgen::prelude::*;

/// `corpus/recipes/examples.json`.
const EXAMPLES: &str = include_str!("../../../corpus/recipes/examples.json");

fn examples() -> Result<Vec<serde_json::Value>, JsValue> {
    let index: serde_json::Value = serde_json::from_str(EXAMPLES)
        .map_err(|e| JsValue::from_str(&format!("examples index: {e}")))?;
    Ok(index["examples"].as_array().cloned().unwrap_or_default())
}

/// The example packages: `{ id, title, kind, standard, expected }` each,
/// where `kind` is `"preset"` (a valid package, `expected` null) or
/// `"mutation"` (one fault: `expected` is `{ code, severity }`, the finding
/// the package gives).
#[wasm_bindgen(js_name = "listExamples")]
pub fn list_examples_js() -> Result<JsValue, JsValue> {
    let list: Vec<serde_json::Value> = examples()?
        .into_iter()
        .map(|mut e| {
            if let Some(o) = e.as_object_mut() {
                o.remove("recipe");
            }
            e
        })
        .collect();
    let text = serde_json::to_string(&list).map_err(|e| JsValue::from_str(&e.to_string()))?;
    js_sys::JSON::parse(&text)
}

/// Build the package of example `caseId` in memory: an array of
/// `{ name, data }`, `data` a `Uint8Array`: the MXF Track Files, CPLs,
/// Packing List, `ASSETMAP.xml` and `VOLINDEX.xml`.
#[wasm_bindgen(js_name = "buildExample")]
pub fn build_example_js(
    #[wasm_bindgen(js_name = "caseId")] case_id: &str,
) -> Result<js_sys::Array, JsValue> {
    let entry = examples()?
        .into_iter()
        .find(|e| e["id"] == case_id)
        .ok_or_else(|| JsValue::from_str(&format!("no example {case_id}")))?;
    let recipe = entry["recipe"].as_str().unwrap_or_default();
    let (id, files) = imferno_builder::build_case_in_memory(recipe)
        .map_err(|e| JsValue::from_str(&format!("example {case_id}: {e}")))?;
    if id != case_id {
        return Err(JsValue::from_str(&format!(
            "example {case_id}: the recipe now gives case {id}"
        )));
    }
    let out = js_sys::Array::new();
    for (name, bytes) in files {
        let file = js_sys::Object::new();
        js_sys::Reflect::set(&file, &"name".into(), &name.into())?;
        let data = js_sys::Uint8Array::from(bytes.as_slice());
        js_sys::Reflect::set(&file, &"data".into(), &data.into())?;
        out.push(&file);
    }
    Ok(out)
}
