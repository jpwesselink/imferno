> For AI agents: the complete documentation index is available at /imferno/pr-255/llms.txt, the full documentation bundle is available at /imferno/pr-255/llms-full.txt.

# Introduction

**imferno** is a Rust library for working with IMF (Interoperable Master Format) packages. It parses, validates and inspects IMPs (IMF packages).

## What is IMF?

IMF (Interoperable Master Format) is a family of SMPTE standards, ST 2067, for the interchange of finished audiovisual masters. An IMP (Interoperable Master Package) is a directory containing:

- **ASSETMAP.xml** — the Asset Map (ST 429-9): every asset's UUID and path
- **PKL** (Packing List) — the hash, size and type of every asset
- **CPL** (Composition Playlist) — timeline describing how track files compose a finished piece
- **MXF track files** — the actual essence: video, audio, subtitles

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

  [Standards](/imferno/pr-255/reference/standards.md) shows, per standard and edition, how many of its requirements imferno checks, which it does not check yet, and which no software can check from the files; each standard links to its own page, with its requirement list where there is one.
- Inspects track composition, language tags and Applications
- Exports structured JSON reports with full type definitions
- Available as a native CLI, Rust crate, and WebAssembly module

## Ecosystem

The parsing engine is written once, in Rust (`imferno-core`), and exposed
through every runtime that actually ships in production media stacks. Pick
the package that matches _where your code runs_, not how it's distributed.

### Rust

The source of truth. Use these directly when your application is itself in
Rust, or when you want to embed validation in another native tool.

| Crate                                                   | When to reach for it                                                                                                                                                    |
| ------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [`imferno-core`](https://crates.io/crates/imferno-core) | Library — call from any Rust app: parse, validate, inspect, generate JSON reports. The `Storage` trait lets you point it at local FS or S3 (with the `aws-s3` feature). |
| [`imferno`](https://crates.io/crates/imferno)           | Command-line tool installable via `cargo install imferno`. Same code as the npm CLI, just built from source on your machine.                                            |

### Node.js

For server-side validation pipelines, ingest gates, CI hooks, and CLI use.
NAPI gives you native speed without a child-process boundary.

| Package                                                        | When to reach for it                                                                                                                                                                                                                                                      |
| -------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [`imferno`](https://www.npmjs.com/package/imferno) (npm)       | Drop-in CLI: `npm install -g imferno` ships prebuilt binaries for Linux/macOS/Windows on x64 + arm64. Perfect for CI and shell scripts that don't want a Rust toolchain.                                                                                                  |
| [`@imferno/node`](https://www.npmjs.com/package/@imferno/node) | Native NAPI bindings - call `validatePackage` (a directory, a URI or XML in memory) or `validateDocument` (one document) from JS/TS in-process. Filesystem access, hash verification, S3 input (with the `aws-s3` build). The fastest way to validate from a Node server. |

### Browser / WebAssembly

Anywhere JS runs and you can't load a native binary — browsers, edge runtimes,
bundlers, sandboxed serverless platforms.

| Package                                                        | When to reach for it                                                                                                                                                                                                                                                     |
| -------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| [`@imferno/wasm`](https://www.npmjs.com/package/@imferno/wasm) | Pure-WASM build of the same engine. Pass XML strings in, get a validation report out. No filesystem access (it's a sandboxed runtime), so callers fetch the manifest XMLs themselves and hand them to `validatePackage({})`, or one document to `validateDocument(xml)`. |

### Schemas (runtime-agnostic)

| Package                                                            | When to reach for it                                                                                                                                                                               |
| ------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [`@imferno/schema`](https://www.npmjs.com/package/@imferno/schema) | JSON Schema definitions for every type the engine emits — `ValidationReport`, `Imferno`, CPL, AssetMap, PKL, etc. Use to type-check imferno's output in any language with a JSON Schema validator. |

### How they relate

```
                     ┌──────────────────┐
                     │   imferno-core   │   Rust crate — engine
                     │   (parser +      │   (parses XML, validates,
                     │    validators)   │    storage trait)
                     └────────┬─────────┘
                              │ same code, three doors
            ┌─────────────────┼─────────────────┐
            ▼                 ▼                 ▼
       imferno CLI       @imferno/node      @imferno/wasm
       (cargo install     (NAPI bindings,    (WASM bindings,
        or npm install     in-process JS)     browser/edge)
        for binaries)
```

`@imferno/schema` describes the JSON these all emit, so consumers can
validate `imferno`'s output without depending on any of them.

## Standards coverage

The standards imferno checks, the editions it knows and what it does not check are listed in one table: [Standards](/imferno/pr-255/reference/standards.md).

## Why Rust?

Four reasons Rust fits this particular problem.

**Type safety.** IMF entities — CPL, AssetMap, PKL, sidecar maps — translate
cleanly into Rust structs and enums. The compiler catches mismatches at
build time: when a new spec year adds a field, every consumer site that
needs to handle it stops compiling until you do. Renaming, refactoring, and
extending the parser are operations the type system makes safe instead of
operations a code review has to catch.

**Easy bindings to other languages.** Rust's FFI story is unusually good.
[napi-rs](https://napi.rs) wraps Rust functions as native Node.js modules
with a single `#[napi]` attribute — that's how
[`@imferno/node`](https://www.npmjs.com/package/@imferno/node) exists. The
same pattern applies elsewhere: PyO3 for Python, jni-rs for Java/Kotlin,
csbindgen for C#, UniFFI for Swift/Kotlin. When a user asks for "imferno in
language X", the answer is a binding crate, not a rewrite.

**Easy WASM.** `wasm32-unknown-unknown` is a first-class `rustc` target.
[`wasm-bindgen`](https://wasm-bindgen.github.io/wasm-bindgen/) handles the JS
interop. The same engine ships to browsers, Cloudflare Workers, Vercel
Edge, Deno Deploy — anywhere a sandboxed JS runtime exists — distributed
as [`@imferno/wasm`](https://www.npmjs.com/package/@imferno/wasm).

**Cross-compiled binaries for every platform people actually use.**
`cargo build --target …` (with [`cross`](https://github.com/cross-rs/cross)
for the awkward triples) produces native binaries from a single CI matrix:
Linux x64 / arm64, macOS x64 / arm64 (Intel + Apple Silicon), Windows x64
/ arm64. No per-platform build farms, no Docker-in-Docker tricks, no
cross-toolchain hand-rolling. The CLI ships as a single static binary on
every one of them.
