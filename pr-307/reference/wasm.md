> For AI agents: the complete documentation index is available at /imferno/pr-307/llms.txt, the full documentation bundle is available at /imferno/pr-307/llms-full.txt.

# WASM API

## Install

```bash
npm install @imferno/wasm
```

ESM module powered by WebAssembly. Use it in any browser or bundler. All functions are **async**.

`@imferno/wasm` has no filesystem access. You read the package's XML files
yourself (from a server, a file input, storage) and pass their text in.
Given only the XML, it checks the XML. To check the MXF Track Files too, also
pass each file of the package as `{ size, read(offset, length) }`, a file
it can read by random access (see [With the package files](#with-the-package-files)).
The playground on this site does that: you pick or drop the package folder,
the browser gives the page access to its files, and a worker passes them in.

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

// Validation results: critical findings first, then errors. Both make
// isCompliant false; warnings and info do not.
const { validation } = result;
if (!validation.isCompliant) {
  for (const issue of [...validation.critical, ...validation.errors]) {
    console.error(issue.severity, issue.code, issue.message);
  }
}

// Pretty-print the validation report
console.log(await formatReport(result));
```

### Deciding on a delivery

`isCompliant` covers only what was checked. Given XML only, the MXF Track
Files are not read, so `isFullyValidated` is `false` even for a compliant
package. To accept a delivery, check both, and `isFullyValidated` first:

```typescript
const { validation } = result;

if (!validation.isFullyValidated) {
  // A finding in the report says which part was not checked.
  throw new Error('package not fully validated');
}
if (!validation.isCompliant) {
  const problems = [...validation.critical, ...validation.errors];
  throw new Error(problems.map((i) => `${i.code}: ${i.message}`).join('\n'));
}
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
file (at most 64 MiB per file, in at most 10 000 reads; for an MXF file larger than 64 MiB the item-by-item essence scans are left out); the hashes too, unless `skipHashes`. The
result then also has `reads` (what was read of each file), `mxf` (the
outline of each MXF Track File the checks read) and `mxfErrors`. File names
are paths relative to one folder (`MyPackage/ASSETMAP.xml`), the same in
both maps. The build without the MXF checks (the docs site's main-thread
build) rejects `files`.

```typescript
const result = await validatePackage(xml, files, { skipHashes: true });
```

In a browser, `read` must be synchronous, so run it in a module worker,
where `FileReaderSync` is available. The page lets the user pick the
package folder and hands the `File` objects to the worker:

```typescript
// page
const input = document.querySelector<HTMLInputElement>('input[type=file][webkitdirectory]')!;
const worker = new Worker(new URL('./validate-worker.ts', import.meta.url), { type: 'module' });

input.addEventListener('change', async () => {
  const picked = [...input.files!];
  // Keys are paths below the picked folder: "MyPackage/ASSETMAP.xml"
  const files = Object.fromEntries(picked.map((f) => [f.webkitRelativePath, f]));
  const xml = Object.fromEntries(
    await Promise.all(
      picked
        .filter((f) => f.name.toLowerCase().endsWith('.xml'))
        .map(async (f) => [f.webkitRelativePath, await f.text()]),
    ),
  );
  worker.postMessage({ xml, files });
});
worker.onmessage = (e) => console.log(e.data.validation);
```

```typescript
// validate-worker.ts
import { validatePackage, type PackageFile } from '@imferno/wasm';

self.onmessage = async (e: MessageEvent<{ xml: Record<string, string>; files: Record<string, File> }>) => {
  const reader = new FileReaderSync();
  const files: Record<string, PackageFile> = {};
  for (const [path, file] of Object.entries(e.data.files)) {
    files[path] = {
      size: file.size,
      read: (offset, length) =>
        new Uint8Array(reader.readAsArrayBuffer(file.slice(offset, offset + length))),
    };
  }
  self.postMessage(await validatePackage(e.data.xml, files, { skipHashes: true }));
};
```

Without `skipHashes`, every file is read whole to verify its hash.

### Options

```typescript
const result = await validatePackage(xml, null, {
  coreSpec: 'v2020',
  app2eSpec: 'v2023',
  rules: {
    'ST2067-21:2023/AppIdMismatch': 'error',
    'IMFERNO:Package/UnreferencedAsset': 'off',
  },
});
```

| Option | Type | Default | Description |
| - | - | - | - |
| `coreSpec` | `"auto" \| "v2013" \| "v2016" \| "v2020"` | `"auto"` | Core constraints spec version |
| `cplSpec` | `"auto" \| "v2013" \| "v2016" \| "v2020"` | `"auto"` | Composition Playlist (ST 2067-3) edition |
| `iabSpec` | `"auto" \| "v2019" \| "v2021" \| "v2026"` | `"auto"` | IAB plug-in (ST 2067-201) edition |
| `app2eSpec` | `"auto" \| "none" \| "v2014" \| "v2016" \| "v2020" \| "v2023" \| "v2026"` | `"auto"` | Application #2E (ST 2067-21) edition |
| `rules` | `Record<string, string>` | `{}` | ESLint-style severity overrides |
| `aggregateRepeats` | `boolean` | `false` | Collapse repeated identical findings into one issue |
| `skipHashes`, `skipDiskChecks` | `boolean` | `false` | With `files` only: skip hashing, or every file check (the result then carries `IMFERNO:Package/DiskChecksNotRun`) |
| `with` | `Array<Record<string, string>>` | none | `validatePackage` only. Packages this one depends on, such as the original package of a supplemental package, as file maps like `xml`. See [Supplemental packages](/imferno/pr-307/guide/packages.md#supplemental-packages). A package that cannot be parsed rejects |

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
`validateDocument`, a document whose root element is none of the seven is not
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

## `validateTimedText`

Validate a timed text (TTML, IMSC) document on its own, not in a Timed Text
Track File. It gets the checks a Track File's document gets, with the same
rule codes, under the ST 2067-2 edition that cites its IMSC version.

```typescript
import { validateTimedText } from '@imferno/wasm';

const result = await validateTimedText(ttml, { 'img/1.png': pngBytes }, { imsc: '1.1', imscProfile: 'image' });
console.log(result.timedText); // { imsc: '1.1', imscFrom: 'option', profile: 'image', ... }
```

`images` maps each image's path relative to the document to its bytes;
`null` when they are not given, and then they are not checked. Without
`imsc` and `imscProfile` the document's own profile signalling is read; when
it names no version, only well-formedness is checked. A document whose only
IMSC designators are 1.0 ones in `ttp:profile` (a processor profile) is
checked as IMSC 1.1, which includes IMSC 1.0, with a
`TimedTextImscVersionAssumed` info notice; `imsc: "1.0"` checks it as IMSC
1.0. A 1.0 designator in `ebuttm:conformsToStandard` claims conformance, so
that document is checked as IMSC 1.0. `validateDocument`
validates a timed text document too, without its images; `imsc` or
`imscProfile` with a document that is not timed text throws. `timedText` holds
the version and profile, where each comes from, and a bounded summary of the
regions and timeline.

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

const result = await validatePackage(xml);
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

See [Configuration](/imferno/pr-307/guide/config.md) for how to use `codes` with rules.

***

## `getVersion`

```typescript
import { getVersion } from '@imferno/wasm';
console.log(await getVersion()); // "2.0.0"
```

***

## `ValidationResult`

Every field name is camelCase: `isCompliant`, `isFullyValidated`, `ruleWarnings`, an issue's `location.cplId` and `context.assetUuid`, and the parsed package (`contentTitle`, `segmentList`, `activeWidth`). Map keys (file names, UUIDs, rule codes in `rules`), rule codes and enum values (`"Error"`, `"matches_nothing"`) keep their spelling. The CLI's `--format json` keeps the Rust field names (`is_compliant`); see [JSON field names](/imferno/pr-307/reference/cli.md#json-field-names). `formatReport` and `toSarif` take the result as returned.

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
