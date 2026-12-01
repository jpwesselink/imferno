> For AI agents: the complete documentation index is available at /imferno/pr-133/llms.txt, the full documentation bundle is available at /imferno/pr-133/llms-full.txt.

# imferno

[SMPTE ST 2067](https://www.smpte.org/standards/st2067)
for Rust and JavaScript.

Parse and validate IMF packages. CLI, Rust, Node.js, and WebAssembly for the browser.

[### Validates locally

The WebAssembly build validates entirely in the browser. Nothing is uploaded: there is no server and no log of anyone's titles.

](/imferno/pr-133/reference/wasm)[### Strict, and yours to tune

Strict to the SMPTE text by default. Requirements differ per company, so every rule can be set per spec edition to `off`, `info`, `warn`, `error` or `critical`.

](/imferno/pr-133/guide/config)[### Typed output

Every result is typed — Rust, TypeScript, JSON Schema and SARIF. Build your own checks on top of the output without depending on imferno.

](/imferno/pr-133/reference/node)[### Findings you can act on

Each finding names the rule, the spec edition and the clause it was checked against — `ST2067-3:2016:7.2/SegmentDuration` — so you know exactly what to fix.

](/imferno/pr-133/guide/validation)

[$npxNo global install needed. Run the latest version directly.

`npx imferno@latest validate ./my-package`](/imferno/pr-133/reference/cli)[🦀RustInstall the native Rust binary. Offline, no runtime.

`cargo install imferno``imferno validate ./my-package`](/imferno/pr-133/reference/rust)[📦Node.jsNative bindings for server-side pipelines and automation.

`npm install @imferno/node`](/imferno/pr-133/reference/node)[🌐WASMESM module powered by WebAssembly. Use it in any browser or bundler.

`npm install @imferno/wasm`](/imferno/pr-133/reference/wasm)

## Try it in your browser

Validate an IMF package's XML right here — the validator runs entirely in WebAssembly. Nothing leaves your browser.

Loading WebAssembly module…

Or try a public package

Sol LevanteNetflix · 2020UHD24 fpsDolby Vision2× JA audioLoad →MeridianNetflix · 2016UHD59.94 fps5.1 audioTimed textLoad →

XML manifests only (no MXF essence). © Netflix, CC BY 4.0, via [Netflix Open Content](https://opencontent.netflix.com/).

## Standards coverage

imferno checks the IMF core standards (ST 2067-2, ST 2067-3), Applications #2 and #2E, the IAB and ISXD plug-ins and, in part, the S-ADM and ADM audio plug-ins, the Asset Map and Packing Lists, and the header metadata of MXF track files. Essence is not decoded. [Standards Coverage](/imferno/pr-133/reference/standards) lists each standard, the editions imferno knows and what is not checked.

If imferno is useful to your workflow, consider [sponsoring the project](https://github.com/sponsors/jpwesselink).

