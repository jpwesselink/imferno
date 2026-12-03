// The JS API uses camelCase field names: no snake_case or PascalCase key
// anywhere in what the module returns. Map keys (file names, rule codes,
// UUIDs) are data and keep their spelling, but none of them is a snake_case
// or PascalCase identifier; the PascalCase keys that do occur are the enum
// variant names in PASCAL_ALLOWED.
//
// Requires a built module: `npm run build` (napi build) first.
import { describe, it, expect } from "vitest";
import { createRequire } from "node:module";
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const pkgDir = resolve(here, "..");
const testData = resolve(pkgDir, "../../test-data");
const api = createRequire(import.meta.url)(pkgDir);

const SNAKE = /^[a-z][a-z0-9]*(_[a-z0-9]+)+$/;
const PASCAL = /^[A-Z][a-z][A-Za-z0-9]*$/;
// Enum variant names that serde writes as an object key ({ Variant: payload }).
const PASCAL_ALLOWED = new Set(["Other", "Unknown"]);

/** Every snake_case or PascalCase field name in `value`, with its path. */
function badKeys(value, path = "", out = []) {
  if (Array.isArray(value)) value.forEach((v, i) => badKeys(v, `${path}[${i}]`, out));
  else if (value && typeof value === "object") {
    for (const [k, v] of Object.entries(value)) {
      if (SNAKE.test(k) || (PASCAL.test(k) && !PASCAL_ALLOWED.has(k))) out.push(`${path}.${k}`);
      badKeys(v, `${path}.${k}`, out);
    }
  }
  return out;
}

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

const meridian = join(testData, "MERIDIAN_161006");

describe("camelCase keys", () => {
  it.each(findPackages(testData).map((p) => [p.slice(testData.length + 1), p]))(
    "validatePath(%s) has no snake_case or PascalCase key",
    (_, dir) => {
      const result = api.validatePath(dir, { skipHashes: true, aggregateRepeats: true });
      expect(badKeys(result)).toEqual([]);
    },
  );

  it("every entry point returns camelCase keys", () => {
    const xml = readXmlFiles(meridian);
    // An unknown rules key gives a ruleWarnings entry; an override gives a
    // suppressed finding with a context.
    const options = { rules: { BogusKey: "off", "ST2067-2/FileNotFound": "off" } };
    for (const [name, value] of [
      ["validate", api.validate(xml, options)],
      ["validatePath", api.validatePath(meridian, options)],
      ["validateUri", api.validateUri(meridian, options)],
      ["buildReport", api.buildReport(xml, options)],
      ["buildReportFromPath", api.buildReportFromPath(meridian, options)],
      ["parsePackage", api.parsePackage(xml)],
      ["parsePackageFromPath", api.parsePackageFromPath(meridian)],
      ["listRules", api.listRules()],
    ]) {
      expect(badKeys(value), name).toEqual([]);
    }
  });
});

describe("a typical consumer", () => {
  it("validates, reads the verdict and findings, and formats them", async () => {
    const result = await api.validatePathAsync(meridian);
    const { validation } = result;
    expect(typeof validation.isCompliant).toBe("boolean");
    expect(typeof validation.isPlayable).toBe("boolean");
    expect(typeof validation.isFullyValidated).toBe("boolean");
    for (const issue of [...validation.critical, ...validation.errors, ...validation.warnings]) {
      expect(typeof issue.code).toBe("string");
      expect(typeof issue.message).toBe("string");
      expect(issue.severity).toMatch(/^(Critical|Error|Warning|Info)$/);
    }
    const [cpl] = Object.values(result.package.compositionPlaylists);
    expect(cpl.contentTitle).toBeTruthy();
    expect(cpl.segmentList.segments.length).toBeGreaterThan(0);

    // The result goes back in as returned.
    expect(api.formatReport(result)).toContain("ASSETMAP.xml");
    expect(api.toSarif(result).runs[0].results.length).toBeGreaterThan(0);
  });

  it("an issue's context names are camelCase too", () => {
    const r = api.validatePath(meridian, { rules: { "ST2067-2/FileNotFound": "off" } });
    const suppressed = r.validation.suppressed ?? [];
    expect(suppressed.length).toBeGreaterThan(0);
    expect(suppressed[0].context.suppressedBy).toBe("ST2067-2/FileNotFound");
  });
});
