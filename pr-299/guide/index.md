> For AI agents: the complete documentation index is available at /imferno/pr-299/llms.txt, the full documentation bundle is available at /imferno/pr-299/llms-full.txt.

# Introduction

**imferno** is a Rust library for working with IMF (Interoperable Master Format) packages. It parses, validates and inspects IMPs (IMF packages).

## What is IMF?

IMF (Interoperable Master Format) is a family of SMPTE standards, ST 2067, for the interchange of finished audiovisual masters. An IMP (Interoperable Master Package) is a Packing List and the assets it lists. It is delivered on a volume, usually a folder, which can hold more than one IMP:

- **ASSETMAP.xml** and **VOLINDEX.xml** (ST 429-9): the volume's index. The Asset Map gives every asset's UUID and path.
- **PKL** (Packing List): the hash, size and type of every asset in the IMP.
- **CPL** (Composition Playlist, ST 2067-3): the timeline of one version, saying which parts of which track files play when.
- **MXF track files**: the essence. Picture, audio and timed text (IMSC), and also immersive audio (IAB) and data (ISXD). The Application, such as ST 2067-21 (Application #2E), sets which codecs and parameters are allowed.
- Optional: an **OPL** (Output Profile List, ST 2067-100), which describes how to make an output from a CPL, and **sidecar assets** listed in a Sidecar Composition Map (ST 2067-9).

IMF and DCP (Digital Cinema Package) are separate SMPTE families: DCP is for distribution to cinemas, IMF for the interchange of masters. IMF reuses some D-Cinema standards, such as the ST 429-9 Asset Map. One IMF package can carry several versions of a title (languages, territories, edits) as separate CPLs that share track files, and a supplemental package can add a version without repeating the essence.

## What imferno does

- Parses the Asset Map, Volume Index, Packing Lists, CPLs, OPLs and Sidecar Composition Maps, and the header metadata of MXF track files
- Validates them, edition by edition, against:

  - the Core Constraints (ST 2067-2), the Composition Playlist (ST 2067-3) and the Essence Component (ST 2067-5)
  - the Asset Map and Volume Index (ST 429-9) and the Packing List (ST 429-8, or the ST 2067-2 Packing List from 2016)
  - Applications #2 (ST 2067-20), #2E (ST 2067-21) and #5 ACES (ST 2067-50, with ST 2065-5)
  - the plug-ins for IAB (ST 2067-201), ISXD (ST 2067-202), S-ADM (ST 2067-203) and ADM (ST 2067-204) audio and data
  - Output Profile Lists (ST 2067-100, with the macros of ST 2067-101, -102 and -103) and Sidecar Composition Maps (ST 2067-9)
  - the MXF header metadata of track files (ST 377-1, ST 377-4)

  [Standards](/imferno/pr-299/reference/standards.md) shows, per standard and edition, how many of its requirements imferno checks, which it does not check yet, and which no software can check from the files; each standard links to its own page, with its requirement list where there is one.
- Inspects track composition, language tags and Applications
- Exports structured JSON reports with full type definitions
- Available as a Rust crate, a CLI, a Node.js module and a WebAssembly module; `@imferno/schema` describes the JSON they emit

## Ecosystem

The engine is written once, in Rust (`imferno-core`), and the same engine
runs as a command-line tool, a Rust library, a Node.js module and a
WebAssembly module. Pick the package that matches where your code runs.

### Rust

The source of truth. Use these directly when your application is itself in
Rust, or when you want to embed validation in another native tool.

| Crate | When to reach for it |
| - | - |
| [`imferno-core`](https://crates.io/crates/imferno-core) | Library — call from any Rust app: parse, validate, inspect, generate JSON reports. The `Storage` trait lets you point it at local FS or S3 (with the `aws-s3` feature). |
| [`imferno`](https://crates.io/crates/imferno) | Command-line tool installable via `cargo install imferno`. Same code as the npm CLI, just built from source on your machine. |

### Node.js

For server-side validation pipelines, ingest gates, CI hooks, and CLI use.
NAPI gives you native speed without a child-process boundary.

| Package | When to reach for it |
| - | - |
| [`imferno`](https://www.npmjs.com/package/imferno) (npm) | The CLI with prebuilt binaries for Linux, macOS and Windows on x64 and arm64. `npx imferno validate ./my-package` runs it without an install step; `npm install -g imferno` installs it. For CI and shell scripts without a Rust toolchain. |
| [`@imferno/node`](https://www.npmjs.com/package/@imferno/node) | Native NAPI bindings - call `validatePackage` (a directory, a URI or XML in memory) or `validateDocument` (one document) from JS/TS in-process. Filesystem access, hash verification, S3 input (with the `aws-s3` build). The fastest way to validate from a Node server. |

### Browser / WebAssembly

Anywhere JS runs and you can't load a native binary — browsers, edge runtimes,
bundlers, sandboxed serverless platforms.

| Package | When to reach for it |
| - | - |
| [`@imferno/wasm`](https://www.npmjs.com/package/@imferno/wasm) | WebAssembly build of the same engine. It has no filesystem access: callers fetch the XML files themselves and hand them to `validatePackage(xml)`, or one document to `validateDocument(xml)`. To check the MXF Track Files too, they also pass each file of the package for random access (`{ size, read(offset, length) }`). The playground on this site does that with the package folder you pick in the browser. |

### Schemas (runtime-agnostic)

| Package | When to reach for it |
| - | - |
| [`@imferno/schema`](https://www.npmjs.com/package/@imferno/schema) | JSON Schema definitions for every type the engine emits — `ValidationReport`, `Imferno`, CPL, AssetMap, PKL, etc. Use to type-check imferno's output in any language with a JSON Schema validator. |

### How they relate

```
                     ┌──────────────────┐
                     │   imferno-core   │   Rust crate — engine
                     │   (parser +      │   (parses XML, validates,
                     │    validators)   │    storage trait)
                     └────────┬─────────┘
                              │ used directly from Rust, or through:
            ┌─────────────────┼─────────────────┐
            ▼                 ▼                 ▼
       imferno CLI       @imferno/node      @imferno/wasm
       (cargo install     (NAPI bindings,    (WASM bindings,
        or npm install     in-process JS)     browser/edge)
        for binaries)
```

Rust code calls `imferno-core` itself; the other three are built from it.

`@imferno/schema` describes the JSON these all emit, so consumers can
validate `imferno`'s output without depending on any of them.

## Standards coverage

The standards imferno checks, the editions it knows and what it does not check are listed in one table: [Standards](/imferno/pr-299/reference/standards.md).

## Why Rust?

The same Rust code is built as the CLI for Linux, macOS and Windows, as a
native Node.js module with [napi-rs](https://napi.rs), and as WebAssembly
with [`wasm-bindgen`](https://wasm-bindgen.github.io/wasm-bindgen/), so every
runtime runs the same checks.
