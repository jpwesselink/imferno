> For AI agents: the complete documentation index is available at /imferno/pr-303/llms.txt, the full documentation bundle is available at /imferno/pr-303/llms-full.txt.

# Quick Start

The shortest way to validate a package needs no install step, only Node.js:

```bash
npx imferno validate ./my-package
```

npx fetches the `imferno` CLI with the prebuilt binary for your platform and runs it. The other routes follow.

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

See the [CLI Reference](/imferno/pr-303/reference/cli.md) for all commands and options.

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

For a package in S3, read its XML with `read` and a `Storage`, then validate
it the same way. `StorageUri` accepts `file://` URIs, bare paths and, with the
`aws-s3` feature, `s3://bucket/prefix/`. Only the XML is read from S3, not the
MXF Track Files, so the result is not fully validated (`is_fully_validated`
is `false`):

```toml
[dependencies]
imferno-core = { version = "3", features = ["aws-s3"] }
```

```rust
use imferno_core::package::{read, validate_package, ValidationOptions};
use imferno_core::storage::{s3::S3Storage, StorageUri};

let uri = StorageUri::parse("s3://my-bucket/path/to/imp/")?;
let storage = S3Storage::from_default()?; // FsStorage::new() for a local path
let files = read(&uri, &storage)?;
let result = validate_package(files, &ValidationOptions::default());

let validation = &result.validation;
for issue in validation.critical.iter().chain(&validation.errors) {
    eprintln!("[{}] {} — {}", issue.severity, issue.code, issue.message);
}
```

See the [Rust API Reference](/imferno/pr-303/reference/rust.md) for the full API surface.

### WASM

```bash
npm install @imferno/wasm
```

ESM module powered by WebAssembly. Use it in any browser or bundler. All WASM functions are **async**.

`@imferno/wasm` has no filesystem access: you fetch the package's XML files and pass their text in. Given only the XML, the MXF Track Files are not checked and the result is not fully validated. To check them too, pass each file as `{ size, read(offset, length) }`; see [With the package files](/imferno/pr-303/reference/wasm.md#with-the-package-files). The playground on this site works that way: the browser gives it access to the package folder you pick.

```javascript
import { validatePackage, formatReport } from '@imferno/wasm';

const base = 'https://example.com/packages/my-imp/';
const names = ['ASSETMAP.xml', 'VOLINDEX.xml', 'PKL_abc.xml', 'CPL_def.xml'];

const xml = {};
for (const name of names) {
    xml[name] = await (await fetch(base + name)).text();
}

const result = await validatePackage(xml);

// Pretty-print the validation report
console.log(await formatReport(result));

// Check programmatically: critical findings first, then errors
const { validation } = result;
if (!validation.isCompliant) {
    for (const issue of [...validation.critical, ...validation.errors]) {
        console.error(issue.severity, issue.code, issue.message);
    }
}
```

See the [WASM API Reference](/imferno/pr-303/reference/wasm.md) for the full API surface.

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

// Check programmatically: critical findings first, then errors
const { validation } = result;
if (!validation.isCompliant) {
    for (const issue of [...validation.critical, ...validation.errors]) {
        console.error(issue.severity, issue.code, issue.message);
    }
}
```

`validatePackage({ path })` hashes every file and blocks the event loop until it is done. In a server, use `validatePackageAsync`, which takes the same arguments and returns a Promise:

```javascript
import { validatePackageAsync } from '@imferno/node';

const { validation } = await validatePackageAsync({ path: './my-imp' });

// Accept a delivery only when it is fully validated and compliant
const ok = validation.isFullyValidated && validation.isCompliant;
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

See the [Node.js API Reference](/imferno/pr-303/reference/node.md) for the full API surface.
