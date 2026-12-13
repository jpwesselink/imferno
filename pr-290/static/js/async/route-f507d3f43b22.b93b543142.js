"use strict";(self.rspackChunkimferno_docs=self.rspackChunkimferno_docs||[]).push([["s"],{zW(e,s,r){r.N(s);var n=r.r("X"),a=r.r("l4");function i(e){let s={a:"a",code:"code",em:"em",h2:"h2",h3:"h3",li:"li",p:"p",pre:"pre",span:"span",strong:"strong",table:"table",tbody:"tbody",td:"td",th:"th",thead:"thead",tr:"tr",ul:"ul",...a.R(),...e.components};return(0,n.jsxs)(n.Fragment,{children:[(0,n.jsxs)(s.p,{children:[(0,n.jsx)(s.strong,{children:"imferno"})," is a Rust library for working with IMF (Interoperable Master Format) packages. It parses, validates and inspects IMPs (IMF packages)."]}),`
`,(0,n.jsxs)(s.h2,{id:"what-is-imf",children:[(0,n.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#what-is-imf",children:"#"}),"What is IMF?"]}),`
`,(0,n.jsx)(s.p,{children:"IMF (Interoperable Master Format) is a family of SMPTE standards, ST 2067, for the interchange of finished audiovisual masters. An IMP (Interoperable Master Package) is a directory containing:"}),`
`,(0,n.jsxs)(s.ul,{children:[`
`,(0,n.jsxs)(s.li,{children:[(0,n.jsx)(s.strong,{children:"ASSETMAP.xml"})," — the Asset Map (ST 429-9): every asset's UUID and path"]}),`
`,(0,n.jsxs)(s.li,{children:[(0,n.jsx)(s.strong,{children:"PKL"})," (Packing List) — the hash, size and type of every asset"]}),`
`,(0,n.jsxs)(s.li,{children:[(0,n.jsx)(s.strong,{children:"CPL"})," (Composition Playlist) — timeline describing how track files compose a finished piece"]}),`
`,(0,n.jsxs)(s.li,{children:[(0,n.jsx)(s.strong,{children:"MXF track files"})," — the actual essence: video, audio, subtitles"]}),`
`]}),`
`,(0,n.jsx)(s.p,{children:"IMF and DCP (Digital Cinema Package) are separate SMPTE families: DCP is for distribution to cinemas, IMF for the interchange of masters. IMF reuses some D-Cinema standards, such as the ST 429-9 Asset Map. One IMF package can carry several versions of a title (languages, territories, edits) as separate CPLs that share track files, and a supplemental package can add a version without repeating the essence."}),`
`,(0,n.jsxs)(s.h2,{id:"what-imferno-does",children:[(0,n.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#what-imferno-does",children:"#"}),"What imferno does"]}),`
`,(0,n.jsxs)(s.ul,{children:[`
`,(0,n.jsxs)(s.li,{children:[`
`,(0,n.jsx)(s.p,{children:"Parses the Asset Map, Volume Index, Packing Lists, CPLs, OPLs and Sidecar Composition Maps, and the header metadata of MXF track files"}),`
`]}),`
`,(0,n.jsxs)(s.li,{children:[`
`,(0,n.jsx)(s.p,{children:"Validates them, edition by edition, against:"}),`
`,(0,n.jsxs)(s.ul,{children:[`
`,(0,n.jsx)(s.li,{children:"the Core Constraints (ST 2067-2), the Composition Playlist (ST 2067-3) and the Essence Component (ST 2067-5)"}),`
`,(0,n.jsx)(s.li,{children:"the Asset Map and Volume Index (ST 429-9) and the Packing List (ST 429-8, or the ST 2067-2 Packing List from 2016)"}),`
`,(0,n.jsx)(s.li,{children:"Applications #2 (ST 2067-20), #2E (ST 2067-21) and #5 ACES (ST 2067-50, with ST 2065-5)"}),`
`,(0,n.jsx)(s.li,{children:"the plug-ins for IAB (ST 2067-201), ISXD (ST 2067-202), S-ADM (ST 2067-203) and ADM (ST 2067-204) audio and data"}),`
`,(0,n.jsx)(s.li,{children:"Output Profile Lists (ST 2067-100, with the macros of ST 2067-101, -102 and -103) and Sidecar Composition Maps (ST 2067-9)"}),`
`,(0,n.jsx)(s.li,{children:"the MXF header metadata of track files (ST 377-1, ST 377-4)"}),`
`]}),`
`,(0,n.jsxs)(s.p,{children:[(0,n.jsx)(s.a,{href:"/reference/standards.html",children:"Standards"})," shows, per standard and edition, how many of its requirements imferno checks, which it does not check yet, and which no software can check from the files; each standard links to its own page, with its requirement list where there is one."]}),`
`]}),`
`,(0,n.jsxs)(s.li,{children:[`
`,(0,n.jsx)(s.p,{children:"Inspects track composition, language tags and Applications"}),`
`]}),`
`,(0,n.jsxs)(s.li,{children:[`
`,(0,n.jsx)(s.p,{children:"Exports structured JSON reports with full type definitions"}),`
`]}),`
`,(0,n.jsxs)(s.li,{children:[`
`,(0,n.jsx)(s.p,{children:"Available as a native CLI, Rust crate, and WebAssembly module"}),`
`]}),`
`]}),`
`,(0,n.jsxs)(s.h2,{id:"ecosystem",children:[(0,n.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#ecosystem",children:"#"}),"Ecosystem"]}),`
`,(0,n.jsxs)(s.p,{children:["The parsing engine is written once, in Rust (",(0,n.jsx)(s.code,{children:"imferno-core"}),`), and exposed
through every runtime that actually ships in production media stacks. Pick
the package that matches `,(0,n.jsx)(s.em,{children:"where your code runs"}),", not how it's distributed."]}),`
`,(0,n.jsxs)(s.h3,{id:"rust",children:[(0,n.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#rust",children:"#"}),"Rust"]}),`
`,(0,n.jsx)(s.p,{children:`The source of truth. Use these directly when your application is itself in
Rust, or when you want to embed validation in another native tool.`}),`
`,(0,n.jsxs)(s.table,{children:[(0,n.jsx)(s.thead,{children:(0,n.jsxs)(s.tr,{children:[(0,n.jsx)(s.th,{children:"Crate"}),(0,n.jsx)(s.th,{children:"When to reach for it"})]})}),(0,n.jsxs)(s.tbody,{children:[(0,n.jsxs)(s.tr,{children:[(0,n.jsx)(s.td,{children:(0,n.jsx)(s.a,{href:"https://crates.io/crates/imferno-core",rel:"noopener noreferrer",target:"_blank",children:(0,n.jsx)(s.code,{children:"imferno-core"})})}),(0,n.jsxs)(s.td,{children:["Library — call from any Rust app: parse, validate, inspect, generate JSON reports. The ",(0,n.jsx)(s.code,{children:"Storage"})," trait lets you point it at local FS or S3 (with the ",(0,n.jsx)(s.code,{children:"aws-s3"})," feature)."]})]}),(0,n.jsxs)(s.tr,{children:[(0,n.jsx)(s.td,{children:(0,n.jsx)(s.a,{href:"https://crates.io/crates/imferno",rel:"noopener noreferrer",target:"_blank",children:(0,n.jsx)(s.code,{children:"imferno"})})}),(0,n.jsxs)(s.td,{children:["Command-line tool installable via ",(0,n.jsx)(s.code,{children:"cargo install imferno"}),". Same code as the npm CLI, just built from source on your machine."]})]})]})]}),`
`,(0,n.jsxs)(s.h3,{id:"nodejs",children:[(0,n.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#nodejs",children:"#"}),"Node.js"]}),`
`,(0,n.jsx)(s.p,{children:`For server-side validation pipelines, ingest gates, CI hooks, and CLI use.
NAPI gives you native speed without a child-process boundary.`}),`
`,(0,n.jsxs)(s.table,{children:[(0,n.jsx)(s.thead,{children:(0,n.jsxs)(s.tr,{children:[(0,n.jsx)(s.th,{children:"Package"}),(0,n.jsx)(s.th,{children:"When to reach for it"})]})}),(0,n.jsxs)(s.tbody,{children:[(0,n.jsxs)(s.tr,{children:[(0,n.jsxs)(s.td,{children:[(0,n.jsx)(s.a,{href:"https://www.npmjs.com/package/imferno",rel:"noopener noreferrer",target:"_blank",children:(0,n.jsx)(s.code,{children:"imferno"})})," (npm)"]}),(0,n.jsxs)(s.td,{children:["Drop-in CLI: ",(0,n.jsx)(s.code,{children:"npm install -g imferno"})," ships prebuilt binaries for Linux/macOS/Windows on x64 + arm64. Perfect for CI and shell scripts that don't want a Rust toolchain."]})]}),(0,n.jsxs)(s.tr,{children:[(0,n.jsx)(s.td,{children:(0,n.jsx)(s.a,{href:"https://www.npmjs.com/package/@imferno/node",rel:"noopener noreferrer",target:"_blank",children:(0,n.jsx)(s.code,{children:"@imferno/node"})})}),(0,n.jsxs)(s.td,{children:["Native NAPI bindings - call ",(0,n.jsx)(s.code,{children:"validatePackage"})," (a directory, a URI or XML in memory) or ",(0,n.jsx)(s.code,{children:"validateDocument"})," (one document) from JS/TS in-process. Filesystem access, hash verification, S3 input (with the ",(0,n.jsx)(s.code,{children:"aws-s3"})," build). The fastest way to validate from a Node server."]})]})]})]}),`
`,(0,n.jsxs)(s.h3,{id:"browser--webassembly",children:[(0,n.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#browser--webassembly",children:"#"}),"Browser / WebAssembly"]}),`
`,(0,n.jsx)(s.p,{children:`Anywhere JS runs and you can't load a native binary — browsers, edge runtimes,
bundlers, sandboxed serverless platforms.`}),`
`,(0,n.jsxs)(s.table,{children:[(0,n.jsx)(s.thead,{children:(0,n.jsxs)(s.tr,{children:[(0,n.jsx)(s.th,{children:"Package"}),(0,n.jsx)(s.th,{children:"When to reach for it"})]})}),(0,n.jsx)(s.tbody,{children:(0,n.jsxs)(s.tr,{children:[(0,n.jsx)(s.td,{children:(0,n.jsx)(s.a,{href:"https://www.npmjs.com/package/@imferno/wasm",rel:"noopener noreferrer",target:"_blank",children:(0,n.jsx)(s.code,{children:"@imferno/wasm"})})}),(0,n.jsxs)(s.td,{children:["Pure-WASM build of the same engine. Pass XML strings in, get a validation report out. No filesystem access (it's a sandboxed runtime), so callers fetch the manifest XMLs themselves and hand them to ",(0,n.jsx)(s.code,{children:"validatePackage({})"}),", or one document to ",(0,n.jsx)(s.code,{children:"validateDocument(xml)"}),"."]})]})})]}),`
`,(0,n.jsxs)(s.h3,{id:"schemas-runtime-agnostic",children:[(0,n.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#schemas-runtime-agnostic",children:"#"}),"Schemas (runtime-agnostic)"]}),`
`,(0,n.jsxs)(s.table,{children:[(0,n.jsx)(s.thead,{children:(0,n.jsxs)(s.tr,{children:[(0,n.jsx)(s.th,{children:"Package"}),(0,n.jsx)(s.th,{children:"When to reach for it"})]})}),(0,n.jsx)(s.tbody,{children:(0,n.jsxs)(s.tr,{children:[(0,n.jsx)(s.td,{children:(0,n.jsx)(s.a,{href:"https://www.npmjs.com/package/@imferno/schema",rel:"noopener noreferrer",target:"_blank",children:(0,n.jsx)(s.code,{children:"@imferno/schema"})})}),(0,n.jsxs)(s.td,{children:["JSON Schema definitions for every type the engine emits — ",(0,n.jsx)(s.code,{children:"ValidationReport"}),", ",(0,n.jsx)(s.code,{children:"Imferno"}),", CPL, AssetMap, PKL, etc. Use to type-check imferno's output in any language with a JSON Schema validator."]})]})})]}),`
`,(0,n.jsxs)(s.h3,{id:"how-they-relate",children:[(0,n.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#how-they-relate",children:"#"}),"How they relate"]}),`
`,(0,n.jsx)(n.Fragment,{children:(0,n.jsx)(s.pre,{className:"shiki css-variables",style:{backgroundColor:"var(--shiki-background)",color:"var(--shiki-foreground)"},tabIndex:"0",lang:"txt",children:(0,n.jsxs)(s.code,{children:[(0,n.jsx)(s.span,{className:"line",children:(0,n.jsx)(s.span,{children:"                     ┌──────────────────┐"})}),`
`,(0,n.jsx)(s.span,{className:"line",children:(0,n.jsx)(s.span,{children:"                     │   imferno-core   │   Rust crate — engine"})}),`
`,(0,n.jsx)(s.span,{className:"line",children:(0,n.jsx)(s.span,{children:"                     │   (parser +      │   (parses XML, validates,"})}),`
`,(0,n.jsx)(s.span,{className:"line",children:(0,n.jsx)(s.span,{children:"                     │    validators)   │    storage trait)"})}),`
`,(0,n.jsx)(s.span,{className:"line",children:(0,n.jsx)(s.span,{children:"                     └────────┬─────────┘"})}),`
`,(0,n.jsx)(s.span,{className:"line",children:(0,n.jsx)(s.span,{children:"                              │ same code, three doors"})}),`
`,(0,n.jsx)(s.span,{className:"line",children:(0,n.jsx)(s.span,{children:"            ┌─────────────────┼─────────────────┐"})}),`
`,(0,n.jsx)(s.span,{className:"line",children:(0,n.jsx)(s.span,{children:"            ▼                 ▼                 ▼"})}),`
`,(0,n.jsx)(s.span,{className:"line",children:(0,n.jsx)(s.span,{children:"       imferno CLI       @imferno/node      @imferno/wasm"})}),`
`,(0,n.jsx)(s.span,{className:"line",children:(0,n.jsx)(s.span,{children:"       (cargo install     (NAPI bindings,    (WASM bindings,"})}),`
`,(0,n.jsx)(s.span,{className:"line",children:(0,n.jsx)(s.span,{children:"        or npm install     in-process JS)     browser/edge)"})}),`
`,(0,n.jsx)(s.span,{className:"line",children:(0,n.jsx)(s.span,{children:"        for binaries)"})})]})})}),`
`,(0,n.jsxs)(s.p,{children:[(0,n.jsx)(s.code,{children:"@imferno/schema"}),` describes the JSON these all emit, so consumers can
validate `,(0,n.jsx)(s.code,{children:"imferno"}),"'s output without depending on any of them."]}),`
`,(0,n.jsxs)(s.h2,{id:"standards-coverage",children:[(0,n.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#standards-coverage",children:"#"}),"Standards coverage"]}),`
`,(0,n.jsxs)(s.p,{children:["The standards imferno checks, the editions it knows and what it does not check are listed in one table: ",(0,n.jsx)(s.a,{href:"/reference/standards.html",children:"Standards"}),"."]}),`
`,(0,n.jsxs)(s.h2,{id:"why-rust",children:[(0,n.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#why-rust",children:"#"}),"Why Rust?"]}),`
`,(0,n.jsx)(s.p,{children:"Four reasons Rust fits this particular problem."}),`
`,(0,n.jsxs)(s.p,{children:[(0,n.jsx)(s.strong,{children:"Type safety."}),` IMF entities — CPL, AssetMap, PKL, sidecar maps — translate
cleanly into Rust structs and enums. The compiler catches mismatches at
build time: when a new spec year adds a field, every consumer site that
needs to handle it stops compiling until you do. Renaming, refactoring, and
extending the parser are operations the type system makes safe instead of
operations a code review has to catch.`]}),`
`,(0,n.jsxs)(s.p,{children:[(0,n.jsx)(s.strong,{children:"Easy bindings to other languages."}),` Rust's FFI story is unusually good.
`,(0,n.jsx)(s.a,{href:"https://napi.rs",rel:"noopener noreferrer",target:"_blank",children:"napi-rs"}),` wraps Rust functions as native Node.js modules
with a single `,(0,n.jsx)(s.code,{children:"#[napi]"}),` attribute — that's how
`,(0,n.jsx)(s.a,{href:"https://www.npmjs.com/package/@imferno/node",rel:"noopener noreferrer",target:"_blank",children:(0,n.jsx)(s.code,{children:"@imferno/node"})}),` exists. The
same pattern applies elsewhere: PyO3 for Python, jni-rs for Java/Kotlin,
csbindgen for C#, UniFFI for Swift/Kotlin. When a user asks for "imferno in
language X", the answer is a binding crate, not a rewrite.`]}),`
`,(0,n.jsxs)(s.p,{children:[(0,n.jsx)(s.strong,{children:"Easy WASM."})," ",(0,n.jsx)(s.code,{children:"wasm32-unknown-unknown"})," is a first-class ",(0,n.jsx)(s.code,{children:"rustc"}),` target.
`,(0,n.jsx)(s.a,{href:"https://wasm-bindgen.github.io/wasm-bindgen/",rel:"noopener noreferrer",target:"_blank",children:(0,n.jsx)(s.code,{children:"wasm-bindgen"})}),` handles the JS
interop. The same engine ships to browsers, Cloudflare Workers, Vercel
Edge, Deno Deploy — anywhere a sandboxed JS runtime exists — distributed
as `,(0,n.jsx)(s.a,{href:"https://www.npmjs.com/package/@imferno/wasm",rel:"noopener noreferrer",target:"_blank",children:(0,n.jsx)(s.code,{children:"@imferno/wasm"})}),"."]}),`
`,(0,n.jsxs)(s.p,{children:[(0,n.jsx)(s.strong,{children:"Cross-compiled binaries for every platform people actually use."}),`
`,(0,n.jsx)(s.code,{children:"cargo build --target …"})," (with ",(0,n.jsx)(s.a,{href:"https://github.com/cross-rs/cross",rel:"noopener noreferrer",target:"_blank",children:(0,n.jsx)(s.code,{children:"cross"})}),`
for the awkward triples) produces native binaries from a single CI matrix:
Linux x64 / arm64, macOS x64 / arm64 (Intel + Apple Silicon), Windows x64
/ arm64. No per-platform build farms, no Docker-in-Docker tricks, no
cross-toolchain hand-rolling. The CLI ships as a single static binary on
every one of them.`]})]})}function t(){let e=arguments.length>0&&void 0!==arguments[0]?arguments[0]:{},{wrapper:s}={...a.R(),...e.components};return s?(0,n.jsx)(s,{...e,children:(0,n.jsx)(i,{...e})}):i(e)}t.__RSPRESS_PAGE_META={},t.__RSPRESS_PAGE_META["guide%2Findex.md"]={toc:[{id:"what-is-imf",text:"What is IMF?",depth:2},{id:"what-imferno-does",text:"What imferno does",depth:2},{id:"ecosystem",text:"Ecosystem",depth:2},{id:"rust",text:"Rust",depth:3},{id:"nodejs",text:"Node.js",depth:3},{id:"browser--webassembly",text:"Browser / WebAssembly",depth:3},{id:"schemas-runtime-agnostic",text:"Schemas (runtime-agnostic)",depth:3},{id:"how-they-relate",text:"How they relate",depth:3},{id:"standards-coverage",text:"Standards coverage",depth:2},{id:"why-rust",text:"Why Rust?",depth:2}],title:"Introduction",headingTitle:"",frontmatter:{title:"Introduction",description:"What imferno is, what IMF is, and why this exists."}},r.d(s,{},{default:t})}}]);