> For AI agents: the complete documentation index is available at /imferno/pr-239/llms.txt, the full documentation bundle is available at /imferno/pr-239/llms-full.txt.

# Node.js API

## Install

```bash
npm install @imferno/node
```

Native bindings via NAPI. Provides filesystem access for path-based validation. Functions are **synchronous**; the ones that read a package from disk (`validatePath`, `validateUri`, `buildReportFromPath`, `buildReportFromUri`) also have an `…Async` variant that returns a Promise (see [Async variants](#async-variants)).

***

## `validate` / `validatePath` / `validateUri`

Parse and validate an IMF package in one call. This is the **recommended entry point**.

- `validatePath` reads XML files from a local directory.
- `validateUri` accepts a `file://` URI, a bare path, or an `s3://bucket/prefix/` URI (the prebuilt npm binary ships with S3 support enabled).
- `validate` takes a filename-to-string map (no filesystem access).

```javascript
import { validatePath, validateUri, formatReport } from '@imferno/node';

// Local FS path
const result = validatePath('./my-imp');

// URI form (filesystem or, with aws-s3, S3)
const result2 = validateUri('s3://my-bucket/path/to/imp/');

// Full parsed package
console.log(result.package.compositionPlaylists);

// Validation results
if (!result.validation.isCompliant) {
  for (const err of result.validation.errors) {
    console.error(err.code, err.message);
  }
}

// Pretty-print the validation report
console.log(formatReport(result));
```

From string content (no filesystem access):

```javascript
import { validate } from '@imferno/node';

const result = validate({
  'VOLINDEX.xml': volindexXml,
  'ASSETMAP.xml': assetmapXml,
  'PKL.xml': pklXml,
  'CPL.xml': cplXml,
});
```

### S3 input

`validateUri` and `buildReportFromUri` accept `s3://bucket/prefix/` URIs out
of the box. The prebuilt `@imferno/node` binaries on npm include the
`aws-s3` feature for every supported platform — no rebuild required.

`S3Storage` uses the **default AWS credential chain**:

1. `AWS_ACCESS_KEY_ID` / `AWS_SECRET_ACCESS_KEY` / `AWS_SESSION_TOKEN` env
2. `~/.aws/credentials` profile (set `AWS_PROFILE` to pick one)
3. EC2 / ECS / EKS instance metadata service (IMDSv2)

Only the XML is read from S3: asset presence, size and hash checks and MXF
header checks do not run, the result says so with an
`IMFERNO:Package/DiskChecksNotRun` info notice, and `isFullyValidated` is
`false`. The same holds for `skipDiskChecks` and for the in-memory
`validate` / `buildReport`, which read no files at all.

### Async variants

`validatePath` and `validateUri` hash every asset (several at a time, like
the CLI) and block the event loop until done. `validatePathAsync`,
`validateUriAsync`, `buildReportFromPathAsync` and `buildReportFromUriAsync`
take the same arguments, do the same work on the libuv thread pool, and
return a Promise of the same result; where the sync variant throws (invalid
options, unreadable input), the Promise rejects.

Each running `…Async` call holds one libuv worker thread for its whole run
(the hashing itself runs on imferno's own threads). The pool has 4 workers
by default and is shared with `fs`, `dns.lookup`, `crypto` and `zlib`, so
more than a few concurrent validations queue each other and that I/O. To
run more at once, raise the pool size before Node starts it, e.g.
`UV_THREADPOOL_SIZE=16 node app.js` (max 1024).

```javascript
import { validatePathAsync } from '@imferno/node';

const result = await validatePathAsync('./my-imp');
```

Region resolution follows the standard AWS resolution order
(`AWS_REGION` env → profile config → IMDS).

For S3-compatible endpoints (MinIO, R2, etc.), set:

```bash
AWS_ENDPOINT_URL_S3=https://my-r2-endpoint.example.com
AWS_REGION=auto
```

Only the IMF manifest XMLs (`ASSETMAP.xml`, `PKL_*.xml`, `CPL_*.xml`,
`VOLINDEX.xml`, etc.) are fetched over the network. MXF essence files are
**not** downloaded.

### Options

```javascript
const result = validatePath('./my-imp', {
  coreSpec: 'v2020',
  app2eSpec: 'v2023',
  skipDiskChecks: false,
  skipHashes: false,
  rules: {
    'ST2067-21:2023/AppIdMismatch': 'error',
    'IMFERNO:Package/UnreferencedAsset': 'off',
  },
});
```

| Option             | Type                                                                      | Default       | Description                                                                                                                                                                                                                                                                  |
| ------------------ | ------------------------------------------------------------------------- | ------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `coreSpec`         | `"auto" \| "v2013" \| "v2016" \| "v2020"`                                 | `"auto"`      | Core constraints spec version                                                                                                                                                                                                                                                |
| `cplSpec`          | `"auto" \| "v2013" \| "v2016" \| "v2020"`                                 | `"auto"`      | Composition Playlist (ST 2067-3) edition                                                                                                                                                                                                                                     |
| `iabSpec`          | `"auto" \| "v2019" \| "v2021" \| "v2026"`                                 | `"auto"`      | IAB plug-in (ST 2067-201) edition                                                                                                                                                                                                                                            |
| `app2eSpec`        | `"auto" \| "none" \| "v2014" \| "v2016" \| "v2020" \| "v2023" \| "v2026"` | `"auto"`      | Application #2E (ST 2067-21) edition                                                                                                                                                                                                                                         |
| `skipDiskChecks`   | `boolean`                                                                 | `false`       | Skip every disk read: asset existence, size and hash checks and MXF header checks (path / URI functions only). The result then carries `IMFERNO:Package/DiskChecksNotRun` and `isFullyValidated` is `false`                                                                  |
| `skipHashes`       | `boolean`                                                                 | `false`       | Skip hashing the assets against the PKL; existence and size are still checked (path / URI functions only)                                                                                                                                                                    |
| `aggregateRepeats` | `boolean`                                                                 | `false`       | Collapse repeated identical findings into one issue                                                                                                                                                                                                                          |
| `rules`            | `Record<string, string>`                                                  | `{}`          | ESLint-style severity overrides                                                                                                                                                                                                                                              |
| `with`             | `Array<string \| Record<string, string>>`                                 | none          | Packages this one depends on, such as the original package of a supplemental package: package directories, or file maps as `validate` takes them. See [Supplemental packages](/imferno/pr-239/guide/packages.md#supplemental-packages). A package that cannot be read throws |
| `credentials`      | `S3Credentials \| null`                                                   | default chain | Explicit S3 credentials (URI functions only)                                                                                                                                                                                                                                 |

`validatePath` and `validateUri` verify asset hashes by default, like the
CLI; hashing reads every asset and blocks until done (use the
[async variants](#async-variants) to keep the event loop running). Options
are checked strictly, in `@imferno/node` and `@imferno/wasm` alike: a key
the function does not accept, or a value of the wrong type
(`coreSpec: 2016`), throws. `null` (and `undefined`) means not set for
every option in the table, also one the function does not take:
`{ skipHashes: null }` is accepted by `validate` too. A key that is not an
option throws even as `null`, so a typo like `{ skipHash: null }` is caught.

***

## `parsePackage` / `parsePackageFromPath`

Parse an IMF package **without running validation**. Returns the full `Imferno` struct.

```javascript
import { parsePackageFromPath } from '@imferno/node';

const pkg = parsePackageFromPath('./my-imp');
console.log(pkg.compositionPlaylists);
console.log(pkg.packingLists);
console.log(pkg.assetMap);
```

From string content:

```javascript
import { parsePackage } from '@imferno/node';

const pkg = parsePackage({
  'VOLINDEX.xml': volindexXml,
  'ASSETMAP.xml': assetmapXml,
  'PKL.xml': pklXml,
  'CPL.xml': cplXml,
});
```

***

## `buildReport` / `buildReportFromPath` / `buildReportFromUri` (legacy)

Returns an `ImfReport` summary. Kept for backwards compatibility — prefer `validate()` / `validatePath()` / `validateUri()` instead.

```javascript
import { buildReportFromPath, buildReportFromUri, formatReport } from '@imferno/node';

const report  = buildReportFromPath('./my-imp');
const report2 = buildReportFromUri('s3://my-bucket/path/to/imp/');
console.log(formatReport(report));
```

From string content:

```javascript
import { buildReport } from '@imferno/node';

const report = buildReport({
  'ASSETMAP.xml': assetmapXml,
  'PKL.xml': pklXml,
  'CPL.xml': cplXml,
});
```

Accepts the same options as `validatePath` / `validate`.

***

## `formatReport`

Pretty-print a `ValidationResult` or `ImfReport` as a human-readable string. Same output as `imferno validate` on the CLI.

```javascript
import { validatePath, formatReport } from '@imferno/node';

const result = validatePath('./my-imp');
console.log(formatReport(result));
```

***

## `getVersion`

```javascript
import { getVersion } from '@imferno/node';
console.log(getVersion()); // "2.0.0"
```

***

## `codes`

Typed validation code constants for use in `rules` config. Provides autocomplete and typo protection.

```javascript
import { codes } from '@imferno/node';

codes.ST2067_2.FileNotFound    // "ST2067-2/FileNotFound" (rule id, all editions)
codes.ST2067_21.FrameRate      // "ST2067-21/FrameRate"
codes.ST2067_201.MCATagSymbolInvalid  // ...
```

See [Configuration](/imferno/pr-239/guide/config.md) for how to use `codes` with rules.

***

## `ValidationResult`

Every field name is camelCase: `isCompliant`, `isFullyValidated`, `ruleWarnings`, an issue's `location.cplId` and `context.assetUuid`, and the parsed package (`contentTitle`, `segmentList`, `activeWidth`). Map keys (file names, UUIDs, rule codes in `rules`), rule codes and enum values (`"Error"`, `"matches_nothing"`) keep their spelling. The CLI's `--format json` keeps the Rust field names (`is_compliant`); see [JSON field names](/imferno/pr-239/reference/cli.md#json-field-names). `formatReport` and `toSarif` take the result as returned.

`validate()` and `validatePath()` return this structure:

```typescript
interface ValidationResult {
  package: Imferno;      // full parsed package
  validation: {          // ValidationReport
    critical: ValidationIssue[];
    errors: ValidationIssue[];
    warnings: ValidationIssue[];
    info: ValidationIssue[];
    isPlayable: boolean;
    isCompliant: boolean;
    isFullyValidated: boolean; // false when part of the package was not validated (e.g. S-ADM audio, MXF files not read)
    profile: string;
    timestamp: string;
  };
}
```

The `Imferno` type contains `compositionPlaylists`, `packingLists`, `assetMap`, and other parsed IMF package data.

***

## `ImfReport` (legacy)

`buildReport()` and `buildReportFromPath()` return this structure. For new code, prefer `ValidationResult` from `validate()`.

```typescript
interface ImfReport {
  package: {
    assetMapId: string;
    volumeIndex: number;
    assetCount: number;
    cplCount: number;
    issueDate: string;
    issuer: string | null;
    creator: string | null;
    pklCount: number;
    scmCount: number;
    sidecarCount: number;
    unreferencedAssets: { id: string; path: string }[];
  };
  cpls: {
    id: string;
    title: string;
    editRate: string;
    sequences: string[];
    applicationProfile: string | null;
    segmentCount: number;
    timecodeStart: string | null;
    isSupplemental: boolean;
    unresolvedAncestorAssetIds: string[];
    markers: { label: string; offset: number; annotation: string | null }[];
  }[];
  validation: {
    critical: ValidationIssue[];
    errors: ValidationIssue[];
    warnings: ValidationIssue[];
    info: ValidationIssue[];
    isPlayable: boolean;
    isCompliant: boolean;
    isFullyValidated: boolean; // false when part of the package was not validated (e.g. S-ADM audio, MXF files not read)
    profile: string;
    timestamp: string;
  };
}
```
