# @imferno/wasm

SMPTE ST 2067 IMF parser and validator for JavaScript and TypeScript, powered by WebAssembly.

Part of the [`imferno`](https://github.com/jpwesselink/imferno) ecosystem. See also [`@imferno/schema`](https://www.npmjs.com/package/@imferno/schema) for JSON Schema validation of imferno output.

## Install

```bash
npm install @imferno/wasm
```

> **Note:** For Node.js with filesystem access (path-based validation, hash verification), use [`@imferno/node`](https://www.npmjs.com/package/@imferno/node) instead.

The package ships a prebuilt `.wasm` binary -- no build step required.

## Usage

```javascript
import { validatePackage, formatReport, codes, getVersion } from '@imferno/wasm';

// Validate a full IMF package (pass all XML files as a map)
const result = await validatePackage({
    'ASSETMAP.xml': assetmapXml,
    'PKL_abc.xml': pklXml,
    'CPL_def.xml': cplXml,
});

// Pretty-print the result
console.log(await formatReport(result));

// Check compliance programmatically
if (!result.validation.isCompliant) {
    for (const err of result.validation.errors) {
        console.error(err.code, err.message);
    }
}

// Inspect package metadata
const cpls = Object.values(result.package.compositionPlaylists);
console.log('CPL count:', cpls.length);
console.log('Titles:', cpls.map((cpl) => cpl.contentTitle));

// Get library version
console.log(await getVersion());
```

### Validate with options

```javascript
import { validatePackage, codes } from '@imferno/wasm';

const result = await validatePackage(
    {
        'ASSETMAP.xml': assetmapXml,
        'PKL_abc.xml': pklXml,
        'CPL_def.xml': cplXml,
    },
    null,
    {
        coreSpec: 'v2020',
        app2eSpec: 'v2023',
        rules: {
            [codes.ST2067_2.FileNotFound]: 'critical',
            [codes.ST2067_2.ChecksumMismatch]: 'off',
        },
    },
);
```

### Validate one document

`validateDocument` validates one document on its own: an Asset Map, Packing
List, Composition Playlist, Volume Index, Output Profile List or Sidecar
Composition Map. Its type is told from its root element.

```javascript
import { validateDocument, validateCpl } from '@imferno/wasm';

const result = await validateDocument(cplXml);
console.log(result.document); // { kind: 'cpl', name: 'CPL.xml' }

// As a CPL, whatever its root element: a misnamed root element is a
// DocumentTypeMismatch finding, and the CPL checks still run.
const cpl = await validateCpl(cplXml);
```

The document's schema and its own rules are checked. What needs the rest of
the package is not: the references between the documents, the Track Files a
CPL uses, presence, size and hashes, and the MXF checks. The result says so
with an `IMFERNO:Package/PackageChecksNotRun` notice, and `isFullyValidated`
is `false`. The package in the result holds just that document.

WASM initialization is handled automatically on first call.

## API

| Export | Description |
|--------|-------------|
| `validatePackage(xml, files?, options?)` | Parse and validate an IMF package from its XML files, returns `{ package, validation }` (`ValidationResult`). With `files`, validate it as the CLI validates a package folder: `files` gives every file of the package (XML and MXF) as `{ size, read(offset, length) }`, a synchronous random-access read (in a browser worker: `FileReaderSync` over `file.slice()`). Asset presence and size and the MXF checks run, reading only the partitions, header metadata, index tables and Random Index Pack of each MXF file (at most 64 MiB of a file); hashes too unless `skipHashes`. The result then also has `reads`, `mxf` and `mxfErrors` |
| `validateDocument(xml, options?)` | Validate one document on its own, its type told from its root element (returns `ValidationResult`) |
| `validateAssetMap`, `validatePkl`, `validateCpl`, `validateVolIndex`, `validateOpl`, `validateScm` | `validateDocument` for one document type |
| `parsePackage(files)` | Parse without validating, returns the full package (`Imferno`) |
| `formatReport(result)` | Render a `ValidationResult` as a human-readable string |
| `codes` | Typed validation code constants for use in `rules` config |
| `getVersion()` | Get library version |
| `init(wasmBytes?)` | Optional explicit initialisation |

All value types (`ValidationResult`, `ValidationIssue`, `ValidateOptions`, ...) are exported for TypeScript.

All exports are **async** (WASM must be initialized before use).

### ValidationResult shape

```json
{
    "package": { "...": "the full parsed package (Imferno)" },
    "validation": {
        "isCompliant": true,
        "isPlayable": true,
        "isFullyValidated": false,
        "critical": [],
        "errors": [],
        "warnings": [],
        "info": [{ "code": "IMFERNO:Package/DiskChecksNotRun", "...": "..." }]
    }
}
```

`validatePackage` without `files` checks the XML only: the MXF files are not
read, so the report carries `IMFERNO:Package/DiskChecksNotRun` and
`isFullyValidated` is `false`. Given `files`, it reads them too. For one
document the result also has `document: { kind, name }`.

Every field name is camelCase (`isCompliant`, `ruleWarnings`,
`location.cplId`, `contentTitle`). Map keys, rule codes and enum values keep
their spelling. The CLI's `--format json` keeps the Rust field names
(`is_compliant`).

### Options

| Field | Values | Default |
|-------|--------|---------|
| `coreSpec` | `"auto"`, `"v2013"`, `"v2016"`, `"v2020"` (ST 2067-2; a pin also pins the editions it cites: ST 2067-3, ST 2067-201, ST 377-1/-4) | auto-detect |
| `cplSpec` | `"auto"`, `"v2013"`, `"v2016"`, `"v2020"` (ST 2067-3; wins over the one `coreSpec` implies) | auto-detect |
| `iabSpec` | `"auto"`, `"v2019"`, `"v2021"`, `"v2026"` (ST 2067-201; wins over the one `coreSpec` implies) | auto-detect |
| `app2eSpec` | `"auto"`, `"none"`, `"v2014"`, `"v2016"`, `"v2020"`, `"v2023"`, `"v2026"` | auto-detect |
| `rules` | ESLint-style rules object (`{ [code]: severity }`) | all enabled |
| `aggregateRepeats` | Collapse repeated findings into one issue with `additionalInstances` | `false` |
| `with` | Packages this one depends on (`validatePackage` only) | none |
| `skipHashes`, `skipDiskChecks` | `validatePackage` with `files` only | `false` |

Rule severities: `"critical"`, `"error"`, `"warning"`, `"info"`, `"off"`.

## License

MIT
