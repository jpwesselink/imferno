> For AI agents: the complete documentation index is available at /imferno/pr-255/llms.txt, the full documentation bundle is available at /imferno/pr-255/llms-full.txt.

# Node.js API

## Install

```bash
npm install @imferno/node
```

Native bindings via NAPI. Provides filesystem access for path-based validation. Functions are **synchronous**; `validatePackage` also has `validatePackageAsync`, which returns a Promise (see [Async variant](#async-variant)).

***

## `validatePackage`

Parse and validate an IMF package in one call. This is the **recommended entry point** for a package. `validatePackage(input, options?)` takes one of:

- `{ path }`: a package directory on disk.
- `{ uri }`: a `file://` URI, a bare path, or an `s3://bucket/prefix/` URI (the prebuilt npm binary ships with S3 support enabled).
- A filename-to-string map of the package's XML files (no filesystem access).

```javascript
import { validatePackage, formatReport } from '@imferno/node';

// Local FS path
const result = validatePackage({ path: './my-imp' });

// URI form (filesystem or, with aws-s3, S3)
const result2 = validatePackage({ uri: 's3://my-bucket/path/to/imp/' });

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
import { validatePackage } from '@imferno/node';

const result = validatePackage({
  'VOLINDEX.xml': volindexXml,
  'ASSETMAP.xml': assetmapXml,
  'PKL.xml': pklXml,
  'CPL.xml': cplXml,
});
```

### S3 input

`validatePackage({ uri })` accepts `s3://bucket/prefix/` URIs out
of the box. The prebuilt `@imferno/node` binaries on npm include the
`aws-s3` feature for every supported platform — no rebuild required.

`S3Storage` uses the **default AWS credential chain**:

1. `AWS_ACCESS_KEY_ID` / `AWS_SECRET_ACCESS_KEY` / `AWS_SESSION_TOKEN` env
2. `~/.aws/credentials` profile (set `AWS_PROFILE` to pick one)
3. EC2 / ECS / EKS instance metadata service (IMDSv2)

Only the XML is read from S3: asset presence, size and hash checks and MXF
header checks do not run, the result says so with an
`IMFERNO:Package/DiskChecksNotRun` info notice, and `isFullyValidated` is
`false`. The same holds for `skipDiskChecks` and for XML given in memory,
which reads no files at all.

### Async variant

`validatePackage({ path })` and `validatePackage({ uri })` hash every asset
(several at a time, like the CLI) and block the event loop until done.
`validatePackageAsync` takes the same arguments, does the same work on the
libuv thread pool, and returns a Promise of the same result; where
`validatePackage` throws (invalid options, unreadable input), the Promise
rejects.

Each running `validatePackageAsync` call holds one libuv worker thread for its whole run
(the hashing itself runs on imferno's own threads). The pool has 4 workers
by default and is shared with `fs`, `dns.lookup`, `crypto` and `zlib`, so
more than a few concurrent validations queue each other and that I/O. To
run more at once, raise the pool size before Node starts it, e.g.
`UV_THREADPOOL_SIZE=16 node app.js` (max 1024).

```javascript
import { validatePackageAsync } from '@imferno/node';

const result = await validatePackageAsync({ path: './my-imp' });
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
const result = validatePackage({ path: './my-imp' }, {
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

| Option             | Type                                                                      | Default       | Description                                                                                                                                                                                                                                                                                                 |
| ------------------ | ------------------------------------------------------------------------- | ------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `coreSpec`         | `"auto" \| "v2013" \| "v2016" \| "v2020"`                                 | `"auto"`      | Core constraints spec version                                                                                                                                                                                                                                                                               |
| `cplSpec`          | `"auto" \| "v2013" \| "v2016" \| "v2020"`                                 | `"auto"`      | Composition Playlist (ST 2067-3) edition                                                                                                                                                                                                                                                                    |
| `iabSpec`          | `"auto" \| "v2019" \| "v2021" \| "v2026"`                                 | `"auto"`      | IAB plug-in (ST 2067-201) edition                                                                                                                                                                                                                                                                           |
| `app2eSpec`        | `"auto" \| "none" \| "v2014" \| "v2016" \| "v2020" \| "v2023" \| "v2026"` | `"auto"`      | Application #2E (ST 2067-21) edition                                                                                                                                                                                                                                                                        |
| `skipDiskChecks`   | `boolean`                                                                 | `false`       | Skip every disk read: asset existence, size and hash checks and MXF header checks (`{ path }` / `{ uri }` input only). The result then carries `IMFERNO:Package/DiskChecksNotRun` and `isFullyValidated` is `false`                                                                                         |
| `skipHashes`       | `boolean`                                                                 | `false`       | Skip hashing the assets against the PKL; existence and size are still checked (`{ path }` / `{ uri }` input only)                                                                                                                                                                                           |
| `aggregateRepeats` | `boolean`                                                                 | `false`       | Collapse repeated identical findings into one issue                                                                                                                                                                                                                                                         |
| `rules`            | `Record<string, string>`                                                  | `{}`          | ESLint-style severity overrides                                                                                                                                                                                                                                                                             |
| `with`             | `Array<string \| Record<string, string>>`                                 | none          | `validatePackage` only. Packages this one depends on, such as the original package of a supplemental package: package directories, or file maps as `validatePackage` takes them. See [Supplemental packages](/imferno/pr-255/guide/packages.md#supplemental-packages). A package that cannot be read throws |
| `credentials`      | `S3Credentials \| null`                                                   | default chain | Explicit S3 credentials (`{ uri }` input only)                                                                                                                                                                                                                                                              |

`validatePackage({ path })` and `validatePackage({ uri })` verify asset
hashes by default, like the CLI; hashing reads every asset and blocks until
done (use [`validatePackageAsync`](#async-variant) to keep the event loop
running). Options
are checked strictly, in `@imferno/node` and `@imferno/wasm` alike: a key
the function does not accept, or a value of the wrong type
(`coreSpec: 2016`), throws. `null` (and `undefined`) means not set for
every option in the table, also one the function does not take:
`{ skipHashes: null }` is accepted for XML in memory too. A key that is not an
option throws even as `null`, so a typo like `{ skipHash: null }` is caught.

***

## `validateDocument`

Validate one document on its own: an Asset Map, Packing List, Composition
Playlist, Volume Index, Output Profile List or Sidecar Composition Map. Its
type is told from the local name of its root element. `input` is the XML
text, or `{ path }` of the file.

```javascript
import { validateDocument, validateCpl } from '@imferno/node';

const result = validateDocument({ path: './my-imp/CPL_def.xml' });
console.log(result.document); // { kind: 'cpl', name: 'CPL_def.xml' }

const cpl = validateCpl(cplXml);
```

`validateAssetMap`, `validatePkl`, `validateCpl`, `validateVolIndex`,
`validateOpl` and `validateScm` take one type, and validate the document as
that type also when its root element is another: an
`IMFERNO:Package/DocumentTypeMismatch` error says what the root element is,
and the schema and reader of that type report what is wrong with it (a CPL
whose root element is misnamed still gets its CPL findings). For
`validateDocument`, a document whose root element is none of the six is not
validated: the result holds one critical `IMFERNO:Package/ParseError` finding
that says what it is. Neither is thrown. A file that cannot be read, is not
UTF-8 (UTF-16 with or without a byte order mark included), or is over 64 MiB
throws. A document is given as its text or `{ path }`; `validatePackage({ uri
})` validates a package, and throws for a `file://` URI that names a file.

The document's schema and its own rules are checked: its structure, its
Ids, the Asset Map paths, its signature, the edition it follows. What needs
the rest of the package is not: the references between the Asset Map, the
Packing Lists and the CPLs, the Track Files a CPL uses, presence, size and
hashes, and the MXF checks. Findings about documents that are not there are
not reported. The result says so with an `IMFERNO:Package/PackageChecksNotRun`
info notice, and `isFullyValidated` is `false`, also when the notice is
switched off. The package in the result holds just that document.

Options: `coreSpec`, `cplSpec`, `iabSpec`, `app2eSpec`, `rules` and
`aggregateRepeats`. `with`, `skipDiskChecks`, `skipHashes` and `credentials`
throw.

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

## `formatReport`

Pretty-print a `ValidationResult` as a human-readable string. Same output as `imferno validate` on the CLI.

```javascript
import { validatePackage, formatReport } from '@imferno/node';

const result = validatePackage({ path: './my-imp' });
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

See [Configuration](/imferno/pr-255/guide/config.md) for how to use `codes` with rules.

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
