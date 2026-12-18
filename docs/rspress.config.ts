import fs from "node:fs";
import path from "node:path";
import { defineConfig, type RspressPlugin } from "@rspress/core";

const docsVersion = process.env.DOCS_VERSION;
const base = docsVersion ? `/imferno/${docsVersion}/` : "/imferno/";

// One page per standard, in groups; written by `cargo xtask generate-docs`
// (run by `npm run dev` and `npm run build`).
const standardPages = JSON.parse(
  fs.readFileSync(path.join(__dirname, "content/components/standards-sidebar.json"), "utf8"),
);

/** The text of a generated data file, for the search index: its strings
 * without HTML, leaving out links and anchors. */
function dataText(file: string): string {
  const out: string[] = [];
  const walk = (v: unknown, key = "") => {
    if (typeof v === "string") {
      if (!["link", "url", "anchor"].includes(key)) {
        out.push(v.replace(/<[^>]+>/g, "").replace(/&nbsp;/g, " "));
      }
    } else if (Array.isArray(v)) {
      v.forEach((x) => walk(x, key));
    } else if (v && typeof v === "object") {
      Object.entries(v).forEach(([k, x]) => walk(x, k));
    }
  };
  walk(JSON.parse(fs.readFileSync(path.join(__dirname, "content/components", file), "utf8")));
  return out.join("\n");
}

// The tables of these pages are rendered from generated data, which the
// search index does not see in the page's source: add their text.
const generatedSearchText: RspressPlugin = {
  name: "generated-search-text",
  modifySearchIndexData(pages) {
    const fixed: Record<string, string> = {
      "/reference/codes": "codes.json",
      "/reference/standards": "standards.json",
      "/guide/testing": "testing.json",
    };
    for (const page of pages) {
      const m = page.routePath.match(/^\/reference\/requirements\/([\w-]+)$/);
      const file = m ? `standard-pages/${m[1]}.json` : fixed[page.routePath];
      if (file) page.content += `\n${dataText(file)}`;
    }
  },
};

export default defineConfig({
  root: "content",
  base,
  plugins: [generatedSearchText],
  markdown: {
    link: {
      // Rule codes and requirement rows are anchors on the standards'
      // pages, not headings; `cargo test -p xtask` checks that every link
      // to them resolves. The sections of a standard's page (Rules, Tests
      // per rule) are headings of templates/standard.mdx, which the page
      // renders, so the check does not see them on the page itself.
      checkAnchors: {
        excludes: (url: string) =>
          /#(req-|[A-Z][A-Z0-9-]*[:/])/.test(url) ||
          /\/reference\/requirements\/[\w-]+(\.html)?#(rules|tests-per-rule)$/.test(url),
      },
    },
  },
  route: {
    exclude: ["components/**", "templates/**"],
  },
  title: "imferno",
  description: "SMPTE ST-2067 Interoperable Master Format for Rust, Node.js, and WebAssembly",
  globalStyles: path.join(__dirname, "content/styles/index.css"),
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
