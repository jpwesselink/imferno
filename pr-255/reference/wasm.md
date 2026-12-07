> For AI agents: the complete documentation index is available at /imferno/pr-255/llms.txt, the full documentation bundle is available at /imferno/pr-255/llms-full.txt.

# WASM API

## Install

```bash
npm install @imferno/wasm
```

ESM module powered by WebAssembly. Use it in any browser or bundler. All functions are **async**.

***

## `validatePackage`

Parse and validate an IMF package in one call. This is the **recommended entry point** for a package.

`validatePackage(xml, files?, options?)`: pass all XML files as a filename-to-string map.

```typescript
import { validatePackage, formatReport } from '@imferno/wasm';

const result = await validatePackage({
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

Without `files`, only the XML is checked: the MXF Track Files are not read,
so the result carries an `IMFERNO:Package/DiskChecksNotRun` notice and
`isFullyValidated` is `false`.

### With the package files

Given `files`, every file of the package (XML and MXF) as
`{ size, read(offset, length) }`, the package is validated as the CLI
validates a package folder. `read` is synchronous and returns a
`Uint8Array`; in a browser worker, `FileReaderSync` over `file.slice()`.
Asset presence and size and the MXF checks run, reading only the
partitions, header metadata, index tables and Random Index Pack of each MXF
file (at most 64 MiB of a file); the hashes too, unless `skipHashes`. The
result then also has `reads` (what was read of each file), `mxf` (the
outline of each MXF Track File the checks read) and `mxfErrors`. File names
are paths relative to one folder (`MyPackage/ASSETMAP.xml`), the same in
both maps. The build without the MXF checks (the docs site's main-thread
build) rejects `files`.

```typescript
const result = await validatePackage(xml, files, { skipHashes: true });
```

### Options

```typescript
const result = await validatePackage(files, null, {
  coreSpec: 'v2020',
  app2eSpec: 'v2023',
  rules: {
    'ST2067-21:2023/AppIdMismatch': 'error',
    'IMFERNO:Package/UnreferencedAsset': 'off',
  },
});
```

| Option                         | Type                                                                      | Default  | Description                                                                                                                                                                                                                                                          |
| ------------------------------ | ------------------------------------------------------------------------- | -------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `coreSpec`                     | `"auto" \| "v2013" \| "v2016" \| "v2020"`                                 | `"auto"` | Core constraints spec version                                                                                                                                                                                                                                        |
| `cplSpec`                      | `"auto" \| "v2013" \| "v2016" \| "v2020"`                                 | `"auto"` | Composition Playlist (ST 2067-3) edition                                                                                                                                                                                                                             |
| `iabSpec`                      | `"auto" \| "v2019" \| "v2021" \| "v2026"`                                 | `"auto"` | IAB plug-in (ST 2067-201) edition                                                                                                                                                                                                                                    |
| `app2eSpec`                    | `"auto" \| "none" \| "v2014" \| "v2016" \| "v2020" \| "v2023" \| "v2026"` | `"auto"` | Application #2E (ST 2067-21) edition                                                                                                                                                                                                                                 |
| `rules`                        | `Record<string, string>`                                                  | `{}`     | ESLint-style severity overrides                                                                                                                                                                                                                                      |
| `aggregateRepeats`             | `boolean`                                                                 | `false`  | Collapse repeated identical findings into one issue                                                                                                                                                                                                                  |
| `skipHashes`, `skipDiskChecks` | `boolean`                                                                 | `false`  | With `files` only: skip hashing, or every file check (the result then carries `IMFERNO:Package/DiskChecksNotRun`)                                                                                                                                                    |
| `with`                         | `Array<Record<string, string>>`                                           | none     | `validatePackage` only. Packages this one depends on, such as the original package of a supplemental package, as file maps like `xml`. See [Supplemental packages](/imferno/pr-255/guide/packages.md#supplemental-packages). A package that cannot be parsed rejects |

***

## `validateDocument`

Validate one document on its own: an Asset Map, Packing List, Composition
Playlist, Volume Index, Output Profile List or Sidecar Composition Map. Its
type is told from the local name of its root element.

```typescript
import { validateDocument, validateCpl } from '@imferno/wasm';

const result = await validateDocument(cplXml);
console.log(result.document); // { kind: 'cpl', name: 'CPL.xml' }

const cpl = await validateCpl(cplXml);
```

`validateAssetMap`, `validatePkl`, `validateCpl`, `validateVolIndex`,
`validateOpl` and `validateScm` take one type, and validate the document as
that type also when its root element is another: an
`IMFERNO:Package/DocumentTypeMismatch` error says what the root element is,
and the schema and reader of that type report what is wrong with it (a CPL
whose root element is misnamed still gets its CPL findings). For
`validateDocument`, a document whose root element is none of the six is not
validated: the result holds one critical `IMFERNO:Package/ParseError` finding
that says what it is. The Promise does not reject for either.

The document's schema and its own rules are checked: its structure, its
Ids, the Asset Map paths, its signature, the edition it follows. What needs
the rest of the package is not: the references between the Asset Map, the
Packing Lists and the CPLs, the Track Files a CPL uses, presence, size and
hashes, and the MXF checks. Findings about documents that are not there are
not reported. The result says so with an `IMFERNO:Package/PackageChecksNotRun`
info notice, and `isFullyValidated` is `false`, also when the notice is
switched off. The package in the result holds just that document.

Options: `coreSpec`, `cplSpec`, `iabSpec`, `app2eSpec`, `rules` and
`aggregateRepeats`; `with` rejects.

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

## `formatReport`

Pretty-print a `ValidationResult` as a human-readable string. Same output as `imferno validate` on the CLI.

```typescript
import { validatePackage, formatReport } from '@imferno/wasm';

const result = await validatePackage(files);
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

See [Configuration](/imferno/pr-255/guide/config.md) for how to use `codes` with rules.

***

## `getVersion`

```typescript
import { getVersion } from '@imferno/wasm';
console.log(await getVersion()); // "2.0.0"
```

***

## `ValidationResult`

Every field name is camelCase: `isCompliant`, `isFullyValidated`, `ruleWarnings`, an issue's `location.cplId` and `context.assetUuid`, and the parsed package (`contentTitle`, `segmentList`, `activeWidth`). Map keys (file names, UUIDs, rule codes in `rules`), rule codes and enum values (`"Error"`, `"matches_nothing"`) keep their spelling. The CLI's `--format json` keeps the Rust field names (`is_compliant`); see [JSON field names](/imferno/pr-255/reference/cli.md#json-field-names). `formatReport` and `toSarif` take the result as returned.

`validatePackage()` and the document functions return this structure:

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
    isFullyValidated: boolean; // false when part of the package was not validated (e.g. S-ADM audio, MXF files not read, one document on its own)
    profile: string;
    timestamp: string;
  };
  // One document validated on its own; absent for a package.
  document?: { kind: 'assetmap' | 'pkl' | 'cpl' | 'volindex' | 'opl' | 'scm'; name: string };
}
```

The `Imferno` type contains `compositionPlaylists`, `packingLists`, `assetMap`, and other parsed IMF package data.
