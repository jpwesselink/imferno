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
import { validate, formatReport, codes, getVersion } from '@imferno/wasm';

// Validate a full IMF package (pass all XML files as a map)
const result = await validate({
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
import { buildReport, codes } from '@imferno/wasm';

const report = await buildReport(
    {
        'ASSETMAP.xml': assetmapXml,
        'PKL_abc.xml': pklXml,
        'CPL_def.xml': cplXml,
    },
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

WASM initialization is handled automatically on first call.

## API

| Export | Description |
|--------|-------------|
| `validate(files, options?)` | Parse and validate an IMF package, returns `{ package, validation }` (`ValidationResult`) |
| `validatePackageFiles(xml, files, options?)` | Validate a package folder as the CLI does: `files` gives every file of the package (XML and MXF) as `{ size, read(offset, length) }`, a synchronous random-access read (in a browser worker: `FileReaderSync` over `file.slice()`). Asset presence and size and the MXF checks run, reading only the partitions, header metadata, index tables and Random Index Pack of each MXF file (at most 64 MiB of a file); hashes too unless `skipHashes`. Returns `{ package, validation, reads }` |
| `parsePackage(files)` | Parse without validating, returns the full package (`Imferno`) |
| `buildReport(files, options?)` | Legacy: parse and validate, returns an `ImfReport` summary |
| `formatReport(result)` | Render a `ValidationResult` (or legacy `ImfReport`) as a human-readable string |
| `codes` | Typed validation code constants for use in `rules` config |
| `getVersion()` | Get library version |
| `init(wasmBytes?)` | Optional explicit initialisation |

All value types (`ValidationResult`, `ValidationIssue`, `ValidateOptions`, ...) are exported for TypeScript.

All exports are **async** (WASM must be initialized before use).

### ImfReport shape

```json
{
    "package": {
        "assetMapId": "...",
        "cplCount": 1,
        "pklCount": 1,
        "assetCount": 5,
        "unreferencedAssets": []
    },
    "cpls": [
        {
            "id": "...",
            "title": "...",
            "applicationProfile": "App2E_2023",
            "editRate": "24000/1001",
            "segmentCount": 1,
            "isSupplemental": false,
            "sequences": [],
            "markers": []
        }
    ],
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

`validate` and `buildReport` check the XML only: the MXF files are not read,
so the report carries `IMFERNO:Package/DiskChecksNotRun` and
`isFullyValidated` is `false`. `validatePackageFiles` reads the files too.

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

Rule severities: `"critical"`, `"error"`, `"warning"`, `"info"`, `"off"`.

## License

MIT
