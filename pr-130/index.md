> For AI agents: the complete documentation index is available at /imferno/pr-130/llms.txt, the full documentation bundle is available at /imferno/pr-130/llms-full.txt.

# imferno

[SMPTE ST-2067](https://www.smpte.org/standards/st2067)
for Rust and JavaScript.

Parse and validate IMF packages. CLI, Rust, Node.js, and WebAssembly for the browser.

[### Validates locally

The WebAssembly build validates entirely in the browser. Nothing is uploaded, there is no server and no log of anyone's titles — honoring confidentiality.

](/imferno/pr-130/reference/wasm)[### Strict, and yours to tune

Strict to the SMPTE text by default. Requirements differ per company, so every rule can be set per spec edition to `off`, `info`, `warn`, `error` or `critical`.

](/imferno/pr-130/guide/config)[### Typed output

Every result is typed — Rust, TypeScript, JSON Schema and SARIF. Build your own checks on top without needing imferno, and let agents read the results directly.

](/imferno/pr-130/reference/node)[### Findings you can act on

Each finding names the rule, the spec edition and the clause it was checked against — `ST2067-3:2016:7.2/SegmentDuration` — so people and agents know exactly what to fix.

](/imferno/pr-130/guide/validation)

[$npxNo global install needed. Run the latest version directly.

`npx imferno@latest validate ./my-package`](/imferno/pr-130/reference/cli)[🦀RustInstall the native Rust binary. Offline, no runtime.

`cargo install imferno``imferno validate ./my-package`](/imferno/pr-130/reference/rust)[📦Node.jsNative bindings for server-side pipelines and automation.

`npm install @imferno/node`](/imferno/pr-130/reference/node)[🌐WASMESM module powered by WebAssembly. Use it in any browser or bundler.

`npm install @imferno/wasm`](/imferno/pr-130/reference/wasm)

## Try it in your browser

Validate an IMF package's XML right here — the validator runs entirely in WebAssembly. Nothing leaves your browser.

Loading WebAssembly module…

Or try a public package

Sol LevanteNetflix · 2020UHD24 fpsDolby Vision2× JA audioLoad →MeridianNetflix · 2016UHD59.94 fps5.1 audioTimed textLoad →

XML manifests only (no MXF essence). © Netflix, CC BY 4.0, via [Netflix Open Content](https://opencontent.netflix.com/).

## Standards coverage

SMPTE ST-2067 implementation status.

| Standard | Description | Status |
| --- | --- | --- |
| Complete |
| ST 429-9 | Volume Index / Asset Map | Complete |
| ST 2067-2:2013, :2016, :2020 | Core Constraints & Packing List | Complete |
| ST 2067-3:2013, :2016, :2020 | Composition Playlist | Complete |
| ST 2067-21:2020, :2023, :2025 | Application #2E (UHD/HDR) | Complete |
| ST 2067-201:2019, :2021, :2026 | IAB Level 0 Plug-in (incl. 2026 Annex E IABChannelSubDescriptor recommendation) | Complete |
| ST 2067-9:2018 | Sidecar Composition Map | Complete |
| ST 2067-202:2022 | ISXD Plug-in | Complete |
| ST 377-1:2011 | MXF File Format (KLV, partition packs, header metadata via RegXML — essence sample decoding is the codec spec's job, see below) | Complete |
| ST 377-4:2012 | MXF MCA (Multi-Channel Audio) Labeling | Complete |
| Partial |
| ST 2067-203:2023 | MGA S-ADM Audio Plug-in (CPL level: Virtual Track Parameter Sets, Operational Mode, soundfield group selectors, Edit Rate; Track Files: MGA descriptors, S-ADM sections and soundfield group labels; S-ADM metadata not yet validated) | Partial |
| ST 2067-204:2026-05 | Audio with ADM Metadata Plug-in (CPL level: Virtual Track Parameter Sets, Operational Mode, soundfield group selectors, Edit Rate; Track Files: descriptor, channel assignment, edit and sample rate; ADM labels and metadata not yet validated) | Partial |
| Not implemented |
| ST 429-8 | D-Cinema Packing List | Not implemented |
| ST 2067-100:2014 | Output Profile List | Not implemented |
| ST 377-41 | MXF MGA / S-ADM Virtual Tracks | Not implemented |
| ST 379-2:2010 | MXF Generic Container | Not implemented |
| ST 422:2014 | JPEG 2000 in MXF | Not implemented |

If imferno is useful to your workflow, consider [sponsoring the project](https://github.com/sponsors/jpwesselink).

