# @imferno/node

Native Node.js bindings for the [imferno](https://github.com/jpwesselink/imferno) SMPTE ST 2067 IMF validator, powered by [napi-rs](https://napi.rs).

Unlike [`@imferno/wasm`](https://www.npmjs.com/package/@imferno/wasm), this package has full filesystem access — validate packages by path and check MXF headers directly from disk.

## Install

```bash
npm install @imferno/node
```

Prebuilt binaries are provided for:

| Platform | Architecture |
|----------|-------------|
| Linux    | x64, arm64  |
| macOS    | x64, arm64  |
| Windows  | x64, arm64  |

## Usage

### Validate a package on disk

```ts
import { validatePath } from "@imferno/node";

const { package: pkg, validation } = validatePath("./my-imp");

console.log("Compliant:", validation.isCompliant);
console.log("Errors:", validation.errors.length);
for (const issue of validation.errors) {
  console.log(issue.severity, issue.code, issue.message, issue.location.file);
}
console.log("CPLs:", Object.keys(pkg.compositionPlaylists).length);
```

`validatePath` hashes every asset (several at a time, like the CLI) and
blocks until done. To keep the event loop running, use the async variant:
same arguments, same result, on the libuv thread pool.

```ts
import { validatePathAsync } from "@imferno/node";

const { validation } = await validatePathAsync("./my-imp");
```

`validateUriAsync`, `buildReportFromPathAsync` and `buildReportFromUriAsync`
work the same way.

Each running `…Async` call holds one libuv worker thread for its whole run
(the hashing itself runs on imferno's own threads). The pool has 4 workers
by default and is shared with `fs`, `dns.lookup`, `crypto` and `zlib`, so
more than a few concurrent validations queue each other and that I/O. To
run more at once, raise the pool size before Node starts it, e.g.
`UV_THREADPOOL_SIZE=16 node app.js` (max 1024).

### Validate from a URI (filesystem or S3)

```js
import { validateUri, buildReportFromUri } from "@imferno/node";

// Local FS path or file:// URI
const result = validateUri("./my-imp");
const result2 = validateUri("file:///abs/path/to/my-imp");

// S3 — prebuilt npm binaries include S3 support; uses the default AWS
// credential chain (env vars, profile, or EC2/ECS/EKS IMDS)
// Only the XML is read from S3: presence, size and hash checks do not run,
// the result says so (IMFERNO:Package/DiskChecksNotRun) and
// validation.isFullyValidated is false.
const result3 = validateUri("s3://my-bucket/path/to/imp/");

// Same options object as validatePath
const report = buildReportFromUri("s3://my-bucket/path/to/imp/", {
  coreSpec: "v2020",
});
```

### Validate with options

```ts
import { validatePath, type PathValidateOptions } from "@imferno/node";

const options: PathValidateOptions = {
  coreSpec: "v2020",
  app2eSpec: "v2023",
  skipDiskChecks: true,
  rules: {
    "ST2067-21:2023/AppIdMismatch": "error",
    "IMFERNO:Package/UnreferencedAsset": "off",
  },
};
const result = validatePath("./my-imp", options);
```

### Validate from in-memory strings

```js
import { validate } from "@imferno/node";

const result = validate({
  "ASSETMAP.xml": assetmapXml,
  "PKL_abc.xml": pklXml,
  "CPL_def.xml": cplXml,
});
```

### Pretty-print a report

```js
import { validatePath, formatReport } from "@imferno/node";

const result = validatePath("./my-imp");
console.log(formatReport(result)); // same text as `imferno validate`
```

### Get the library version

```js
import { getVersion } from "@imferno/node";

console.log(getVersion()); // e.g. "2.0.0"
```

## API

| Function | Description |
|----------|-------------|
| `validate(files, options?)` | Validate from in-memory XML strings (returns `ValidationResult`) |
| `validatePath(path, options?)` | Validate a package directory on disk (returns `ValidationResult`) |
| `validateUri(uri, options?)` | Validate via URI: `file://`, bare path, or `s3://` (returns `ValidationResult`) |
| `parsePackage(files)` | Parse without validation (returns full `Imferno` struct) |
| `parsePackageFromPath(path)` | Parse from disk without validation |
| `buildReport(files, options?)` | Legacy: validate from strings (returns `ImfReport`) |
| `buildReportFromPath(path, options?)` | Legacy: validate from disk (returns `ImfReport`) |
| `buildReportFromUri(uri, options?)` | Legacy: validate via URI (returns `ImfReport`) |
| `formatReport(result)` | Pretty-print a `ValidationResult` (or legacy `ImfReport`) as text |
| `listRules()` | Get the rule catalogue (one entry per rule, with its per-edition table) |
| `toSarif(result)` | Convert a validation result to a SARIF 2.1.0 log |
| `getVersion()` | Get the library version |

### Options

| Option | Type | Description |
|--------|------|-------------|
| `coreSpec` | `"auto" \| "v2013" \| "v2016" \| "v2020"` | Core constraints (ST 2067-2) edition; a pin also pins the editions it cites (ST 2067-3, ST 2067-201, ST 377-1/-4) |
| `cplSpec` | `"auto" \| "v2013" \| "v2016" \| "v2020"` | Composition Playlist (ST 2067-3) edition; wins over the one `coreSpec` implies |
| `iabSpec` | `"auto" \| "v2019" \| "v2021" \| "v2026"` | IAB plug-in (ST 2067-201) edition; wins over the one `coreSpec` implies |
| `app2eSpec` | `"auto" \| "none" \| "v2014" \| "v2016" \| "v2020" \| "v2023" \| "v2026"` | Application spec version |
| `rules` | `Record<string, "off" \| "info" \| "warn" \| "error" \| "critical">` | ESLint-style per-rule severity overrides |
| `aggregateRepeats` | `boolean` | Collapse repeated identical findings into one issue with `additionalInstances` |
| `skipDiskChecks` | `boolean` | Skip every disk read: asset existence, size and hash checks and MXF checks (path / URI functions only; in-memory input never touches disk). The result then carries `IMFERNO:Package/DiskChecksNotRun` and `isFullyValidated` is `false`, as for in-memory and S3 input |
| `skipHashes` | `boolean` | Skip hashing the assets; existence and size are still checked (path / URI functions only). Hashes are verified by default, like the CLI |
| `with` | `Array<string \| Record<string, string>>` | Packages this one depends on (the original of a supplemental package): package directories or file maps. Track files its CPLs use are looked up there too |
| `credentials` | `S3Credentials \| null` | Explicit S3 credentials (URI functions only) |

An option the function does not accept, or a value of the wrong type, throws.
`null` and `undefined` mean not set for every option in the table, also one
the function does not take; an unknown key throws even as `null`, so a typo
like `{ skipHash: null }` is caught.

### TypeScript

The package ships precise declarations, generated from the Rust types (no
`any`). Every function is synchronous, except the `…Async` variants, which
return a Promise. All value types are exported from the
main entry:

```ts
import type {
  ValidationResult,   // validate*, { package, validation }
  Imferno,            // parsePackage*, the full parsed package
  ImfReport,          // buildReport* (legacy)
  ValidationIssue,    // severity, category, code, message, location, ...
  ValidateOptions,    // coreSpec, app2eSpec, rules, aggregateRepeats
  PathValidateOptions,
  UriValidateOptions,
  RuleInfo,           // listRules() entries
} from "@imferno/node";
```

Every field name is camelCase: the validation report (`isCompliant`,
`ruleWarnings`, `location.cplId`) and the parsed package
(`compositionPlaylists`, `contentTitle`, `segmentList`). Map keys, rule codes
and enum values keep their spelling. The CLI's `--format json` keeps the Rust
field names (`is_compliant`).

### Return types

`validate()` / `validatePath()` / `validateUri()` return a `ValidationResult`:

```json
{
  "package": { /* full parsed Imferno struct */ },
  "validation": {
    "isCompliant": true,
    "isPlayable": true,
    "isFullyValidated": true,
    "profile": "SMPTE",
    "timestamp": "2026-01-01T12:00:00.000000+00:00",
    "critical": [],
    "errors": [],
    "warnings": [],
    "info": []
  }
}
```

`buildReport()` / `buildReportFromPath()` / `buildReportFromUri()` return a legacy `ImfReport` summary. For new code, prefer the `validate*` functions.

## License

MIT
