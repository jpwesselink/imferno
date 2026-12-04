> For AI agents: the complete documentation index is available at /imferno/pr-221/llms.txt, the full documentation bundle is available at /imferno/pr-221/llms-full.txt.

# WASM API

## Install

```bash
npm install @imferno/wasm
```

ESM module powered by WebAssembly. Use it in any browser or bundler. All functions are **async**.

***

## `validate`

Parse and validate an IMF package in one call. This is the **recommended entry point**.

Pass all XML files as a filename-to-string map.

```typescript
import { validate, formatReport } from '@imferno/wasm';

const result = await validate({
  'VOLINDEX.xml': volindexXml,
  'ASSETMAP.xml': assetmapXml,
  'PKL.xml': pklXml,
  'CPL.xml': cplXml,
});

// Full parsed package
console.log(result.package.compositionPlaylists);

// Validation results
if (!result.validation.isCompliant) {
  for (const err of result.validation.errors) {
    console.error(err.code, err.message);
  }
}

// Pretty-print the validation report
console.log(await formatReport(result));
```

### Options

```typescript
const result = await validate(files, {
  coreSpec: 'v2020',
  app2eSpec: 'v2023',
  rules: {
    'ST2067-21:2023/AppIdMismatch': 'error',
    'IMFERNO:Package/UnreferencedAsset': 'off',
  },
});
```

| Option      | Type                                                                      | Default  | Description                                                                                                                                                                                                                                    |
| ----------- | ------------------------------------------------------------------------- | -------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `coreSpec`  | `"auto" \| "v2013" \| "v2016" \| "v2020"`                                 | `"auto"` | Core constraints spec version                                                                                                                                                                                                                  |
| `cplSpec`   | `"auto" \| "v2013" \| "v2016" \| "v2020"`                                 | `"auto"` | Composition Playlist (ST 2067-3) edition                                                                                                                                                                                                       |
| `iabSpec`   | `"auto" \| "v2019" \| "v2021" \| "v2026"`                                 | `"auto"` | IAB plug-in (ST 2067-201) edition                                                                                                                                                                                                              |
| `app2eSpec` | `"auto" \| "none" \| "v2014" \| "v2016" \| "v2020" \| "v2023" \| "v2026"` | `"auto"` | Application #2E (ST 2067-21) edition                                                                                                                                                                                                           |
| `rules`     | `Record<string, string>`                                                  | `{}`     | ESLint-style severity overrides                                                                                                                                                                                                                |
| `with`      | `Array<Record<string, string>>`                                           | none     | Packages this one depends on, such as the original package of a supplemental package, as file maps like `files`. See [Supplemental packages](/imferno/pr-221/guide/packages.md#supplemental-packages). A package that cannot be parsed rejects |

***

## `parsePackage`

Parse an IMF package **without running validation**. Returns the full `Imferno` struct.

```typescript
import { parsePackage } from '@imferno/wasm';

const pkg = await parsePackage({
  'VOLINDEX.xml': volindexXml,
  'ASSETMAP.xml': assetmapXml,
  'PKL.xml': pklXml,
  'CPL.xml': cplXml,
});

console.log(pkg.compositionPlaylists);
console.log(pkg.packingLists);
console.log(pkg.assetMap);
```

***

## `buildReport` (legacy)

Returns an `ImfReport` summary. Kept for backwards compatibility — prefer `validate()` instead.

```typescript
import { buildReport, formatReport } from '@imferno/wasm';

const report = await buildReport({
  'VOLINDEX.xml': volindexXml,
  'ASSETMAP.xml': assetmapXml,
  'PKL.xml': pklXml,
  'CPL.xml': cplXml,
});

console.log(await formatReport(report));
```

Accepts the same options as `validate`.

***

## `formatReport`

Pretty-print a `ValidationResult` or `ImfReport` as a human-readable string. Same output as `imferno validate` on the CLI.

```typescript
import { validate, formatReport } from '@imferno/wasm';

const result = await validate(files);
console.log(await formatReport(result));
```

***

## `codes`

Typed validation code constants for use in `rules` config. Provides autocomplete and typo protection.

```typescript
import { codes } from '@imferno/wasm';

codes.ST2067_2.FileNotFound    // "ST2067-2/FileNotFound" (rule id, all editions)
codes.ST2067_21.FrameRate      // "ST2067-21/FrameRate"
codes.ST2067_201.MCATagSymbolInvalid  // ...
```

See [Configuration](/imferno/pr-221/guide/config.md) for how to use `codes` with rules.

***

## `getVersion`

```typescript
import { getVersion } from '@imferno/wasm';
console.log(await getVersion()); // "2.0.0"
```

***

## `ValidationResult`

Every field name is camelCase: `isCompliant`, `isFullyValidated`, `ruleWarnings`, an issue's `location.cplId` and `context.assetUuid`, and the parsed package (`contentTitle`, `segmentList`, `activeWidth`). Map keys (file names, UUIDs, rule codes in `rules`), rule codes and enum values (`"Error"`, `"matches_nothing"`) keep their spelling. The CLI's `--format json` keeps the Rust field names (`is_compliant`); see [JSON field names](/imferno/pr-221/reference/cli.md#json-field-names). `formatReport` and `toSarif` take the result as returned.

`validate()` returns this structure:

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

`buildReport()` returns this structure. For new code, prefer `ValidationResult` from `validate()`.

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
