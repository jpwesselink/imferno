//! The examples of the docs playground, built in the browser.
//!
//! `corpus/recipes/examples.json` (written by `cargo xtask build-case
//! --write-recipes`) lists each example with the outcome the corpus tests
//! assert for it; [`build_example_js`] builds its package from its
//! committed recipe (`corpus/recipes/**/<case ID>.toml`, embedded by
//! `build.rs`) with `imferno-builder`, in memory, byte for byte as
//! `cargo xtask build-case` writes it. Validation is left to
//! `imferno-wasm`.

use wasm_bindgen::prelude::*;

/// `corpus/recipes/examples.json`.
const EXAMPLES: &str = include_str!("../../../corpus/recipes/examples.json");

include!(concat!(env!("OUT_DIR"), "/recipes.rs"));

fn examples() -> Result<Vec<serde_json::Value>, JsValue> {
    let index: serde_json::Value = serde_json::from_str(EXAMPLES)
        .map_err(|e| JsValue::from_str(&format!("examples index: {e}")))?;
    Ok(index["examples"].as_array().cloned().unwrap_or_default())
}

/// The example packages: `{ id, title, kind, standard, description?,
/// base?, expected }` each,
/// where `kind` is `"preset"` (a valid package, `expected` null) or
/// `"mutation"` (one fault: `expected` is `{ code, severity, also? }`, the
/// finding the package adds to the example `base` it changes one thing of,
/// and the codes that come with it by necessity).
#[wasm_bindgen(js_name = "listExamples")]
pub fn list_examples_js() -> Result<JsValue, JsValue> {
    let text =
        serde_json::to_string(&examples()?).map_err(|e| JsValue::from_str(&e.to_string()))?;
    js_sys::JSON::parse(&text)
}

/// Build the package of example `caseId` in memory: an array of
/// `{ name, data }`, `data` a `Uint8Array`: the MXF Track Files, CPLs,
/// Packing List, `ASSETMAP.xml` and `VOLINDEX.xml`.
#[wasm_bindgen(js_name = "buildExample")]
pub fn build_example_js(
    #[wasm_bindgen(js_name = "caseId")] case_id: &str,
) -> Result<js_sys::Array, JsValue> {
    if !examples()?.iter().any(|e| e["id"] == case_id) {
        return Err(JsValue::from_str(&format!("no example {case_id}")));
    }
    let (_, recipe) = RECIPES
        .iter()
        .find(|(id, _)| *id == case_id)
        .ok_or_else(|| JsValue::from_str(&format!("example {case_id}: no recipe")))?;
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The recipes `build.rs` embeds are exactly the examples of the index.
    #[test]
    fn embedded_recipes_are_the_examples() {
        let index: serde_json::Value = serde_json::from_str(EXAMPLES).unwrap();
        let mut examples: Vec<&str> = index["examples"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].as_str().unwrap())
            .collect();
        let mut recipes: Vec<&str> = RECIPES.iter().map(|(id, _)| *id).collect();
        examples.sort_unstable();
        recipes.sort_unstable();
        assert_eq!(recipes, examples);
    }
}
