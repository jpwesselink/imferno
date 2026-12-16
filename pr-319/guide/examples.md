> For AI agents: the complete documentation index is available at /imferno/pr-319/llms.txt, the full documentation bundle is available at /imferno/pr-319/llms-full.txt.

# Examples

## Node.js — Validate an IMF package

This example validates a local IMF package using `@imferno/node`, configures custom rule overrides with typed code constants, and prints the results.

### Setup

```sh
npm install @imferno/node
```

### Code

```typescript
import { validatePackage, codes } from "@imferno/node";
import { resolve } from "node:path";

const impPath = resolve("./my-package");

const result = validatePackage({ path: impPath }, {
  rules: {
    // Promote checksum mismatches to critical
    [codes.ST2067_2.ChecksumMismatch]: "critical",
    // Suppress unreferenced asset warnings
    [codes.IMFERNO.UnreferencedAsset]: "off",
  },
});

const { validation } = result;
console.log("Compliant:", validation.isCompliant);
console.log("Fully validated:", validation.isFullyValidated);
console.log("Warnings:", validation.warnings.length);

// Critical findings first, then errors
for (const issue of [...validation.critical, ...validation.errors]) {
  console.log(`  ${issue.severity} ${issue.code}: ${issue.message}`);
}

// Access the full parsed package
console.log("CPLs:", Object.keys(result.package.compositionPlaylists).length);

process.exit(validation.isFullyValidated && validation.isCompliant ? 0 : 1);
```

### What's happening

1. **`validatePackage({ path }, options?)`** reads an IMF package directory from disk, parses all XML files, and runs validation against every applicable SMPTE spec.

2. **`codes`** gives you typed constants for every validation rule - autocomplete in your editor, no typos.

3. **`result.validation`** contains `isCompliant`, `errors`, `warnings`, `info`, and `critical` arrays. Each issue has a `code`, `message`, `severity`, and `location`.

4. **`result.package`** is the full parsed `Imferno` struct with composition playlists, packing lists, asset map, and all essence descriptors.

5. The process exits with code 1 unless the package is both fully validated and compliant. `isCompliant` covers only what was checked: a package whose MXF files were not read can be compliant and still not fully validated.

:::tip\[Run the example locally]
The full working example is in the repository at [`examples/node/`](https://github.com/jpwesselink/imferno/tree/main/examples/node):

```sh
git clone https://github.com/jpwesselink/imferno.git
cd imferno/examples/node
npm install
npm run validate
```

:::

See the [Configuration](/imferno/pr-319/guide/config.md) page for all available options and the [Rule codes](/imferno/pr-319/reference/codes.md) reference for the full rule catalogue.
