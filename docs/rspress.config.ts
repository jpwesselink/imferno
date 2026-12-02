import fs from "node:fs";
import path from "node:path";
import { defineConfig } from "@rspress/core";

const docsVersion = process.env.DOCS_VERSION;
const base = docsVersion ? `/imferno/${docsVersion}/` : "/imferno/";

// One entry per requirement page, grouped; written by `cargo xtask generate-docs`.
const requirementPages = JSON.parse(
  fs.readFileSync(path.join(__dirname, "docs/components/requirements-sidebar.json"), "utf8"),
);

export default defineConfig({
  root: "docs",
  base,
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
        { text: "Configuration", link: "/guide/config" },
        { text: "Examples", link: "/guide/examples" },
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
        { text: "Standards Coverage", link: "/reference/standards" },
        {
          text: "Requirements",
          collapsible: true,
          collapsed: true,
          items: requirementPages,
        },
        { text: "Rule Codes", link: "/reference/codes" },
      ],
    },
  },
});
