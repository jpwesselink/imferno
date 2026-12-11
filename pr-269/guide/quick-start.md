> For AI agents: the complete documentation index is available at /imferno/pr-269/llms.txt, the full documentation bundle is available at /imferno/pr-269/llms-full.txt.

# Getting Started

### CLI

```bash
# Install via npm (prebuilt binaries for all platforms)
npm install -g imferno

# Or via Cargo
cargo install imferno
```

```sh
# Validate an IMF package
imferno validate /path/to/your.imp

# JSON output
imferno validate /path/to/your.imp --format json

# Skip hash verification (hashes are verified by default)
imferno validate /path/to/your.imp --skip-hashes

# Override rule severity inline
imferno validate /path/to/your.imp --rule SegmentDuration=off

# Custom rules config
imferno validate /path/to/your.imp --rules-config rules.json

# One document on its own (Asset Map, PKL, CPL, VOLINDEX, OPL or SCM)
imferno validate /path/to/your.imp/CPL_def.xml
```

See the [CLI Reference](/imferno/pr-269/reference/cli.md) for all commands and options.

### Rust

```toml
[dependencies]
imferno-core = "3"
```

```rust
use imferno_core::package::{validate_package, read_dir, ValidationOptions};

let files = read_dir("/path/to/your.imp")?;
let result = validate_package(files, &ValidationOptions::default());

// result.package — full parsed Imferno struct
// result.validation — ValidationReport

if result.validation.is_compliant {
    println!("OK");
} else {
    for issue in &result.validation.critical {
        eprintln!("[critical] {} — {}", issue.code, issue.message);
    }
    for issue in &result.validation.errors {
        eprintln!("[error] {} — {}", issue.code, issue.message);
    }
}
```

For cloud-stored packages, use the URI-aware entry point — accepts `file://`,
bare paths, and (with `--features aws-s3`) `s3://bucket/prefix/`:

```rust
use imferno_core::package::{read, Imferno};
use imferno_core::storage::{fs::FsStorage, StorageUri};

let uri = StorageUri::parse("s3://my-bucket/path/to/imp/")?;
// let storage = FsStorage::new();
// or with the aws-s3 feature:
let storage = imferno_core::storage::s3::S3Storage::from_default()?;
let files = read(&uri, &storage)?;
let package = Imferno::parse(files)?;
```

See the [Rust API Reference](/imferno/pr-269/reference/rust.md) for the full API surface.

### WASM

```bash
npm install @imferno/wasm
```

ESM module powered by WebAssembly. Use it in any browser or bundler. All WASM functions are **async**.

```javascript
import { validatePackage, formatReport } from '@imferno/wasm';

const result = await validatePackage({
    'VOLINDEX.xml': volindexXml,
    'ASSETMAP.xml': assetmapXml,
    'PKL_abc.xml':  pklXml,
    'CPL_def.xml':  cplXml,
});

// Full parsed package
console.log(result.package.compositionPlaylists);

// Pretty-print the validation report
console.log(formatReport(result));

// Check programmatically
if (!result.validation.isCompliant) {
    for (const err of result.validation.errors) {
        console.error(err.code, err.message);
    }
}
```

See the [WASM API Reference](/imferno/pr-269/reference/wasm.md) for the full API surface.

### Node.js

```bash
npm install @imferno/node
```

Native bindings via NAPI — filesystem access, hash verification, and native speed. All Node.js functions are **synchronous**, except `validatePackageAsync`.

```javascript
import { validatePackage, formatReport } from '@imferno/node';

// Local FS path
const result = validatePackage({ path: './my-imp' });

// Or via URI (file://, bare path, or — with aws-s3 build — s3:// URIs)
const result2 = validatePackage({ uri: 's3://my-bucket/path/to/imp/' });

// Full parsed package
console.log(result.package.compositionPlaylists);

// Pretty-print the validation report
console.log(formatReport(result));

// Check programmatically
if (!result.validation.isCompliant) {
    for (const err of result.validation.errors) {
        console.error(err.code, err.message);
    }
}
```

#### Validate from strings

Same API as `@imferno/wasm` — no filesystem access:

```javascript
import { validatePackage, formatReport } from '@imferno/node';

const result = validatePackage({
    'ASSETMAP.xml': assetmapXml,
    'PKL_abc.xml': pklXml,
    'CPL_def.xml': cplXml,
});

console.log(formatReport(result));
```

See the [Node.js API Reference](/imferno/pr-269/reference/node.md) for the full API surface.
