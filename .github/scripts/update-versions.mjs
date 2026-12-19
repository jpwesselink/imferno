// Update versions.json in the current directory (a gh-pages checkout) for
// one deploy or removal. Run by publish-gh-pages.sh; reads the same DEPLOY_*
// environment variables.
import fs from "node:fs";

const type = process.env.DEPLOY_TYPE;
const subdir = process.env.DEPLOY_SUBDIR;
const label = process.env.DEPLOY_LABEL;
const path = `/${subdir}/`;

let v = { stable: [], beta: null, prs: [] };
if (fs.existsSync("versions.json")) {
  v = JSON.parse(fs.readFileSync("versions.json", "utf8"));
}
// Migrate the old array format.
if (Array.isArray(v)) {
  v = {
    stable: v.map((e) => ({ version: e.version, path: `/${e.version}/` })),
    beta: null,
    prs: [],
  };
}
v.stable ??= [];
v.prs ??= [];

if (type === "stable") {
  v.stable = v.stable.filter((s) => s.version !== label);
  v.stable.unshift({ version: label, path });
  v.latest = path;
} else if (type === "beta") {
  v.beta = { label, path };
} else if (type === "pr") {
  v.prs = v.prs.filter((p) => p.path !== path);
  v.prs.push({ label, path });
} else if (type === "remove") {
  v.prs = v.prs.filter((p) => p.path !== path);
} else {
  throw new Error(`unknown DEPLOY_TYPE: ${type}`);
}

fs.writeFileSync("versions.json", JSON.stringify(v, null, 2) + "\n");
