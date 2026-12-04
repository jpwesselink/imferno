> For AI agents: the complete documentation index is available at /imferno/pr-216/llms.txt, the full documentation bundle is available at /imferno/pr-216/llms-full.txt.

# Validation

## What a result tells you

Every validation gives you a verdict and a list of findings.

The verdict answers three questions:

- **Compliant?** Yes when there are no critical findings and no errors. This is the answer that matters when you deliver a package.
- **Playable?** Yes when there are no critical findings. A package can be playable and still not compliant.
- **Fully validated?** No when part of the package could not be checked, so the other two answers cover only what was checked. The summary then reads `valid, not fully validated`.

Each finding has a severity:

| Severity   | What it means for a delivery                                     | What to do                   |
| ---------- | ---------------------------------------------------------------- | ---------------------------- |
| `critical` | The package is broken: it cannot be played or loaded as it is.   | Fix before delivery.         |
| `error`    | The package breaks a rule of a standard, so it is not compliant. | Fix before delivery.         |
| `warning`  | Allowed, but likely to cause trouble or not what you meant.      | Read it and decide.          |
| `info`     | A note, for example that some checks did not run.                | Read it once; no fix needed. |

Start with the critical findings and errors, at the location each one gives. If the package is not fully validated, look for the notice that says which part was skipped. You can change the severity of a rule, or switch it off, in the [configuration](/imferno/pr-216/guide/config.md).

In the API the verdict is three flags on the report: `isCompliant` (`false` when `critical` or `errors` is non-empty), `isPlayable` (`false` when `critical` is non-empty) and `isFullyValidated`. These are the JavaScript names; Rust and the CLI's JSON spell them `is_compliant`, `is_playable` and `is_fully_validated`. `isFullyValidated` is `false` when, for example, an ST 2067-203 S-ADM Extension Sequence was not validated (`IMFERNO:Cpl/ExtensionSequenceNotValidated`), a package or document failed to parse (`ParseError`, `PklParseError`, `XmlAssetParseError`), a CPL could not be read (`IMFERNO:Package/CplUnparseable`), or the MXF Track Files were not read (`IMFERNO:Package/DiskChecksNotRun`, `IMFERNO:Mxf/EssenceChecksNotRun`). SARIF carries it as `isFullyValidated`. Switching such a finding `off` with a rule override hides the message but keeps the flag `false`.

## Where a finding is

The `location` of a finding says where it is, as precisely as imferno knows:

| Field                                 | Meaning                                                                                                                                                                                                                                                                                                    |
| ------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `file`                                | The file in the package, relative to its root: the CPL, Packing List, Asset Map, Volume Index, OPL, SCM or MXF track file.                                                                                                                                                                                 |
| `line`, `column`                      | Line and column (1-based) of the element's start tag in an XML file.                                                                                                                                                                                                                                       |
| `path`                                | Element path in the XML file, by local names, with `[n]` for the n-th of several elements of one name: `CompositionPlaylist/LocaleList/Locale[1]/RegionList/Region[1]`. In an MXF file, the header metadata set the finding is about, by its class: `CDCIDescriptor`, `AudioChannelLabelSubDescriptor[2]`. |
| `offset`                              | Byte offset in an MXF file of what the finding is about: the key of the header metadata set, partition pack, index table segment, essence item or Random Index Pack. When the set cannot be found in the file, the start of the header metadata.                                                           |
| `cplId`, `cplFilename`, `cplTitle`    | The CPL the finding is about.                                                                                                                                                                                                                                                                              |
| `segment`, `sequenceId`, `resourceId` | The place in the composition: the Segment (0-based), the Sequence Id, and the Resource (0-based index or Id).                                                                                                                                                                                              |

These are the JavaScript names; Rust and the CLI's JSON spell them in snake_case (`cpl_id`, `sequence_id`).

The CLI and the playground print it as one line under the message:

```
error   Locale 1 has region '!!', which is not a valid region code.
        at CPL_41a2a2c7-7a6b-4d09-b42a-1be5c2bd8ce5.xml:227:35 · CompositionPlaylist/LocaleList/Locale[1]/RegionList/Region[1]
```

A finding in an MXF file names the byte, and the set when it is about one:

```
error   This audio track file is 16-bit; IMF requires 24-bit audio.
        at audio.mxf @ byte 52100 · WAVEPCMDescriptor
```

In the playground, that place opens the file in the file browser with the part of its outline that holds the byte. SARIF gives the offset as the `byteOffset` of the result's `region`.

## What gets checked

- **Package structure**: the Asset Map, Volume Index and Packing Lists (ST 429-9, ST 429-8, ST 2067-2): every asset present, sizes as declared, UUIDs that resolve and are unique, Basic Map Profile v2 paths.
- **Documents**: CPLs, OPLs and Sidecar Composition Maps against their XML schemas; CPLs against ST 2067-3 and the ST 2067-2 Core Constraints; OPLs against ST 2067-100 and the image and audio macros of ST 2067-101, ST 2067-102 and ST 2067-103.
- **MXF track files**: the header metadata of each track file (ST 377-1, ST 377-4, ST 2067-2, ST 2067-5): partitions, operational pattern, essence descriptors and audio labels, and whether they match the CPL.
- **Applications and plug-ins**: Application #2 (ST 2067-20), Application #2E (ST 2067-21), Application #5 ACES (ST 2067-50 with ST 2065-5, on the CPL and header metadata only), IAB (ST 2067-201), ISXD (ST 2067-202), and in part the S-ADM (ST 2067-203) and ADM (ST 2067-204) audio plug-ins.
- **Signatures**: the XML signatures of Packing Lists, CPLs and Sidecar Composition Maps (the digest of the document, the RSA signature value, the Signer, the certificate chain in KeyInfo), and the signer's certificates against the ST 430-2 certificate profile.
- **Hashes**: SHA-1/SHA-256 of every asset against its Packing List. On by default for a package on local disk in the CLI, the Rust API and `@imferno/node`'s `validatePath` / `validateUri`; turn it off with `--skip-hashes` / `skip_hashes` / `skipHashes`.

How much of each standard is checked, per edition, is on [Standards](/imferno/pr-216/reference/standards.md).

## What is not checked

- **The browser playground reads parts of the MXF files.** Given the package folder with its MXF files, it checks asset presence and size and the MXF header metadata, partitions, index tables and Random Index Pack, reading only those parts of each file (at most 64 MiB of a file). The scans of the essence item by item are left out for an MXF file over 64 MiB, and the report says so with an `IMFERNO:Mxf/EssenceChecksNotRun` notice. Hashes are verified only with "Verify hashes", which reads every file whole. Given XML files without an Asset Map, or a bundled sample, only the XML is checked and the report is not fully validated (`IMFERNO:Package/DiskChecksNotRun`).
- **Without the package files the validation is partial.** Presence, size, hash and MXF header checks need the package files. When they do not run, the report carries an `IMFERNO:Package/DiskChecksNotRun` info notice that says why, and `isFullyValidated` is `false`. This happens for:

  - S3 input (`s3://`): only the XML is fetched, the MXF files are not downloaded.
  - In-memory XML: plain file names in the Rust API, and `validate` / `buildReport` in `@imferno/node` and `@imferno/wasm`, which take XML strings only.
  - Disk checks turned off with `--skip-disk-checks` / `skip_disk_checks` / `skipDiskChecks`. You asked for it, but the result is still partial, so the notice is given here too.

  Switching the notice off (`"DiskChecksNotRun": "off"`) hides it, but `isFullyValidated` stays `false`. To validate in full, run imferno on a local copy of the package folder, or drop the folder with its MXF files into the playground.
- **A verified signature does not mean the signer is trusted.** It shows that the document has not changed since it was signed and that its certificates are consistent with each other. Whether the root certificate is one you trust, and whether a certificate was revoked, cannot be seen in the files and is not checked.
- **Essence is not decoded.** Only the MXF header metadata is read; pictures and sound are not checked.
- **OPL macros of other specifications**, and whether the macros fit the essence they are applied to, are not checked. Such an OPL is reported as not fully validated (`IMFERNO:Package/OplNotFullyValidated`).

## Untrusted packages

A package is untrusted input. How imferno keeps validation inside the package, and the risk that remains, is on [Security](/imferno/pr-216/guide/security.md).

## Use it

The CLI ([CLI reference](/imferno/pr-216/reference/cli.md)):

```sh
imferno validate /path/to/your.imp
imferno validate /path/to/your.imp --format json --exit-zero
```

The second form prints the full report as JSON and always exits 0, for CI jobs that only report. The [exit codes](/imferno/pr-216/reference/cli.md#exit-codes) are the same in every format.

Node.js ([Node.js reference](/imferno/pr-216/reference/node.md)):

```javascript
import { validatePath } from '@imferno/node';

const result = validatePath('./my-imp');
console.log(result.validation.isCompliant);
```

The browser, XML only ([WASM reference](/imferno/pr-216/reference/wasm.md)):

```typescript
import { validate } from '@imferno/wasm';

const result = await validate({ 'ASSETMAP.xml': assetmapXml, 'PKL.xml': pklXml, 'CPL.xml': cplXml });
console.log(result.validation.isCompliant);
```

Rust ([Rust reference](/imferno/pr-216/reference/rust.md)):

```rust
use imferno_core::package::{validate, read_dir, ValidationOptions};

let result = validate(read_dir("/path/to/your.imp")?, &ValidationOptions::default());
println!("{}", result.validation.summary());
```

## Rule codes

Every finding names the rule it comes from, such as `ST2067-2/FileNotFound`; the list of all rules is under [All rule codes](/imferno/pr-216/reference/codes.md).
