// Options behave like the CLI's: hashes are verified by default on a package
// on disk (skipHashes / skipDiskChecks turn that off), rule overrides apply
// to hash findings, and a malformed option is an error, never ignored.
//
// Requires a built module: `npm run build` (napi build) first.
import { describe, it, expect, beforeEach, afterEach } from "vitest";
import { createRequire } from "node:module";
import { mkdtempSync, writeFileSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const require = createRequire(import.meta.url);
const api = require(resolve(here, ".."));

/** Base64 SHA-1 of `hello`. */
const HASH = "qvTGHdzF6KLavt4PO0gs2a6pQ00=";

/** One-asset package whose PKL says `a.bin` is `hello`; the file holds `asset`. Its Id is the Type 5 UUID of `hello` (ST 2067-2 §7.3.1). */
function makePackage(asset) {
  const dir = mkdtempSync(join(tmpdir(), "imferno-opts-"));
  writeFileSync(join(dir, "a.bin"), asset);
  writeFileSync(
    join(dir, "PKL.xml"),
    `<?xml version="1.0"?>
<PackingList xmlns="http://www.smpte-ra.org/schemas/2067-2/2016/PKL">
<Id>urn:uuid:aaaaaaaa-0000-4000-8000-000000000001</Id>
<IssueDate>2024-01-01T00:00:00Z</IssueDate>
<Issuer>t</Issuer><Creator>t</Creator>
<AssetList><Asset>
  <Id>urn:uuid:fa5f5d99-596b-54d9-8ac5-715b5fe0f3d9</Id>
  <Hash>${HASH}</Hash><Size>5</Size><Type>application/octet-stream</Type>
  <HashAlgorithm Algorithm="http://www.w3.org/2000/09/xmldsig#sha1"/>
</Asset></AssetList>
</PackingList>`,
  );
  writeFileSync(
    join(dir, "ASSETMAP.xml"),
    `<?xml version="1.0"?>
<AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM">
<Id>urn:uuid:dddddddd-0000-4000-8000-000000000004</Id>
<Creator>t</Creator><VolumeCount>1</VolumeCount>
<IssueDate>2024-01-01T00:00:00Z</IssueDate><Issuer>t</Issuer>
<AssetList>
  <Asset><Id>urn:uuid:aaaaaaaa-0000-4000-8000-000000000001</Id><PackingList>true</PackingList>
    <ChunkList><Chunk><Path>PKL.xml</Path></Chunk></ChunkList></Asset>
  <Asset><Id>urn:uuid:fa5f5d99-596b-54d9-8ac5-715b5fe0f3d9</Id>
    <ChunkList><Chunk><Path>a.bin</Path></Chunk></ChunkList></Asset>
</AssetList>
</AssetMap>`,
  );
  return dir;
}

const count = (v, bucket, name) => (v[bucket] ?? []).filter((i) => i.code.endsWith(`/${name}`)).length;

describe("hash verification (M23)", () => {
  let dir;
  beforeEach(() => {
    dir = makePackage("hellO"); // right size, wrong bytes
  });
  afterEach(() => rmSync(dir, { recursive: true, force: true }));

  it("validatePath verifies hashes by default, like the CLI", () => {
    const { validation } = api.validatePath(dir);
    expect(count(validation, "errors", "ChecksumMismatch")).toBe(1);
    expect(validation.isCompliant).toBe(false);
  });

  it("validateUri verifies hashes by default", () => {
    const { validation } = api.validateUri(pathToFileURL(dir).href);
    expect(count(validation, "errors", "ChecksumMismatch")).toBe(1);
  });

  it("skipHashes turns hashing off", () => {
    const { validation } = api.validatePath(dir, { skipHashes: true });
    expect(count(validation, "errors", "ChecksumMismatch")).toBe(0);
    expect(validation.isCompliant).toBe(true);
  });

  it("skipDiskChecks turns hashing off", () => {
    const { validation } = api.validatePath(dir, { skipDiskChecks: true });
    expect(count(validation, "errors", "ChecksumMismatch")).toBe(0);
  });

  it("rule overrides apply to hash findings", () => {
    const { validation } = api.validatePath(dir, { rules: { ChecksumMismatch: "off" } });
    expect(count(validation, "errors", "ChecksumMismatch")).toBe(0);
    expect(count(validation, "suppressed", "ChecksumMismatch")).toBe(1);
  });
});

describe("malformed options are errors (M24)", () => {
  const meridian = resolve(here, "../../../test-data/MERIDIAN_161006");
  const files = {};
  for (const f of readdirSync(meridian)) {
    if (f.toLowerCase().endsWith(".xml")) files[f] = readFileSync(join(meridian, f), "utf-8");
  }

  it.each([
    [{ coreSpec: 2016 }, /coreSpec/],
    [{ cplSpec: ["v2016"] }, /cplSpec/],
    [{ iabSpec: true }, /iabSpec/],
    [{ app2eSpec: 2020 }, /app2eSpec/],
    [{ aggregateRepeats: "yes" }, /aggregateRepeats/],
    [{ core_spec: "v2013" }, /core_spec/],
    [{ appSpec: "v2020" }, /appSpec/],
    [{ verifyHashes: true }, /verifyHashes/],
  ])("validate(files, %j) throws", (opts, re) => {
    expect(() => api.validate(files, opts)).toThrow(re);
    expect(() => api.buildReport(files, opts)).toThrow(re);
  });

  it("in-memory entry points reject disk options (there is no disk)", () => {
    expect(() => api.validate(files, { skipHashes: true })).toThrow(/skipHashes/);
    expect(() => api.validate(files, { skipDiskChecks: true })).toThrow(/skipDiskChecks/);
  });

  it("path entry points reject a non-boolean skipHashes and S3 credentials", () => {
    expect(() => api.validatePath(meridian, { skipHashes: "no" })).toThrow(/skipHashes/);
    expect(() => api.validatePath(meridian, { credentials: {} })).toThrow(/credentials/);
  });

  // JS `undefined` in an options object arrives as null: null is "not set"
  // for every known key, also for keys the entry point does not take.
  it("null means not set, for every known key", () => {
    expect(() => api.validate(files, { coreSpec: null, app2eSpec: null })).not.toThrow();
    expect(() => api.validate(files, { skipHashes: null, skipDiskChecks: null })).not.toThrow();
    expect(() => api.validate(files, { skipHashes: undefined })).not.toThrow();
    expect(() => api.buildReport(files, { skipHashes: null, credentials: null })).not.toThrow();
    expect(() =>
      api.validatePath(meridian, { skipDiskChecks: true, credentials: null }),
    ).not.toThrow();
  });

  // An unknown key is an error even when null: a typo does not pass silently.
  it("an unknown key is an error even when null", () => {
    expect(() => api.validate(files, { skipHash: null })).toThrow(/skipHash/);
    expect(() => api.buildReport(files, { core_spec: null })).toThrow(/core_spec/);
    expect(() => api.validatePath(meridian, { skipHash: null, skipDiskChecks: true })).toThrow(
      /skipHash/,
    );
  });
});

/** A result with the run-dependent parts normalised: no timestamps, and
 *  arrays in a canonical order (CPLs are validated in hash-map order). */
function canonical(v) {
  if (Array.isArray(v)) {
    return v.map(canonical).sort((a, b) => {
      const x = JSON.stringify(a);
      const y = JSON.stringify(b);
      return x < y ? -1 : x > y ? 1 : 0;
    });
  }
  if (v && typeof v === "object") {
    return Object.fromEntries(
      Object.keys(v)
        .filter((k) => k !== "timestamp")
        .sort()
        .map((k) => [k, canonical(v[k])]),
    );
  }
  return v;
}

describe("async variants (do not block the event loop)", () => {
  let dir;
  beforeEach(() => {
    dir = makePackage("hellO");
  });
  afterEach(() => rmSync(dir, { recursive: true, force: true }));
  const meridian = resolve(here, "../../../test-data/MERIDIAN_161006");

  it("return Promises", () => {
    const p = api.validatePathAsync(dir);
    expect(p).toBeInstanceOf(Promise);
    return p;
  });

  // Each case validates (and hashes) a real package six times, sync and
  // async: seconds in a debug build, so the default 5 s timeout flakes on a
  // slow runner.
  it.each([
    ["validatePath", (d) => d],
    ["validateUri", (d) => pathToFileURL(d).href],
    ["buildReportFromPath", (d) => d],
    ["buildReportFromUri", (d) => pathToFileURL(d).href],
  ])("%sAsync gives the result of %s", { timeout: 30_000 }, async (name, target) => {
    for (const d of [dir, meridian]) {
      for (const opts of [undefined, { skipHashes: true }, { rules: { ChecksumMismatch: "warn" } }]) {
        const sync = api[name](target(d), opts);
        const async_ = await api[`${name}Async`](target(d), opts);
        expect(canonical(async_)).toEqual(canonical(sync));
      }
    }
    const v = (await api[`${name}Async`](target(dir))).validation;
    expect(count(v, "errors", "ChecksumMismatch")).toBe(1);
  });

  it("reject on invalid options and unreadable input, like the sync variants throw", async () => {
    await expect(api.validatePathAsync(dir, { skipHashes: "no" })).rejects.toThrow(/skipHashes/);
    await expect(api.validateUriAsync(pathToFileURL(dir).href, { verifyHashes: true })).rejects.toThrow(
      /verifyHashes/,
    );
    await expect(api.buildReportFromPathAsync(join(dir, "missing"))).rejects.toThrow(/Failed to read/);
  });
});

describe("buildReport keeps rule warnings (L6)", () => {
  const meridian = resolve(here, "../../../test-data/MERIDIAN_161006");
  it("returns ruleWarnings for a rules key that matches nothing", () => {
    const r = api.buildReportFromPath(meridian, { skipDiskChecks: true, rules: { SegmentDurations: "off" } });
    expect(r.ruleWarnings?.map((w) => w.key)).toEqual(["SegmentDurations"]);
  });
});

describe("an unloaded package is not fully validated", () => {
  it("says so, also when the rules turn ParseError off", () => {
    for (const rules of [undefined, { ParseError: "off" }]) {
      const { validation } = api.validate({}, rules ? { rules } : undefined);
      expect(validation.isFullyValidated).toBe(false);
      expect(validation.isCompliant).toBe(rules !== undefined);
    }
  });
});

// Whenever the Track Files are not read the validation is partial: the
// report says why (DiskChecksNotRun) and is not fully validated, also with
// that notice switched off.
describe("disk checks that did not run", () => {
  let dir;
  let files;
  beforeEach(() => {
    dir = makePackage("hello");
    files = {};
    for (const f of ["ASSETMAP.xml", "PKL.xml"]) files[f] = readFileSync(join(dir, f), "utf-8");
  });
  afterEach(() => rmSync(dir, { recursive: true, force: true }));

  const notices = (validation) => validation.info.filter((i) => i.code.endsWith("/DiskChecksNotRun"));

  it("validatePath with the checks run: fully validated, no notice", () => {
    const { validation } = api.validatePath(dir);
    expect(notices(validation)).toHaveLength(0);
    expect(validation.isFullyValidated).toBe(true);
  });

  it("validatePath / buildReportFromPath with skipDiskChecks", () => {
    const opts = { skipDiskChecks: true };
    for (const { validation } of [api.validatePath(dir, opts), api.buildReportFromPath(dir, opts)]) {
      expect(notices(validation)).toHaveLength(1);
      expect(notices(validation)[0].message).toMatch(/turned off/);
      expect(validation.isFullyValidated).toBe(false);
      expect(validation.isCompliant).toBe(true);
    }
  });

  it("in-memory validate / buildReport", () => {
    for (const { validation } of [api.validate(files), api.buildReport(files)]) {
      expect(notices(validation)).toHaveLength(1);
      expect(notices(validation)[0].message).toMatch(/only the XML was/);
      expect(validation.isFullyValidated).toBe(false);
    }
  });

  // Absolute keys name a real folder, but the input is still XML only: the
  // notice must not say the checks were turned off (skipDiskChecks is not
  // accepted here).
  it("in-memory validate / buildReport with absolute keys", () => {
    const abs = {};
    for (const [name, xml] of Object.entries(files)) abs[join(dir, name)] = xml;
    for (const { validation } of [api.validate(abs), api.buildReport(abs)]) {
      expect(notices(validation)).toHaveLength(1);
      const [notice] = notices(validation);
      expect(notice.message).toMatch(/only the XML was/);
      expect(JSON.stringify(notice)).not.toMatch(/turned off|skipDiskChecks/);
      expect(validation.isFullyValidated).toBe(false);
    }
  });

  it("switching the notice off keeps the flag false", () => {
    const rules = { DiskChecksNotRun: "off" };
    for (const { validation } of [
      api.validate(files, { rules }),
      api.validatePath(dir, { skipDiskChecks: true, rules }),
    ]) {
      expect(notices(validation)).toHaveLength(0);
      expect(count(validation, "suppressed", "DiskChecksNotRun")).toBe(1);
      expect(validation.isFullyValidated).toBe(false);
    }
  });
});
