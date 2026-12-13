// Type-level contract for the published declarations (index.d.ts + types.d.ts).
// Type-checked (never executed) by `tsc -p test/tsconfig.json`, which
// contract.test.mjs runs. A failure here means the public signatures changed.
import * as api from "../index";
import type {
  DocumentInput,
  DocumentValidateOptions,
  Imferno,
  PackageInput,
  PathValidateOptions,
  RuleInfo,
  SarifLog,
  UriValidateOptions,
  ValidateOptions,
  ValidationIssue,
  ValidationReport,
  ValidationResult,
} from "../index";

type IsAny<T> = 0 extends 1 & T ? true : false;
type Equals<A, B> =
  (<T>() => T extends A ? 1 : 2) extends <T>() => T extends B ? 1 : 2 ? true : false;
function assert<T extends true>(): void {}

// No export may be `any`, nor take or return `any`.
type Fns = { [K in keyof typeof api]: (typeof api)[K] extends (...a: any[]) => any ? K : never }[keyof typeof api];
type AnyInSignature<F> = F extends (...args: infer A) => infer R
  ? IsAny<R> extends true
    ? true
    : true extends { [I in keyof A]: IsAny<A[I]> }[number]
      ? true
      : false
  : false;
type FnsWithAny = { [K in Fns]: AnyInSignature<(typeof api)[K]> extends true ? K : never }[Fns];
assert<Equals<FnsWithAny, never>>();

// Return types — exactly the generated types, synchronous (no Promise).
const fromFiles: ValidationResult = api.validatePackage({ "ASSETMAP.xml": "<AssetMap/>" });
const fromPath: ValidationResult = api.validatePackage({ path: "x" });
const fromUri: ValidationResult = api.validatePackage({ uri: "s3://b/p/" });
const later: Promise<ValidationResult> = api.validatePackageAsync({ path: "x" });
void fromFiles, fromPath, fromUri, later;
assert<Equals<ReturnType<typeof api.validateDocument>, ValidationResult>>();
assert<Equals<ReturnType<typeof api.validateAssetMap>, ValidationResult>>();
assert<Equals<ReturnType<typeof api.validatePkl>, ValidationResult>>();
assert<Equals<ReturnType<typeof api.validateCpl>, ValidationResult>>();
assert<Equals<ReturnType<typeof api.validateVolIndex>, ValidationResult>>();
assert<Equals<ReturnType<typeof api.validateOpl>, ValidationResult>>();
assert<Equals<ReturnType<typeof api.validateScm>, ValidationResult>>();
assert<Equals<ReturnType<typeof api.validateTimedText>, ValidationResult>>();
assert<Equals<Parameters<typeof api.validateDocument>[0], DocumentInput>>();
assert<Equals<DocumentInput, string | { path: string }>>();
assert<Equals<PackageInput, Record<string, string> | { path: string } | { uri: string }>>();
assert<Equals<ReturnType<typeof api.parsePackage>, Imferno>>();
assert<Equals<ReturnType<typeof api.parsePackageFromPath>, Imferno>>();
assert<Equals<ReturnType<typeof api.formatReport>, string>>();
assert<Equals<Parameters<typeof api.formatReport>, [report: ValidationResult]>>();
assert<Equals<ReturnType<typeof api.listRules>, RuleInfo[]>>();
assert<Equals<ReturnType<typeof api.toSarif>, SarifLog>>();
assert<Equals<Parameters<typeof api.toSarif>, [report: ValidationResult | ValidationReport]>>();
assert<Equals<ReturnType<typeof api.getVersion>, string>>();

// Option parameters.
assert<Equals<Parameters<typeof api.validateDocument>[1], DocumentValidateOptions | undefined | null>>();
assert<Equals<Parameters<typeof api.validateCpl>[1], DocumentValidateOptions | undefined | null>>();
declare const pathOptions: PathValidateOptions;
declare const uriOptions: UriValidateOptions;
api.validatePackage({ path: "x" }, pathOptions);
api.validatePackage({ uri: "x" }, uriOptions);

// Field-level spot checks of the serialised shape (camelCase field names).
declare const r: ValidationResult;
const compliant: boolean = r.validation.isCompliant;
const issue: ValidationIssue | undefined = r.validation.errors[0];
if (issue) {
  const sev: "Info" | "Warning" | "Error" | "Critical" = issue.severity;
  const code: string = issue.code;
  const cplId: string | null | undefined = issue.location.cplId;
  void sev, code, cplId;
}
const cplCount: number = Object.keys(r.package.compositionPlaylists).length;
const kind: "assetmap" | "pkl" | "cpl" | "volindex" | "opl" | "scm" | "ttml" | undefined = r.document?.kind;
void compliant, cplCount, kind;

// Options reject unknown spec editions and severities.
// @ts-expect-error — not a core spec edition
api.validatePackage({}, { coreSpec: "v2019" });
// @ts-expect-error — not an App #2E edition
api.validatePackage({}, { app2eSpec: "v2021" });
// @ts-expect-error — not a rule severity
api.validatePackage({}, { rules: { SegmentDuration: "fatal" } });
// @ts-expect-error — skipDiskChecks only applies to on-disk packages
api.validatePackage({ "ASSETMAP.xml": "" }, { skipDiskChecks: true });
// @ts-expect-error — credentials only apply to a URI
api.validatePackage({ path: "x" }, { credentials: { accessKeyId: "a", secretAccessKey: "s" } });
// @ts-expect-error — one document has no packages it depends on
api.validateDocument("<x/>", { with: [] });
// @ts-expect-error — one document is not read from a URI
api.validateDocument({ uri: "x" });
api.validatePackage({ path: "x" }, { coreSpec: "v2020", app2eSpec: "none", skipDiskChecks: true, rules: { "XSD/*": "off" } });
api.validatePackage({ uri: "s3://b/p/" }, { credentials: { accessKeyId: "a", secretAccessKey: "s" } });
api.validateCpl({ path: "CPL.xml" }, { cplSpec: "v2016", rules: { "XSD/*": "off" } });

// `codes` is re-exported from the main entry.
const c: "ST2067-2/FileNotFound" = api.codes.ST2067_2.FileNotFound;
void c;
