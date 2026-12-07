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
import { validatePackage } from "@imferno/node";

const { package: pkg, validation } = validatePackage({ path: "./my-imp" });

console.log("Compliant:", validation.isCompliant);
console.log("Errors:", validation.errors.length);
for (const issue of validation.errors) {
  console.log(issue.severity, issue.code, issue.message, issue.location.file);
}
console.log("CPLs:", Object.keys(pkg.compositionPlaylists).length);
```

`validatePackage({ path })` hashes every asset (several at a time, like the
CLI) and blocks until done. To keep the event loop running, use
`validatePackageAsync`: same arguments, same result, on the libuv thread
pool.

```ts
import { validatePackageAsync } from "@imferno/node";

const { validation } = await validatePackageAsync({ path: "./my-imp" });
```

Each running `validatePackageAsync` call holds one libuv worker thread for its whole run
(the hashing itself runs on imferno's own threads). The pool has 4 workers
by default and is shared with `fs`, `dns.lookup`, `crypto` and `zlib`, so
more than a few concurrent validations queue each other and that I/O. To
run more at once, raise the pool size before Node starts it, e.g.
`UV_THREADPOOL_SIZE=16 node app.js` (max 1024).

### Validate from a URI (filesystem or S3)

```js
import { validatePackage } from "@imferno/node";

// Local FS path or file:// URI
const result = validatePackage({ uri: "./my-imp" });
const result2 = validatePackage({ uri: "file:///abs/path/to/my-imp" });

// S3 — prebuilt npm binaries include S3 support; uses the default AWS
// credential chain (env vars, profile, or EC2/ECS/EKS IMDS)
// Only the XML is read from S3: presence, size and hash checks do not run,
// the result says so (IMFERNO:Package/DiskChecksNotRun) and
// validation.isFullyValidated is false.
const result3 = validatePackage({ uri: "s3://my-bucket/path/to/imp/" }, {
  coreSpec: "v2020",
});
```

### Validate with options

```ts
import { validatePackage, type PathValidateOptions } from "@imferno/node";

const options: PathValidateOptions = {
  coreSpec: "v2020",
  app2eSpec: "v2023",
  skipDiskChecks: true,
  rules: {
    "ST2067-21:2023/AppIdMismatch": "error",
    "IMFERNO:Package/UnreferencedAsset": "off",
  },
};
const result = validatePackage({ path: "./my-imp" }, options);
```

### Validate from in-memory strings

```js
import { validatePackage } from "@imferno/node";

const result = validatePackage({
  "ASSETMAP.xml": assetmapXml,
  "PKL_abc.xml": pklXml,
  "CPL_def.xml": cplXml,
});
```

### Validate one document

`validateDocument` validates one document on its own: an Asset Map, Packing
List, Composition Playlist, Volume Index, Output Profile List or Sidecar
Composition Map. Its type is told from its root element. Pass the XML text,
or `{ path }` of the file.

```js
import { validateDocument, validateCpl } from "@imferno/node";

const result = validateDocument({ path: "./my-imp/CPL_def.xml" });
console.log(result.document); // { kind: "cpl", name: "CPL_def.xml" }

// As a CPL, whatever its root element: a misnamed root element is a
// DocumentTypeMismatch finding, and the CPL checks still run.
const cpl = validateCpl(cplXml);
```

The document's schema and its own rules are checked. What needs the rest of
the package is not: the references between the documents, the Track Files a
CPL uses, presence, size and hashes, and the MXF checks. The result says so
with an `IMFERNO:Package/PackageChecksNotRun` notice, and
`validation.isFullyValidated` is false. The package in the result holds just
that document.

### Pretty-print a report

```js
import { validatePackage, formatReport } from "@imferno/node";

const result = validatePackage({ path: "./my-imp" });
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
| `validatePackage(input, options?)` | Validate a package: `input` is its XML files in memory (`Record<string, string>`), `{ path }` of a package directory, or `{ uri }` (`file://`, bare path, or `s3://`). Returns a `ValidationResult` |
| `validatePackageAsync(input, options?)` | `validatePackage` on the libuv thread pool (returns a Promise) |
| `validateDocument(input, options?)` | Validate one document on its own, its type told from its root element: `input` is its XML text or `{ path }` (returns `ValidationResult`) |
| `validateAssetMap`, `validatePkl`, `validateCpl`, `validateVolIndex`, `validateOpl`, `validateScm` | `validateDocument` for one document type |
| `parsePackage(files)` | Parse without validation (returns full `Imferno` struct) |
| `parsePackageFromPath(path)` | Parse from disk without validation |
| `formatReport(result)` | Pretty-print a `ValidationResult` as text |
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
| `skipDiskChecks` | `boolean` | Skip every disk read: asset existence, size and hash checks and MXF checks (`{ path }` / `{ uri }` input only; in-memory input never touches disk). The result then carries `IMFERNO:Package/DiskChecksNotRun` and `isFullyValidated` is `false`, as for in-memory and S3 input |
| `skipHashes` | `boolean` | Skip hashing the assets; existence and size are still checked (`{ path }` / `{ uri }` input only). Hashes are verified by default, like the CLI |
| `with` | `Array<string \| Record<string, string>>` | `validatePackage` only. Packages this one depends on (the original of a supplemental package): package directories or file maps. Track files its CPLs use are looked up there too |
| `credentials` | `S3Credentials \| null` | Explicit S3 credentials (`{ uri }` input only) |

The document functions take `coreSpec`, `cplSpec`, `iabSpec`, `app2eSpec`,
`rules` and `aggregateRepeats`.

An option the function (or input) does not accept, or a value of the wrong type, throws.
`null` and `undefined` mean not set for every option in the table, also one
the function does not take; an unknown key throws even as `null`, so a typo
like `{ skipHash: null }` is caught.

### TypeScript

The package ships precise declarations, generated from the Rust types (no
`any`). Every function is synchronous, except `validatePackageAsync`, which
returns a Promise. All value types are exported from the
main entry:

```ts
import type {
  ValidationResult,   // validate*, { package, validation }
  Imferno,            // parsePackage*, the full parsed package
  PackageInput,       // validatePackage input: files, { path } or { uri }
  DocumentInput,      // validateDocument input: XML text or { path }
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

`validatePackage()` and the document functions return a `ValidationResult`:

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

For one document, the result also has `document: { kind, name }`
(`kind` is `"assetmap"`, `"pkl"`, `"cpl"`, `"volindex"`, `"opl"` or
`"scm"`).

## License

MIT
