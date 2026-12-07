// One IMF document validated on its own: validateDocument and the typed
// functions, from XML text or { path }.
//
// Requires a built module: `npm run build` (napi build) first.
import { describe, it, expect } from "vitest";
import { createRequire } from "node:module";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const pkgDir = resolve(here, "..");
const testData = resolve(pkgDir, "../../test-data");
const api = createRequire(import.meta.url)(pkgDir);

const meridian = join(testData, "MERIDIAN_161006");
const DOCUMENTS = [
  ["assetmap", "validateAssetMap", join(meridian, "ASSETMAP.xml")],
  ["pkl", "validatePkl", join(meridian, "PKL_f5e93462-aed2-44ad-a4ba-2adb65823e7c.xml")],
  ["cpl", "validateCpl", join(meridian, "CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml")],
  ["volindex", "validateVolIndex", join(meridian, "VOLINDEX.xml")],
  ["opl", "validateOpl", join(meridian, "OPL_8cf83c32-4949-4f00-b081-01e12b18932f.xml")],
  ["scm", "validateScm", join(testData, "SCM/SidecarIMP/SCM_a0000000-0000-4000-8000-000000000004.xml")],
];

const all = (v) => ["critical", "errors", "warnings", "info"].flatMap((k) => v[k] ?? []);
const codes = (r) => all(r.validation).map((i) => i.code);
const without = (r) => ({ ...r, validation: { ...r.validation, timestamp: undefined } });

describe("validateDocument", () => {
  it.each(DOCUMENTS)("tells a %s from its root element", (kind, typed, path) => {
    const name = path.split("/").pop();
    const fromPath = api.validateDocument({ path });
    expect(fromPath.document).toEqual({ kind, name });
    expect(fromPath.validation.isFullyValidated).toBe(false);
    expect(codes(fromPath)).toContain("IMFERNO:Package/PackageChecksNotRun");
    // No finding about documents that are not there.
    for (const c of codes(fromPath)) {
      expect(c).not.toMatch(/\/(NoPackingList|AssetMapHasNoPackingList|PklIdNotInAssetMap|FileNotFound|VolindexMissing|CplNotFound|DiskChecksNotRun)$/);
    }

    // From the text: the same findings, under the usual name of the type.
    const fromText = api.validateDocument(readFileSync(path, "utf-8"));
    expect(fromText.document.kind).toBe(kind);
    expect(codes(fromText)).toEqual(codes(fromPath));

    // The typed function gives the same result.
    expect(without(api[typed]({ path }))).toEqual(without(fromPath));
  });

  it("a typed function given another type validates it as that type and says what it is", () => {
    const [, , pkl] = DOCUMENTS[1];
    const r = api.validateCpl({ path: pkl });
    expect(r.document.kind).toBe("cpl");
    const e = r.validation.errors.find((i) => i.code === "IMFERNO:Package/DocumentTypeMismatch");
    expect(e.message).toContain("is a Packing List, not a Composition Playlist");
    // Read as a CPL: what the CPL reader says about it.
    expect(codes(r).some((c) => /NotImfCompositionPlaylist|CplUnparseable/.test(c))).toBe(true);
    expect(r.validation.isFullyValidated).toBe(false);
  });

  it("a document of no known type is a ParseError finding, not thrown", () => {
    const r = api.validateDocument("<DCinemaSecurityMessage/>");
    expect(r.validation.critical.map((i) => i.code)).toEqual(["IMFERNO:Package/ParseError"]);
    expect(r.validation.critical[0].detail).toContain("DCinemaSecurityMessage");
  });

  it("throws on an unreadable file, a file that is not text, and a wrong input", () => {
    const dir = mkdtempSync(join(tmpdir(), "imferno-doc-"));
    try {
      const bin = join(dir, "video.mxf");
      writeFileSync(bin, Buffer.from([0x06, 0x0e, 0x2b, 0x34, 0xff, 0xfe, 0x00]));
      expect(() => api.validateDocument({ path: bin })).toThrow(/not a UTF-8 XML document/);
      // UTF-16 without a byte order mark: valid UTF-8 bytes, but NULs.
      const utf16 = join(dir, "VOLINDEX.xml");
      writeFileSync(utf16, Buffer.from(readFileSync(join(meridian, "VOLINDEX.xml"), "utf8"), "utf16le"));
      expect(() => api.validateDocument({ path: utf16 })).toThrow(/not a UTF-8 XML document/);
      // A URI is validated as a package: one that names a file says how to
      // validate the document.
      expect(() => api.validatePackage({ uri: `file://${join(meridian, "ASSETMAP.xml")}` })).toThrow(
        /URI is validated as a package.*validateDocument/,
      );
      expect(() => api.validateDocument({ path: join(dir, "missing.xml") })).toThrow(/Failed to read/);
      expect(() => api.validateDocument(42)).toThrow(/input must be/);
      expect(() => api.validateDocument({ uri: "x" })).toThrow(/input must be/);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("formatReport and toSarif take a document's result", () => {
    const r = api.validateDocument({ path: DOCUMENTS[2][2] });
    expect(api.formatReport(r)).toContain("Composition Playlist CPL_0eb3d1b9");
    expect(api.toSarif(r).runs[0].results.length).toBeGreaterThan(0);
  });
});

describe("validatePackage input", () => {
  it("rejects what is neither files, { path } nor { uri }", () => {
    for (const bad of ["x", 1, null, [], { "ASSETMAP.xml": 1 }, { path: 1 }]) {
      expect(() => api.validatePackage(bad), JSON.stringify(bad)).toThrow(/input/);
    }
  });
});
