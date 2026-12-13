# imferno

SMPTE ST 2067 IMF parser and validator for Rust, Node.js, and the browser.

## Packages

### Rust crates (crates.io)

| Crate | Description |
|---|---|
| [`imferno-core`](https://crates.io/crates/imferno-core) | All parsing and validation logic |
| [`imferno`](https://crates.io/crates/imferno) | Command-line tool |

### npm packages

| Package | Description |
|---|---|
| [`imferno`](https://www.npmjs.com/package/imferno) | CLI — prebuilt native binaries for all platforms |
| [`@imferno/wasm`](https://www.npmjs.com/package/@imferno/wasm) | WebAssembly bindings for JS/TS |
| [`@imferno/node`](https://www.npmjs.com/package/@imferno/node) | Native Node.js bindings (filesystem + hash verification) |
| [`@imferno/schema`](https://www.npmjs.com/package/@imferno/schema) | JSON Schema definitions for all IMF types |

Platform binaries (installed automatically via `imferno`):

| Package | Platform |
|---|---|
| `@imferno/linux-x64-gnu` | Linux x64 |
| `@imferno/linux-arm64-gnu` | Linux ARM64 |
| `@imferno/darwin-x64` | macOS x64 |
| `@imferno/darwin-arm64` | macOS ARM64 |
| `@imferno/win32-x64-msvc` | Windows x64 |
| `@imferno/win32-arm64-msvc` | Windows ARM64 |

## Install

```bash
# CLI via npm
npm install -g imferno

# WASM bindings (browser + Node.js)
npm install @imferno/wasm

# Native Node.js bindings (filesystem access, hash verification)
npm install @imferno/node

# JSON schemas for validating imferno output
npm install @imferno/schema

# Rust crate
cargo add imferno-core
```

## Usage

### CLI

```bash
# Validate an IMF package (hashes verified by default)
imferno validate ./my-imp

# JSON output
imferno validate ./my-imp --format json

# Skip hash verification for faster validation
imferno validate ./my-imp --skip-hashes

# Override rule severity
imferno validate ./my-imp --rule SegmentDuration=off

# Validate one document on its own (type told from its root element)
imferno validate ./my-imp/CPL_def.xml
```

### Node.js (native bindings)

```javascript
import { validatePackage, formatReport } from '@imferno/node';

const result = validatePackage({ path: './my-imp' });
console.log(result.validation.isCompliant);
console.log(formatReport(result));
```

### Browser / WASM

```javascript
import { validatePackage, formatReport } from '@imferno/wasm';

const result = await validatePackage({
  'ASSETMAP.xml': assetmapXml,
  'PKL_abc.xml': pklXml,
  'CPL_def.xml': cplXml,
});

console.log(result.validation.isCompliant);
console.log(await formatReport(result));
```

### Rust

```rust
use imferno_core::package::{read_dir, Imferno, ValidationOptions};

let files = read_dir("./my-imp")?;
let result = Imferno::parse_and_validate(files, &ValidationOptions::default());

for issue in &result.errors {
    eprintln!("[{}] {}", issue.code, issue.message);
}
```

### Rust — Storage trait (URI-aware)

The `imferno_core::storage` module abstracts where IMF packages live —
local filesystem (always on) and S3 (behind the `aws-s3` feature flag).
Use `package::read` for cloud-aware reads:

```rust
use imferno_core::package::{read, Imferno};
use imferno_core::storage::{fs::FsStorage, StorageUri};

// Local filesystem (bare paths and file:// URIs both work)
let uri = StorageUri::parse("/path/to/imp")?;
let storage = FsStorage::new();
let files = read(&uri, &storage)?;
let package = Imferno::parse(files)?;
```

S3 (requires `--features aws-s3`):

```rust
use imferno_core::storage::{s3::S3Storage, StorageUri};

let uri = StorageUri::parse("s3://my-bucket/path/to/imp/")?;
let storage = S3Storage::from_default()?;  // uses default AWS credential chain
let files = imferno_core::package::read(&uri, &storage)?;
```

The CLI accepts the same URI forms:

```bash
imferno validate /path/to/imp
imferno validate file:///path/to/imp
imferno validate s3://my-bucket/path/to/imp/
```

## Standards coverage

imferno checks the IMF core standards (ST 2067-2, ST 2067-3), Applications #2 and #2E, the IAB and ISXD plug-ins and, in part, the S-ADM and ADM audio plug-ins.
It also checks the Asset Map, the Packing Lists and the header metadata of MXF track files; it does not decode essence.
No standard is checked completely: the [standards table](https://jpwesselink.github.io/imferno/beta/reference/standards) lists the editions and what is not checked.

## Development

See [CONTRIBUTING.md](CONTRIBUTING.md). MXF test fixtures are stored as GitHub Release assets (not in git). Fetch them before running tests:

```bash
./scripts/fetch-test-data.sh
cargo test --workspace
```

## Docs

https://jpwesselink.github.io/imferno

## Sponsor

If imferno is useful to your workflow, consider [sponsoring the project](https://github.com/sponsors/jpwesselink).

## License

MIT. The font in `crates/imferno-builder/fonts/` is Monoid by Andreas Larsen, also under the MIT License (`crates/imferno-builder/fonts/LICENSE-Monoid.txt`).

imferno compiles in SMPTE XML schemas, the W3C XML Signature schema and the SMPTE Metadata Registers. [THIRD-PARTY-NOTICES](THIRD-PARTY-NOTICES) lists each of these files with its source and licence.
