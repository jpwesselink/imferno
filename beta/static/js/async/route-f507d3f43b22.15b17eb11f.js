"use strict";(self.rspackChunkimferno_docs=self.rspackChunkimferno_docs||[]).push([["s"],{zW(e,s,r){r.N(s);var a=r.r("X"),n=r.r("l4");function i(e){let s={a:"a",code:"code",h2:"h2",h3:"h3",li:"li",p:"p",pre:"pre",span:"span",strong:"strong",table:"table",tbody:"tbody",td:"td",th:"th",thead:"thead",tr:"tr",ul:"ul",...n.R(),...e.components};return(0,a.jsxs)(a.Fragment,{children:[(0,a.jsxs)(s.p,{children:[(0,a.jsx)(s.strong,{children:"imferno"})," is a Rust library for working with IMF (Interoperable Master Format) packages. It parses, validates and inspects IMPs (IMF packages)."]}),`
`,(0,a.jsxs)(s.h2,{id:"what-is-imf",children:[(0,a.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#what-is-imf",children:"#"}),"What is IMF?"]}),`
`,(0,a.jsx)(s.p,{children:"IMF (Interoperable Master Format) is a family of SMPTE standards, ST 2067, for the interchange of finished audiovisual masters. An IMP (Interoperable Master Package) is a Packing List and the assets it lists. It is delivered on a volume, usually a folder, which can hold more than one IMP:"}),`
`,(0,a.jsxs)(s.ul,{children:[`
`,(0,a.jsxs)(s.li,{children:[(0,a.jsx)(s.strong,{children:"ASSETMAP.xml"})," and ",(0,a.jsx)(s.strong,{children:"VOLINDEX.xml"})," (ST 429-9): the volume's index. The Asset Map gives every asset's UUID and path."]}),`
`,(0,a.jsxs)(s.li,{children:[(0,a.jsx)(s.strong,{children:"PKL"})," (Packing List): the hash, size and type of every asset in the IMP."]}),`
`,(0,a.jsxs)(s.li,{children:[(0,a.jsx)(s.strong,{children:"CPL"})," (Composition Playlist, ST 2067-3): the timeline of one version, saying which parts of which track files play when."]}),`
`,(0,a.jsxs)(s.li,{children:[(0,a.jsx)(s.strong,{children:"MXF track files"}),": the essence. Picture, audio and timed text (IMSC), and also immersive audio (IAB) and data (ISXD). The Application, such as ST 2067-21 (Application #2E), sets which codecs and parameters are allowed."]}),`
`,(0,a.jsxs)(s.li,{children:["Optional: an ",(0,a.jsx)(s.strong,{children:"OPL"})," (Output Profile List, ST 2067-100), which describes how to make an output from a CPL, and ",(0,a.jsx)(s.strong,{children:"sidecar assets"})," listed in a Sidecar Composition Map (ST 2067-9)."]}),`
`]}),`
`,(0,a.jsx)(s.p,{children:"IMF and DCP (Digital Cinema Package) are separate SMPTE families: DCP is for distribution to cinemas, IMF for the interchange of masters. IMF reuses some D-Cinema standards, such as the ST 429-9 Asset Map. One IMF package can carry several versions of a title (languages, territories, edits) as separate CPLs that share track files, and a supplemental package can add a version without repeating the essence."}),`
`,(0,a.jsxs)(s.h2,{id:"what-imferno-does",children:[(0,a.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#what-imferno-does",children:"#"}),"What imferno does"]}),`
`,(0,a.jsxs)(s.ul,{children:[`
`,(0,a.jsxs)(s.li,{children:[`
`,(0,a.jsx)(s.p,{children:"Parses the Asset Map, Volume Index, Packing Lists, CPLs, OPLs and Sidecar Composition Maps, and the header metadata of MXF track files"}),`
`]}),`
`,(0,a.jsxs)(s.li,{children:[`
`,(0,a.jsx)(s.p,{children:"Validates them, edition by edition, against:"}),`
`,(0,a.jsxs)(s.ul,{children:[`
`,(0,a.jsx)(s.li,{children:"the Core Constraints (ST 2067-2), the Composition Playlist (ST 2067-3) and the Essence Component (ST 2067-5)"}),`
`,(0,a.jsx)(s.li,{children:"the Asset Map and Volume Index (ST 429-9) and the Packing List (ST 429-8, or the ST 2067-2 Packing List from 2016)"}),`
`,(0,a.jsx)(s.li,{children:"Applications #2 (ST 2067-20), #2E (ST 2067-21) and #5 ACES (ST 2067-50, with ST 2065-5)"}),`
`,(0,a.jsx)(s.li,{children:"the plug-ins for IAB (ST 2067-201), ISXD (ST 2067-202), S-ADM (ST 2067-203) and ADM (ST 2067-204) audio and data"}),`
`,(0,a.jsx)(s.li,{children:"Output Profile Lists (ST 2067-100, with the macros of ST 2067-101, -102 and -103) and Sidecar Composition Maps (ST 2067-9)"}),`
`,(0,a.jsx)(s.li,{children:"the MXF header metadata of track files (ST 377-1, ST 377-4)"}),`
`]}),`
`,(0,a.jsxs)(s.p,{children:[(0,a.jsx)(s.a,{href:"/reference/standards.html",children:"Standards"})," shows, per standard and edition, how many of its requirements imferno checks, which it does not check yet, and which no software can check from the files; each standard links to its own page, with its requirement list where there is one."]}),`
`]}),`
`,(0,a.jsxs)(s.li,{children:[`
`,(0,a.jsx)(s.p,{children:"Inspects track composition, language tags and Applications"}),`
`]}),`
`,(0,a.jsxs)(s.li,{children:[`
`,(0,a.jsx)(s.p,{children:"Exports structured JSON reports with full type definitions"}),`
`]}),`
`,(0,a.jsxs)(s.li,{children:[`
`,(0,a.jsxs)(s.p,{children:["Available as a Rust crate, a CLI, a Node.js module and a WebAssembly module; ",(0,a.jsx)(s.code,{children:"@imferno/schema"})," describes the JSON they emit"]}),`
`]}),`
`]}),`
`,(0,a.jsxs)(s.h2,{id:"ecosystem",children:[(0,a.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#ecosystem",children:"#"}),"Ecosystem"]}),`
`,(0,a.jsxs)(s.p,{children:["The engine is written once, in Rust (",(0,a.jsx)(s.code,{children:"imferno-core"}),`), and the same engine
runs as a command-line tool, a Rust library, a Node.js module and a
WebAssembly module. Pick the package that matches where your code runs.`]}),`
`,(0,a.jsxs)(s.h3,{id:"rust",children:[(0,a.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#rust",children:"#"}),"Rust"]}),`
`,(0,a.jsx)(s.p,{children:`The source of truth. Use these directly when your application is itself in
Rust, or when you want to embed validation in another native tool.`}),`
`,(0,a.jsxs)(s.table,{children:[(0,a.jsx)(s.thead,{children:(0,a.jsxs)(s.tr,{children:[(0,a.jsx)(s.th,{children:"Crate"}),(0,a.jsx)(s.th,{children:"When to reach for it"})]})}),(0,a.jsxs)(s.tbody,{children:[(0,a.jsxs)(s.tr,{children:[(0,a.jsx)(s.td,{children:(0,a.jsx)(s.a,{href:"https://crates.io/crates/imferno-core",rel:"noopener noreferrer",target:"_blank",children:(0,a.jsx)(s.code,{children:"imferno-core"})})}),(0,a.jsxs)(s.td,{children:["Library — call from any Rust app: parse, validate, inspect, generate JSON reports. The ",(0,a.jsx)(s.code,{children:"Storage"})," trait lets you point it at local FS or S3 (with the ",(0,a.jsx)(s.code,{children:"aws-s3"})," feature)."]})]}),(0,a.jsxs)(s.tr,{children:[(0,a.jsx)(s.td,{children:(0,a.jsx)(s.a,{href:"https://crates.io/crates/imferno",rel:"noopener noreferrer",target:"_blank",children:(0,a.jsx)(s.code,{children:"imferno"})})}),(0,a.jsxs)(s.td,{children:["Command-line tool installable via ",(0,a.jsx)(s.code,{children:"cargo install imferno"}),". Same code as the npm CLI, just built from source on your machine."]})]})]})]}),`
`,(0,a.jsxs)(s.h3,{id:"nodejs",children:[(0,a.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#nodejs",children:"#"}),"Node.js"]}),`
`,(0,a.jsx)(s.p,{children:`For server-side validation pipelines, ingest gates, CI hooks, and CLI use.
NAPI gives you native speed without a child-process boundary.`}),`
`,(0,a.jsxs)(s.table,{children:[(0,a.jsx)(s.thead,{children:(0,a.jsxs)(s.tr,{children:[(0,a.jsx)(s.th,{children:"Package"}),(0,a.jsx)(s.th,{children:"When to reach for it"})]})}),(0,a.jsxs)(s.tbody,{children:[(0,a.jsxs)(s.tr,{children:[(0,a.jsxs)(s.td,{children:[(0,a.jsx)(s.a,{href:"https://www.npmjs.com/package/imferno",rel:"noopener noreferrer",target:"_blank",children:(0,a.jsx)(s.code,{children:"imferno"})})," (npm)"]}),(0,a.jsxs)(s.td,{children:["The CLI with prebuilt binaries for Linux, macOS and Windows on x64 and arm64. ",(0,a.jsx)(s.code,{children:"npx imferno validate ./my-package"})," runs it without an install step; ",(0,a.jsx)(s.code,{children:"npm install -g imferno"})," installs it. For CI and shell scripts without a Rust toolchain."]})]}),(0,a.jsxs)(s.tr,{children:[(0,a.jsx)(s.td,{children:(0,a.jsx)(s.a,{href:"https://www.npmjs.com/package/@imferno/node",rel:"noopener noreferrer",target:"_blank",children:(0,a.jsx)(s.code,{children:"@imferno/node"})})}),(0,a.jsxs)(s.td,{children:["Native NAPI bindings - call ",(0,a.jsx)(s.code,{children:"validatePackage"})," (a directory, a URI or XML in memory) or ",(0,a.jsx)(s.code,{children:"validateDocument"})," (one document) from JS/TS in-process. Filesystem access, hash verification, S3 input (with the ",(0,a.jsx)(s.code,{children:"aws-s3"})," build). The fastest way to validate from a Node server."]})]})]})]}),`
`,(0,a.jsxs)(s.h3,{id:"browser--webassembly",children:[(0,a.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#browser--webassembly",children:"#"}),"Browser / WebAssembly"]}),`
`,(0,a.jsx)(s.p,{children:`Anywhere JS runs and you can't load a native binary — browsers, edge runtimes,
bundlers, sandboxed serverless platforms.`}),`
`,(0,a.jsxs)(s.table,{children:[(0,a.jsx)(s.thead,{children:(0,a.jsxs)(s.tr,{children:[(0,a.jsx)(s.th,{children:"Package"}),(0,a.jsx)(s.th,{children:"When to reach for it"})]})}),(0,a.jsx)(s.tbody,{children:(0,a.jsxs)(s.tr,{children:[(0,a.jsx)(s.td,{children:(0,a.jsx)(s.a,{href:"https://www.npmjs.com/package/@imferno/wasm",rel:"noopener noreferrer",target:"_blank",children:(0,a.jsx)(s.code,{children:"@imferno/wasm"})})}),(0,a.jsxs)(s.td,{children:["WebAssembly build of the same engine. It has no filesystem access: callers fetch the XML files themselves and hand them to ",(0,a.jsx)(s.code,{children:"validatePackage(xml)"}),", or one document to ",(0,a.jsx)(s.code,{children:"validateDocument(xml)"}),". To check the MXF Track Files too, they also pass each file of the package for random access (",(0,a.jsx)(s.code,{children:"{ size, read(offset, length) }"}),"). The playground on this site does that with the package folder you pick in the browser."]})]})})]}),`
`,(0,a.jsxs)(s.h3,{id:"schemas-runtime-agnostic",children:[(0,a.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#schemas-runtime-agnostic",children:"#"}),"Schemas (runtime-agnostic)"]}),`
`,(0,a.jsxs)(s.table,{children:[(0,a.jsx)(s.thead,{children:(0,a.jsxs)(s.tr,{children:[(0,a.jsx)(s.th,{children:"Package"}),(0,a.jsx)(s.th,{children:"When to reach for it"})]})}),(0,a.jsx)(s.tbody,{children:(0,a.jsxs)(s.tr,{children:[(0,a.jsx)(s.td,{children:(0,a.jsx)(s.a,{href:"https://www.npmjs.com/package/@imferno/schema",rel:"noopener noreferrer",target:"_blank",children:(0,a.jsx)(s.code,{children:"@imferno/schema"})})}),(0,a.jsxs)(s.td,{children:["JSON Schema definitions for every type the engine emits — ",(0,a.jsx)(s.code,{children:"ValidationReport"}),", ",(0,a.jsx)(s.code,{children:"Imferno"}),", CPL, AssetMap, PKL, etc. Use to type-check imferno's output in any language with a JSON Schema validator."]})]})})]}),`
`,(0,a.jsxs)(s.h3,{id:"how-they-relate",children:[(0,a.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#how-they-relate",children:"#"}),"How they relate"]}),`
`,(0,a.jsx)(a.Fragment,{children:(0,a.jsx)(s.pre,{className:"shiki css-variables",style:{backgroundColor:"var(--shiki-background)",color:"var(--shiki-foreground)"},tabIndex:"0",lang:"txt",children:(0,a.jsxs)(s.code,{children:[(0,a.jsx)(s.span,{className:"line",children:(0,a.jsx)(s.span,{children:"                     ┌──────────────────┐"})}),`
`,(0,a.jsx)(s.span,{className:"line",children:(0,a.jsx)(s.span,{children:"                     │   imferno-core   │   Rust crate — engine"})}),`
`,(0,a.jsx)(s.span,{className:"line",children:(0,a.jsx)(s.span,{children:"                     │   (parser +      │   (parses XML, validates,"})}),`
`,(0,a.jsx)(s.span,{className:"line",children:(0,a.jsx)(s.span,{children:"                     │    validators)   │    storage trait)"})}),`
`,(0,a.jsx)(s.span,{className:"line",children:(0,a.jsx)(s.span,{children:"                     └────────┬─────────┘"})}),`
`,(0,a.jsx)(s.span,{className:"line",children:(0,a.jsx)(s.span,{children:"                              │ used directly from Rust, or through:"})}),`
`,(0,a.jsx)(s.span,{className:"line",children:(0,a.jsx)(s.span,{children:"            ┌─────────────────┼─────────────────┐"})}),`
`,(0,a.jsx)(s.span,{className:"line",children:(0,a.jsx)(s.span,{children:"            ▼                 ▼                 ▼"})}),`
`,(0,a.jsx)(s.span,{className:"line",children:(0,a.jsx)(s.span,{children:"       imferno CLI       @imferno/node      @imferno/wasm"})}),`
`,(0,a.jsx)(s.span,{className:"line",children:(0,a.jsx)(s.span,{children:"       (cargo install     (NAPI bindings,    (WASM bindings,"})}),`
`,(0,a.jsx)(s.span,{className:"line",children:(0,a.jsx)(s.span,{children:"        or npm install     in-process JS)     browser/edge)"})}),`
`,(0,a.jsx)(s.span,{className:"line",children:(0,a.jsx)(s.span,{children:"        for binaries)"})})]})})}),`
`,(0,a.jsxs)(s.p,{children:["Rust code calls ",(0,a.jsx)(s.code,{children:"imferno-core"})," itself; the other three are built from it."]}),`
`,(0,a.jsxs)(s.p,{children:[(0,a.jsx)(s.code,{children:"@imferno/schema"}),` describes the JSON these all emit, so consumers can
validate `,(0,a.jsx)(s.code,{children:"imferno"}),"'s output without depending on any of them."]}),`
`,(0,a.jsxs)(s.h2,{id:"standards-coverage",children:[(0,a.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#standards-coverage",children:"#"}),"Standards coverage"]}),`
`,(0,a.jsxs)(s.p,{children:["The standards imferno checks, the editions it knows and what it does not check are listed in one table: ",(0,a.jsx)(s.a,{href:"/reference/standards.html",children:"Standards"}),"."]}),`
`,(0,a.jsxs)(s.h2,{id:"why-rust",children:[(0,a.jsx)(s.a,{className:"rp-header-anchor","aria-hidden":"true",tabIndex:"-1",href:"#why-rust",children:"#"}),"Why Rust?"]}),`
`,(0,a.jsxs)(s.p,{children:[`The same Rust code is built as the CLI for Linux, macOS and Windows, as a
native Node.js module with `,(0,a.jsx)(s.a,{href:"https://napi.rs",rel:"noopener noreferrer",target:"_blank",children:"napi-rs"}),`, and as WebAssembly
with `,(0,a.jsx)(s.a,{href:"https://wasm-bindgen.github.io/wasm-bindgen/",rel:"noopener noreferrer",target:"_blank",children:(0,a.jsx)(s.code,{children:"wasm-bindgen"})}),`, so every
runtime runs the same checks.`]})]})}function t(){let e=arguments.length>0&&void 0!==arguments[0]?arguments[0]:{},{wrapper:s}={...n.R(),...e.components};return s?(0,a.jsx)(s,{...e,children:(0,a.jsx)(i,{...e})}):i(e)}t.__RSPRESS_PAGE_META={},t.__RSPRESS_PAGE_META["guide%2Findex.md"]={toc:[{id:"what-is-imf",text:"What is IMF?",depth:2},{id:"what-imferno-does",text:"What imferno does",depth:2},{id:"ecosystem",text:"Ecosystem",depth:2},{id:"rust",text:"Rust",depth:3},{id:"nodejs",text:"Node.js",depth:3},{id:"browser--webassembly",text:"Browser / WebAssembly",depth:3},{id:"schemas-runtime-agnostic",text:"Schemas (runtime-agnostic)",depth:3},{id:"how-they-relate",text:"How they relate",depth:3},{id:"standards-coverage",text:"Standards coverage",depth:2},{id:"why-rust",text:"Why Rust?",depth:2}],title:"Introduction",headingTitle:"",frontmatter:{title:"Introduction",description:"What imferno is, what IMF is, and why this exists."}},r.d(s,{},{default:t})}}]);