import fs from "node:fs";
import path from "node:path";
import { defineConfig } from "@rspress/core";

const docsVersion = process.env.DOCS_VERSION;
const base = docsVersion ? `/imferno/${docsVersion}/` : "/imferno/";

// One page per standard, in groups; written by `cargo xtask generate-docs`.
const standardPages = JSON.parse(
  fs.readFileSync(path.join(__dirname, "docs/components/standards-sidebar.json"), "utf8"),
);

export default defineConfig({
  root: "docs",
  base,
  markdown: {
    link: {
      // Rule codes and requirement rows are anchors on the standards'
      // pages, not headings; `cargo test -p xtask` checks that every link
      // to them resolves.
      checkAnchors: { excludes: (url: string) => /#(req-|[A-Z][A-Z0-9-]*[:/])/.test(url) },
    },
  },
  route: {
    exclude: ["components/**"],
  },
  title: "imferno",
  description: "SMPTE ST-2067 Interoperable Master Format for Rust, Node.js, and WebAssembly",
  globalStyles: path.join(__dirname, "docs/styles/index.css"),
  head: [
    ['script', { src: `${base}version-switcher.js`, defer: '' }],
  ],
  themeConfig: {
    socialLinks: [
      { icon: "github", mode: "link", content: "https://github.com/jpwesselink/imferno" },
    ],
    nav: [
      { text: "Try in browser", link: "/#playground" },
      { text: "Guide", link: "/guide/" },
      { text: "Reference", link: "/reference/rust" },
    ],
    search: {
      mode: "local",
    },
    sidebar: {
      "/guide/": [
        { text: "Introduction", link: "/guide/" },
        { text: "Quick Start", link: "/guide/quick-start" },
        { text: "IMF Packages", link: "/guide/packages" },
        { text: "Validation", link: "/guide/validation" },
        { text: "Security", link: "/guide/security" },
        { text: "Configuration", link: "/guide/config" },
        { text: "Examples", link: "/guide/examples" },
        { text: "How imferno is tested", link: "/guide/testing" },
        { text: "Privacy", link: "/guide/privacy" },
      ],
      "/reference/": [
        {
          text: "API",
          collapsible: true,
          collapsed: false,
          items: [
            { text: "Rust", link: "/reference/rust" },
            { text: "Node.js", link: "/reference/node" },
            { text: "WASM", link: "/reference/wasm" },
            { text: "CLI", link: "/reference/cli" },
          ],
        },
        {
          text: "Standards",
          link: "/reference/standards",
          collapsible: true,
          collapsed: false,
          items: [{ text: "All rule codes", link: "/reference/codes" }, ...standardPages],
        },
      ],
    },
  },
});
