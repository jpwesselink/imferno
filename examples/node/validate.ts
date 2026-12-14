import { validatePackage, formatReport, codes } from "@imferno/node";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = dirname(fileURLToPath(import.meta.url));
const impPath = resolve(__dirname, "../../test-data/HT/IMP");

const report = validatePackage({ path: impPath }, {
  rules: {
    // Promote checksum mismatches to critical
    [codes.ST2067_2.ChecksumMismatch]: "critical",
    // Suppress unreferenced asset warnings
    [codes.IMFERNO.UnreferencedAsset]: "off",
  },
});

const { validation } = report;
console.log("Compliant:", validation.isCompliant);
console.log("Fully validated:", validation.isFullyValidated);
console.log("Critical:", validation.critical.length);
console.log("Errors:", validation.errors.length);
console.log("Warnings:", validation.warnings.length);
console.log("Info:", validation.info.length);

// Critical findings first, then errors
const problems = [...validation.critical, ...validation.errors];
if (problems.length > 0) {
  console.log("\nCritical findings and errors:");
  for (const issue of problems) {
    console.log(`  ${issue.severity} ${issue.code}: ${issue.message}`);
  }
}

if (validation.warnings.length > 0) {
  console.log("\nWarnings:");
  for (const issue of validation.warnings) {
    console.log(`  ${issue.code}: ${issue.message}`);
  }
}

console.log("\nFormatted report:");
console.log(formatReport(report));

// Compliant covers only what was checked, so require both.
process.exit(validation.isFullyValidated && validation.isCompliant ? 0 : 1);
