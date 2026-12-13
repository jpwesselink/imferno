// Contract test: every value the native module returns must conform to the
// TypeScript type its published declaration (index.d.ts) promises — for valid
// and invalid IMF alike.
//
// The JSON Schema used here is derived from the published .d.ts files
// themselves (ts-json-schema-generator), not from the Rust side, so a drift
// between what we declare and what we serialise fails here. Object types are
// closed (`additionalProperties: false`): an undeclared field is a failure too.
// The schemas are generated for the named types (ValidationResult, Imferno,
// ...); types.test-d.ts — type-checked below — pins each exported function's
// signature to exactly those names, so together they cover the signatures.
//
// Requires a built module: `npm run build` (napi build) first.
import { describe, it, expect, beforeAll } from "vitest";
import { createRequire } from "node:module";
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync, existsSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { createGenerator } from "ts-json-schema-generator";
import Ajv from "ajv";
import ts from "typescript";
import { inspectDeclarations } from "../../../scripts/dts-contract.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const pkgDir = resolve(here, "..");
const repoRoot = resolve(pkgDir, "../..");
const testData = join(repoRoot, "test-data");
const require = createRequire(import.meta.url);

// Load through the package entry point (falls back to ./imferno-node.node).
const api = require(pkgDir);

/** Every directory under test-data/ that holds an ASSETMAP (valid and invalid IMPs). */
function findPackages(dir) {
  const out = [];
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, e.name);
    if (e.isDirectory()) out.push(...findPackages(p));
    else if (/^assetmap/i.test(e.name) && !out.includes(dir)) out.push(dir);
  }
  return out;
}

function readXmlFiles(dir) {
  const files = {};
  for (const f of readdirSync(dir)) {
    if (f.toLowerCase().endsWith(".xml")) files[f] = readFileSync(join(dir, f), "utf-8");
  }
  return files;
}

const packages = findPackages(testData).sort();

let ajv;
const validators = {};
function check(typeName, value, label) {
  const v = validators[typeName];
  if (!v(value)) {
    const errs = v.errors
      .slice(0, 10)
      .map((e) => `  ${e.instancePath || "/"} ${e.message} ${JSON.stringify(e.params)}`)
      .join("\n");
    throw new Error(`${label}: output violates declared type ${typeName}\n${errs}`);
  }
}

beforeAll(() => {
  const generator = createGenerator({
    path: join(pkgDir, "{index,types}.d.ts"),
    tsconfig: join(here, "tsconfig.json"),
    type: "*",
    expose: "export",
    additionalProperties: false,
    skipTypeCheck: true,
    topRef: true,
  });
  const schema = generator.createSchema("*");
  ajv = new Ajv({ strict: false, allErrors: true });
  ajv.addSchema(schema, "api");
  for (const t of ["ValidationResult", "Imferno", "RuleInfo", "ValidateOptions", "UriValidateOptions", "DocumentValidateOptions"]) {
    validators[t] = ajv.getSchema(`api#/definitions/${t}`);
    if (!validators[t]) throw new Error(`type ${t} not found in index.d.ts`);
  }
  validators["RuleInfo[]"] = ajv.compile({ type: "array", items: { $ref: "api#/definitions/RuleInfo" } });
}, 120_000);

describe("declarations", () => {
  it("type-check (tsc, strict) including the type-level contract", () => {
    const tsc = require.resolve("typescript/bin/tsc");
    execFileSync(process.execPath, [tsc, "-p", join(here, "tsconfig.json")], { stdio: "pipe" });
  }, 120_000);

  it("reach no `any` from any export (functions, properties, nested types)", () => {
    const { anyPaths } = inspectDeclarations(ts, join(pkgDir, "index.d.ts"));
    expect(anyPaths).toEqual([]);
  });

  it("declare exactly the values the module exports", () => {
    const { valueExports } = inspectDeclarations(ts, join(pkgDir, "index.d.ts"));
    expect(valueExports).toEqual(Object.keys(api).sort());
  });

});

describe("hand-written option types match what the shared option parser accepts", () => {
  const declaredKeys = (t) => Object.keys(ajv.getSchema(`api#/definitions/${t}`).schema.properties).sort();
  // Both bindings parse options with imferno-core's binding_options.rs; its
  // COMMON / DISK lists (plus `credentials` for URIs) are the accepted keys.
  const parserSrc = readFileSync(join(repoRoot, "crates/imferno-core/src/package/binding_options.rs"), "utf-8");
  const list = (name) => {
    const m = parserSrc.match(new RegExp(`const ${name}: &\\[&str\\] = &\\[([^\\]]*)\\]`));
    if (!m) throw new Error(`${name} not found in binding_options.rs`);
    return [...m[1].matchAll(/"([A-Za-z0-9]+)"/g)].map((x) => x[1]);
  };

  it("NAPI: UriValidateOptions declares exactly the keys a URI entry point accepts", () => {
    expect(declaredKeys("UriValidateOptions")).toEqual([...list("COMMON"), ...list("DISK"), "credentials"].sort());
  });

  it("NAPI/WASM: ValidateOptions declares exactly the keys an in-memory entry point accepts", () => {
    expect(declaredKeys("ValidateOptions")).toEqual([...list("COMMON")].sort());
  });

  it("NAPI: DocumentValidateOptions declares exactly the keys a document entry point accepts", () => {
    expect(declaredKeys("DocumentValidateOptions")).toEqual([...list("COMMON").filter((k) => k !== "with"), ...list("TIMED_TEXT")].sort());
  });

  const literals = (t, prop) => {
    const s = ajv.getSchema(`api#/definitions/${t}`).schema.properties[prop];
    const target = s.$ref ? ajv.getSchema(`api${s.$ref}`).schema : s;
    return target.enum;
  };
  const meridian = join(testData, "MERIDIAN_161006");

  it("every declared coreSpec / cplSpec / app2eSpec literal is accepted by the engine", () => {
    const core = literals("ValidateOptions", "coreSpec");
    const cpl = literals("ValidateOptions", "cplSpec");
    expect(cpl).toContain("auto");
    for (const cplSpec of cpl) expect(() => api.validatePackage({ path: meridian }, { skipDiskChecks: true, cplSpec }), cplSpec).not.toThrow();
    expect(() => api.validatePackage({ path: meridian }, { skipDiskChecks: true, cplSpec: "v2019" })).toThrow(/cplSpec/);
    const iab = literals("ValidateOptions", "iabSpec");
    expect(iab).toContain("auto");
    for (const iabSpec of iab) expect(() => api.validatePackage({ path: meridian }, { skipDiskChecks: true, iabSpec }), iabSpec).not.toThrow();
    expect(() => api.validatePackage({ path: meridian }, { skipDiskChecks: true, iabSpec: "v2020" })).toThrow(/iabSpec/);
    const app = literals("ValidateOptions", "app2eSpec");
    expect(core).toContain("auto");
    expect(app).toContain("none");
    for (const coreSpec of core) expect(() => api.validatePackage({ path: meridian }, { skipDiskChecks: true, coreSpec }), coreSpec).not.toThrow();
    for (const app2eSpec of app) expect(() => api.validatePackage({ path: meridian }, { skipDiskChecks: true, app2eSpec }), app2eSpec).not.toThrow();
    expect(() => api.validatePackage({ path: meridian }, { skipDiskChecks: true, coreSpec: "v2019" })).toThrow(/coreSpec/);
    expect(() => api.validatePackage({ path: meridian }, { skipDiskChecks: true, app2eSpec: "v2021" })).toThrow(/app2eSpec/);
  });

  it("every declared rule severity is accepted by the engine", () => {
    const rulesSchema = ajv.getSchema("api#/definitions/RulesConfig").schema;
    const ap = rulesSchema.additionalProperties;
    const ref = ap.$ref ?? ap.anyOf.find((s) => s.$ref).$ref;
    const sev = ajv.getSchema(`api${ref}`).schema.enum;
    expect(sev.length).toBeGreaterThan(0);
    for (const s of sev) expect(() => api.validatePackage({ path: meridian }, { skipDiskChecks: true, rules: { SegmentDuration: s } }), s).not.toThrow();
    expect(() => api.validatePackage({ path: meridian }, { skipDiskChecks: true, rules: { SegmentDuration: "fatal" } })).toThrow(/rules/);
  });
});

describe("report timestamp", () => {
  // RFC 3339 UTC, `+00:00` offset (never `Z`), fraction absent or 3/6/9
  // digits: the shape chrono's to_rfc3339() produced, kept after jiff.
  it("is RFC 3339 UTC in the pinned shape", () => {
    const r = api.validatePackage({ path: join(testData, "MERIDIAN_161006") });
    expect(r.validation.timestamp).toMatch(
      /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{3}|\.\d{6}|\.\d{9})?\+00:00$/,
    );
  });
});

describe("runtime outputs conform to their declared types", () => {
  it("finds the test-data packages", () => {
    expect(packages.length).toBeGreaterThan(20);
  });

  // Each of these validates (and hashes) a whole package several times:
  // over a second in a debug build, so the default 5 s timeout flakes on a
  // slow runner.
  const heavy = { timeout: 30_000 };

  describe.each(packages.map((p) => [p.slice(testData.length + 1), p]))("%s", (_name, dir) => {
    it("validatePackage({ path } / { uri } / files) → ValidationResult", heavy, () => {
      check("ValidationResult", api.validatePackage({ path: dir }), "validatePackage({ path })");
      check(
        "ValidationResult",
        api.validatePackage({ path: dir }, { aggregateRepeats: true, skipDiskChecks: true }),
        "validatePackage({ path }, opts)",
      );
      check("ValidationResult", api.validatePackage({ uri: pathToFileURL(dir).href }), "validatePackage({ uri })");
      const inMemory = api.validatePackage(readXmlFiles(dir));
      check("ValidationResult", inMemory, "validatePackage(files)");
      // formatReport accepts what validate* returns.
      expect(api.formatReport(inMemory)).toMatch(/CPL|ASSETMAP|error|ok/);
    });

    it("validateDocument → ValidationResult for each XML document", heavy, () => {
      for (const [name, xml] of Object.entries(readXmlFiles(dir))) {
        const r = api.validateDocument({ path: join(dir, name) });
        check("ValidationResult", r, `validateDocument(${name})`);
        check("ValidationResult", api.validateDocument(xml), `validateDocument(text of ${name})`);
        expect(r.validation.isFullyValidated, name).toBe(false);
        expect(typeof api.formatReport(r)).toBe("string");
      }
    });

    it("parsePackage* → Imferno (when they don't throw)", heavy, () => {
      let parsed;
      try {
        parsed = api.parsePackageFromPath(dir);
      } catch (e) {
        expect(e).toBeInstanceOf(Error);
      }
      if (parsed !== undefined) {
        check("Imferno", parsed, "parsePackageFromPath");
        check("Imferno", api.parsePackage(readXmlFiles(dir)), "parsePackage");
      }
    });
  });

  it("degenerate inputs (no files, garbage XML) still return a ValidationResult", () => {
    check("ValidationResult", api.validatePackage({}), "validatePackage({})");
    check("ValidationResult", api.validatePackage({ "ASSETMAP.xml": "<not-xml" }), "validatePackage(garbage)");
    check(
      "ValidationResult",
      api.validatePackage({ "ASSETMAP.xml": "<AssetMap/>", "CPL.xml": "<x/>" }),
      "validatePackage(empty AssetMap)",
    );
    check("ValidationResult", api.validateDocument("<not-xml"), "validateDocument(garbage)");
    check("ValidationResult", api.validateCpl("<AssetMap/>"), "validateCpl(an Asset Map)");
  });

  it("suppressed findings (rules: off) keep the declared shape", () => {
    const dir = join(testData, "MERIDIAN_161006");
    const all = api.validatePackage({ path: dir }).validation;
    const first = [...all.critical, ...all.errors, ...all.warnings, ...all.info][0];
    expect(first, "fixture should produce at least one finding").toBeDefined();
    const r = api.validatePackage({ path: dir }, { rules: { [first.code]: "off" } });
    check("ValidationResult", r, "validatePackage({ path }, rules off)");
    expect(r.validation.suppressed?.length ?? 0).toBeGreaterThan(0);
  });

  it("the SCM fixture exercises the SidecarCompositionMap shape", () => {
    const r = api.validatePackage({ path: join(testData, "SCM/SidecarIMP") });
    check("ValidationResult", r, "validatePackage({ path }) of the SCM fixture");
    const scms = Object.values(r.package.sidecarCompositionMaps);
    expect(scms).toHaveLength(1);
    expect(scms[0].sidecarAssets[0].cplIds).toHaveLength(1);
  });

  it("the S-ADM fixture exercises the ExtensionSequence shape", () => {
    const r = api.validatePackage({ path: join(testData, "SADM/ST2067-203_audio_track_file__compliant") });
    check("ValidationResult", r, "validatePackage({ path }) of the S-ADM fixture");
    const [cpl] = Object.values(r.package.compositionPlaylists);
    const ext = cpl.segmentList.segments[0].sequenceList.extensionSequences;
    expect(ext).toHaveLength(1);
    expect(ext[0].name).toBe("MGASADMSignalSequence");
    expect(ext[0].namespace).toBe("http://www.smpte-ra.org/ns/2067-203/2022");
    expect(ext[0].resourceList.resources[0].sourceEncoding).toBe("27487f12-11ac-48a6-b415-8a4322456bc6");
    expect(r.validation.errors.map((i) => i.code)).not.toContain(
      "ST2067-3:2020:6.1.10.1/DanglingEssenceDescriptor",
    );
    // The S-ADM content is not validated: compliant for what was checked,
    // but not fully validated.
    expect(r.validation.warnings.map((i) => i.code)).toContain(
      "IMFERNO:Cpl/ExtensionSequenceNotValidated",
    );
    // No error but the missing MXF where the fixtures are not fetched (the
    // NAPI CI job): with them the package is compliant.
    expect(
      r.validation.errors
        .map((i) => i.code)
        .filter((c) => c !== "ST2067-2:2020:7.2/FileNotFound"),
    ).toEqual([]);
    expect(r.validation.critical).toEqual([]);
    expect(r.validation.isFullyValidated).toBe(false);
  });

  it("listRules → RuleInfo[]", () => {
    const rules = api.listRules();
    expect(rules.length).toBeGreaterThan(100);
    check("RuleInfo[]", rules, "listRules");
  });

  it("getVersion → string", () => {
    expect(typeof api.getVersion()).toBe("string");
  });

  it("codes is exported from the main entry", () => {
    expect(api.codes.ST2067_2.FileNotFound).toBe("ST2067-2/FileNotFound");
  });

  it("rule ids from codes are rules keys and appear in listRules", () => {
    const ids = new Set(api.listRules().map((r) => r.id));
    for (const group of Object.values(api.codes)) {
      for (const id of Object.values(group)) expect(ids.has(id)).toBe(true);
    }
  });

  it("unknown rules keys come back as ruleWarnings", () => {
    const r = api.validatePackage({ path: join(testData, "MERIDIAN_161006") }, {
      rules: { BogusKey: "off", "ST2067-3/SegmentDuration": "warn" },
    });
    check("ValidationResult", r, "validatePackage({ path }, rule warnings)");
    expect(r.ruleWarnings).toEqual([{ key: "BogusKey", reason: { kind: "matches_nothing" } }]);
  });

  it("coreSpec pins the ST 2067-3 edition it cites unless cplSpec pins it", () => {
    const dir = join(testData, "MERIDIAN_161006");
    const findings = (r) =>
      ["critical", "errors", "warnings", "info"].flatMap((k) => r.validation[k] ?? []);
    const pinned = findings(api.validatePackage({ path: dir }, { coreSpec: "v2016", skipDiskChecks: true }));
    expect(pinned.some((i) => i.rule === "IMFERNO/EditionConflict")).toBe(false);
    const cpl = pinned.filter((i) => i.spec === "ST2067-3");
    expect(cpl.length).toBeGreaterThan(0);
    for (const i of cpl) expect(i.edition, i.code).toBe("2016");
    const both = findings(
      api.validatePackage({ path: dir }, { coreSpec: "v2016", cplSpec: "v2013", skipDiskChecks: true }),
    );
    for (const i of both.filter((i) => i.spec === "ST2067-3")) expect(i.edition, i.code).toBe("2013");
  });

  it("every pinned edition is announced (EditionPinned), naming the option neutrally", () => {
    const dir = join(testData, "MERIDIAN_161006");
    const pinned = (opts) =>
      ["critical", "errors", "warnings", "info"]
        .flatMap((k) => api.validatePackage({ path: dir }, { skipDiskChecks: true, ...opts }).validation[k] ?? [])
        .filter((i) => i.rule === "IMFERNO/EditionPinned");
    expect(pinned({})).toHaveLength(0);
    const notices = pinned({ coreSpec: "v2016" });
    expect(notices).toHaveLength(3);
    for (const n of notices) {
      expect(n.severity).toBe("Info");
      expect(n.message).toContain("coreSpec / --core-spec");
    }
    expect(notices.some((n) => n.message.startsWith("ST 2067-3:2016 applied"))).toBe(true);
  });

  it("toSarif → a SARIF 2.1.0 log of the findings", () => {
    const r = api.validatePackage({ path: join(testData, "MERIDIAN_161006") });
    const log = api.toSarif(r);
    expect(log.version).toBe("2.1.0");
    const results = log.runs[0].results;
    const findings = ["critical", "errors", "warnings", "info", "suppressed"]
      .reduce((n, k) => n + (r.validation[k]?.length ?? 0), 0);
    expect(results.length).toBe(findings);
    for (const res of results) expect(res.ruleId).toMatch(/^[A-Z0-9-]+\/[A-Za-z0-9]+$/);
    // With the package, artifact URIs are relative to its root.
    expect(log.runs[0].originalUriBaseIds.PKGROOT.uri).toMatch(/^file:\/\/\/.*\/$/);
    // The bare report works too (root unknown).
    expect(api.toSarif(r.validation).runs[0].results.length).toBe(findings);
  });
});

describe("the guard itself", () => {
  it("rejects a value with an undeclared field or a wrong-typed field", () => {
    const r = api.validatePackage({});
    expect(validators.ValidationResult({ ...r, extra: 1 })).toBe(false);
    expect(validators.ValidationResult({ ...r, validation: { ...r.validation, isCompliant: "yes" } })).toBe(false);
  });

  it("test data is present", () => {
    expect(existsSync(testData)).toBe(true);
  });
});
