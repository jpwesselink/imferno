// Converts the combined JSON Schema printed by imferno-core's
// `bindings_schema` example into a package's `types.d.ts`. Invoked by
// `cargo xtask generate-types-ts` (once for @imferno/node, once for
// @imferno/wasm) — do not run by hand.
//
// usage: node schema-to-dts.mjs <combined-schema.json> <out.d.ts> [napi|wasm]
import { readFileSync, writeFileSync } from "node:fs";
import { compile } from "json-schema-to-typescript";

const [schemaPath, out, target = "napi"] = process.argv.slice(2);
if (!schemaPath || !out) {
  console.error("usage: schema-to-dts.mjs <schema.json> <out.d.ts>");
  process.exit(1);
}

const schema = JSON.parse(readFileSync(schemaPath, "utf-8"));

// Normalise schemars output so every Rust type maps to exactly one named
// TypeScript declaration:
// - give each definition a `title` (json-schema-to-typescript names types by
//   title, so references resolve to the definition instead of being inlined);
// - reduce `$ref` nodes to a bare `$ref` (schemars attaches the field's doc
//   comment as a sibling `description`, which draft-07 ignores but which makes
//   json-schema-to-typescript emit a duplicate `Foo1` type per field), and
//   collapse `{ allOf: [{ $ref }], description }` wrappers the same way.
for (const [name, def] of Object.entries(schema.definitions ?? {})) {
  if (typeof def === "object" && def !== null && !def.title) def.title = name;
}
function collapseRefWrappers(node) {
  if (Array.isArray(node)) return node.map(collapseRefWrappers);
  if (typeof node !== "object" || node === null) return node;
  const keys = Object.keys(node);
  if (typeof node.$ref === "string") return { $ref: node.$ref };
  if (
    Array.isArray(node.allOf) &&
    node.allOf.length === 1 &&
    node.allOf[0].$ref &&
    keys.every((k) => k === "allOf" || k === "description" || k === "default")
  ) {
    return { $ref: node.allOf[0].$ref };
  }
  const out = {};
  for (const k of keys) out[k] = collapseRefWrappers(node[k]);
  return out;
}
// The CPL model's lists, plural (as `JS_NAMES` in js_keys.rs).
const JS_NAMES = {
  Locale: "locales",
  Language: "languages",
  Region: "regions",
  ContentMaturityRating: "contentMaturityRatings",
  EssenceDescriptor: "essenceDescriptors",
  WAVEPCMDescriptor: "wavePCMDescriptor",
  ContentVersion: "contentVersions",
  Segment: "segments",
  MarkerSequence: "markerSequences",
  MainImageSequence: "mainImageSequences",
  MainAudioSequence: "mainAudioSequences",
  SubtitlesSequence: "subtitlesSequences",
  HearingImpairedCaptionsSequence: "hearingImpairedCaptionsSequences",
  VisuallyImpairedTextSequence: "visuallyImpairedTextSequences",
  CommentarySequence: "commentarySequences",
  KaraokeSequence: "karaokeSequences",
  ForcedNarrativeSequence: "forcedNarrativeSequences",
  IABSequence: "iabSequences",
  ISXDSequence: "isxdSequences",
  ExtensionSequence: "extensionSequences",
  Resource: "resources",
  Marker: "markers",
};
// Every snake_case field name of the schema (for the doc comments below).
const fieldNames = new Set();
(function collect(node) {
  if (Array.isArray(node)) return node.forEach(collect);
  if (typeof node !== "object" || node === null) return;
  for (const [k, v] of Object.entries(node)) {
    if (k === "properties" && typeof v === "object") {
      for (const name of Object.keys(v)) if (name.includes("_")) fieldNames.add(name);
    }
    collect(v);
  }
})(schema);
const normalised = cleanDocs(collapseRefWrappers(schema));

// JS field names: the bindings serialise every struct field under its
// camelCase name (imferno-core's `js_keys::js_key`; keep the two in step).
// Map keys (rule codes, file names) and enum variant names are data and keep
// their spelling; schemars writes an externally tagged variant as a
// one-property object (`{ Unknown: string }`) in a `oneOf`/`anyOf`.
function jsKey(name) {
  if (Object.hasOwn(JS_NAMES, name)) return JS_NAMES[name];
  if (name.startsWith("_")) return name;
  const [first, ...rest] = name.split("_");
  return lowerLeadingCapitals(first) + rest.map((p) => p.charAt(0).toUpperCase() + p.slice(1)).join("");
}
function lowerLeadingCapitals(word) {
  const run = word.match(/^[A-Z]*/)[0].length;
  if (run === 0) return word;
  const lower = run === 1 ? 1 : /[a-z]/.test(word.charAt(run)) ? run - 1 : run;
  return word.slice(0, lower).toLowerCase() + word.slice(lower);
}
function isVariantObject(node) {
  const keys = Object.keys(node.properties ?? {});
  return keys.length === 1 && node.additionalProperties === false && /^[A-Z]/.test(keys[0]);
}
function renameFields(node, variant = false) {
  if (Array.isArray(node)) return node.map((n) => renameFields(n));
  if (typeof node !== "object" || node === null) return node;
  const out = {};
  for (const [k, v] of Object.entries(node)) {
    if (k === "properties" && !variant) {
      out[k] = Object.fromEntries(Object.entries(v).map(([p, s]) => [jsKey(p), renameFields(s)]));
    } else if (k === "required" && !variant && Array.isArray(v)) {
      out[k] = v.map(jsKey);
    } else if ((k === "oneOf" || k === "anyOf") && Array.isArray(v)) {
      out[k] = v.map((m) => {
        if (typeof m !== "object" || m === null || !isVariantObject(m)) return renameFields(m);
        const r = renameFields(m, true);
        r.properties = Object.fromEntries(Object.entries(m.properties).map(([p, s]) => [p, renameFields(s)]));
        return r;
      });
    } else {
      out[k] = renameFields(v);
    }
  }
  return out;
}
// The root container's properties are type names, not fields.
const rootProperties = normalised.properties;
const renamed = renameFields({ ...normalised, properties: {} });
renamed.properties = Object.fromEntries(
  Object.entries(rootProperties).map(([name, s]) => [name, renameFields(s)]),
);
renamed.required = normalised.required;

// Rustdoc → JSDoc: drop fenced (Rust) code examples, which schemars flattens
// onto one line and json-schema-to-typescript mangles (`*/` → `* /`), and
// unwrap intra-doc links ([`Foo`](crate::x) / [`Foo`] → `Foo`).
function cleanDocText(text) {
  return text
    .replace(/```[\s\S]*?```/g, "")
    // Labels whose code example was just removed ("Before:"), then headings
    // left with an empty section.
    .replace(/^[A-Za-z ]+:[ \t]*$/gm, "")
    .replace(/^#+ .*\n(?=\s*(?:#|(?![\s\S])))/gm, "")
    .replace(/\[(`[^`\]]+`)\]\([^)]*\)/g, "$1")
    .replace(/\[(`[^`\]]+`)\]/g, "$1")
    // A field name as a code span gets its JS spelling, as the values do.
    .replace(/`([a-z][a-z0-9]*(?:_[a-z0-9]+)+)`/g, (span, name) =>
      fieldNames.has(name) ? `\`${jsKey(name)}\`` : span,
    )
    .replace(/[ \t]+\n/g, "\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}
function cleanDocs(node) {
  if (Array.isArray(node)) return node.map(cleanDocs);
  if (typeof node !== "object" || node === null) return node;
  const out = {};
  for (const [k, v] of Object.entries(node)) {
    out[k] = (k === "description" || k === "deprecated") && typeof v === "string" ? cleanDocText(v) : cleanDocs(v);
  }
  return out;
}

const banner = `/**
 * TypeScript declarations for the values imferno passes across the JS boundary.
 *
 * Auto-generated by \`cargo xtask generate-types-ts\` from the Rust types'
 * JSON Schema (schemars) — do not edit. Field names are camelCase, as the
 * bindings serialise them; rule codes, map keys and enum values keep their
 * spelling. @imferno/node and @imferno/wasm each ship their own copy.
 */`;

let dts = await compile(renamed, "ImfernoTypes", {
  bannerComment: banner,
  // Rust structs are closed: never emit `[k: string]: unknown` catch-alls.
  additionalProperties: false,
  // Emit every definition, even ones only reachable through the container.
  unreachableDefinitions: true,
  strictIndexSignatures: true,
  format: true,
  style: { singleQuote: false, semi: true, printWidth: 100 },
});

// The container interface exists only to give every root type a reference
// path; it is not a runtime value, so drop it from the public surface.
dts = dts.replace(/\/\*\*\n \* Container for every type[\s\S]*?\nexport interface ImfernoTypes \{[\s\S]*?\n\}\n/, "");
if (dts.includes("interface ImfernoTypes")) {
  throw new Error("failed to strip ImfernoTypes container from generated output");
}
// Drop json-schema-to-typescript's provenance boilerplate from doc comments.
dts = dts
  .replace(/\n \*\n \* This interface was referenced by `ImfernoTypes`'s JSON-Schema\n \* via the `definition` "[^"]+"\./g, "")
  .replace(/\/\*\*\n \* This interface was referenced by `ImfernoTypes`'s JSON-Schema\n \* via the `definition` "[^"]+"\.\n \*\/\n/g, "");
if (dts.includes("This interface was referenced by")) {
  throw new Error("failed to strip json-schema-to-typescript provenance comments");
}

// Input option types. The bindings parse options from a loose JS object
// (`crates/imferno-{napi,wasm}/src/lib.rs::parse_options`), so there is no Rust
// type to derive these from. They are guarded by the NAPI contract test
// (crates/imferno-napi/test/contract.test.mjs), which checks the declared keys
// against the keys each `parse_options` reads, and every declared spec literal
// and rule severity against the engine.
dts += `
/**
 * Core constraints (ST 2067-2) edition to validate against. \`"auto"\` detects
 * it from the package and CPLs. A pinned edition also pins the editions it
 * cites (ST 2067-3, ST 2067-201 for IAB, ST 377-1/377-4 for MXF), over the
 * documents' namespaces, unless \`cplSpec\` / \`iabSpec\` pin those separately.
 */
export type CoreSpec = "auto" | "v2013" | "v2016" | "v2020";

/**
 * Composition Playlist (ST 2067-3) edition to validate against; wins over the
 * edition \`coreSpec\` implies. ST 2067-3:2016 and :2020 share one namespace;
 * \`"auto"\` applies the newest unless the CPL uses something only one edition
 * defines, and reports the choice.
 */
export type CplSpec = "auto" | "v2013" | "v2016" | "v2020";

/**
 * IAB plug-in (ST 2067-201) edition to validate against; wins over the edition
 * \`coreSpec\` implies. Every edition shares one namespace; \`"auto"\` applies
 * the newest and reports the choice.
 */
export type IabSpec = "auto" | "v2019" | "v2021" | "v2026";

/**
 * App #2E (ST 2067-21) edition to validate against. \`"auto"\` uses the CPL's
 * ApplicationIdentification; \`"none"\` skips application-profile validation.
 */
export type App2eSpec = "auto" | "none" | "v2014" | "v2016" | "v2020" | "v2023" | "v2026";

/** Options accepted by every validating entry point. */
export interface ValidateOptions {
  /** Core constraints edition. Default: \`"auto"\`. */
  coreSpec?: CoreSpec;
  /** Composition Playlist (ST 2067-3) edition. Default: \`"auto"\`. */
  cplSpec?: CplSpec;
  /** IAB plug-in (ST 2067-201) edition. Default: \`"auto"\`. */
  iabSpec?: IabSpec;
  /** App #2E edition. Default: \`"auto"\`. */
  app2eSpec?: App2eSpec;
  /** ESLint-style per-rule severity overrides, keyed by code, rule suffix, glob or \`source:<kind>\`. */
  rules?: RulesConfig;
  /** Collapse repeated identical findings into one issue with \`additionalInstances\`. Default: \`false\`. */
  aggregateRepeats?: boolean;
  /**
   * Packages this one depends on, such as the original package of a
   * supplemental package: ${target === "wasm" ? "each its XML files, as \`validatePackage\` takes them" : "each a package directory or its XML files, as \`validatePackage\` takes them"}.
   * CPL track files are looked up in this package first, then in each of
   * these in order: the first package whose Packing List lists the track
   * file is used. Findings about those packages themselves are not
   * reported. Default: none.
   */
  with?: ${target === "wasm" ? "Array<Record<string, string>>" : "Array<string | Record<string, string>>"};
}

/** The IMSC version and profile of a timed text document validated on its own (\`validateTimedText\`, \`validateDocument\`). */
export interface TimedTextOptions {
  /** The IMSC version to check it against. Default: the one its profile signalling names; when it names none, only its well-formedness is checked. */
  imsc?: "1.0" | "1.1";
  /** The IMSC profile to check it against. Default: the one its profile signalling names; when it names none, the checks that depend on it do not run. */
  imscProfile?: "text" | "image";
}
`;

writeFileSync(out, dts);
console.error(`  wrote ${out}`);
