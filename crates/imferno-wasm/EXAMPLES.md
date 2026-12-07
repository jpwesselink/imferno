# @imferno/wasm Examples

Examples showing how to use `@imferno/wasm` for IMF package validation.

## Quick Start

```javascript
import { validatePackage, formatReport } from '@imferno/wasm';

const result = await validatePackage({
    'ASSETMAP.xml': assetmapXml,
    'PKL_abc.xml': pklXml,
    'CPL_def.xml': cplXml,
});

console.log('Compliant:', result.validation.isCompliant);
console.log('Errors:', result.validation.errors);
console.log('Warnings:', result.validation.warnings);
console.log('CPLs:', Object.keys(result.package.compositionPlaylists));

// Pretty-print
console.log(await formatReport(result));
```

## Validate with Options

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
            [codes.ST2067_21_2023.AppIdMismatch]: 'error',
        },
    },
);
```

## Custom Rules with Typed Codes

```javascript
import { validatePackage, codes } from '@imferno/wasm';

const result = await validatePackage(files, null, {
    rules: {
        [codes.ST2067_2_2020.FileNotFound]: 'critical',
        [codes.ST2067_2_2020.ChecksumMismatch]: 'off',
        [codes.ST2067_21_2023.FrameRate]: 'warning',
    },
});
```

## One Document

```javascript
import { validateDocument } from '@imferno/wasm';

// The type is told from the root element (here a CPL).
const result = await validateDocument(cplXml);
console.log(result.document.kind); // 'cpl'
```

## API

| Function | Description |
|----------|-------------|
| `validatePackage(xml, files?, options?)` | Parse and validate an IMF package, returns a `ValidationResult` |
| `validateDocument(xml, options?)` | Validate one document on its own, returns a `ValidationResult` |
| `formatReport(result)` | Render a `ValidationResult` as a human-readable string |
| `codes` | Typed validation code constants for use in `rules` config |
| `getVersion()` | Get library version |

All exports are **async** (WASM must be initialized before use).

## Node.js with Filesystem Access

For path-based validation, hash verification, and MXF header checks, use [`@imferno/node`](https://www.npmjs.com/package/@imferno/node) instead.
