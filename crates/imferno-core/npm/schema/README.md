# @imferno/schema

JSON Schema definitions for SMPTE ST 2067 (IMF) types. Use these schemas to validate the JSON output of the [`imferno`](https://www.npmjs.com/package/imferno) CLI (`--format json`), which uses the Rust field names (`is_compliant`, `rule_warnings`) and, for the parsed CPL, its XML element names (`ContentTitle`, `SegmentList`).

The JavaScript packages [`@imferno/wasm`](https://www.npmjs.com/package/@imferno/wasm) and [`@imferno/node`](https://www.npmjs.com/package/@imferno/node) return the same values with camelCase field names (`isCompliant`, `ruleWarnings`); they ship TypeScript declarations (`types.d.ts`) for them instead.

## Install

```bash
npm install @imferno/schema
```

## Usage

```js
import Ajv from "ajv";
import { imfReport } from "@imferno/schema";

const ajv = new Ajv();
const validate = ajv.compile(imfReport);

const data = JSON.parse(imfernoOutput);
if (validate(data)) {
  console.log("Valid IMF report");
} else {
  console.error(validate.errors);
}
```

## Available Schemas

| Export | Description |
|--------|-------------|
| `validationResult` | `{ package, validation }`, as `imferno validate --format json` prints it |
| `imfernoPackage` | Full parsed package |
| `imfReport` | Full IMF package report (metadata + validation + CPL analysis) |
| `validationReport` | Validation issues and diagnostics |
| `compositionPlaylist` | SMPTE ST 2067-3 Composition Playlist |
| `assetMap` | SMPTE ST 2067-2 Asset Map |
| `packingList` | SMPTE ST 2067-2 Packing List |
| `volumeIndex` | SMPTE ST 429-9 Volume Index |
| `rulesConfig` | ESLint-style rules configuration for validation |

All schemas are also available via the `schemas` named export:

```js
import { schemas } from "@imferno/schema";
// schemas.imfReport, schemas.assetMap, etc.
```

## License

MIT
