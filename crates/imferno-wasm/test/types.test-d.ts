// Type-level contract for the published declarations (index.d.ts + types.d.ts).
// Type-checked (never executed) by `tsc -p test/tsconfig.json`, which
// types-contract.test.js runs. A failure here means the public signatures changed.
import * as api from "../index.js";
import type {
  DocumentValidateOptions,
  Imferno,
  PackageFile,
  PackageFilesResult,
  RuleInfo,
  SarifLog,
  ValidateOptions,
  ValidationReport,
  ValidationResult,
} from "../index.js";

type IsAny<T> = 0 extends 1 & T ? true : false;
type Equals<A, B> =
  (<T>() => T extends A ? 1 : 2) extends <T>() => T extends B ? 1 : 2 ? true : false;
function assert<T extends true>(): void {}

// No exported function may take or return `any`.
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

// Every function initialises WASM first, so every one returns a Promise.
const xmlOnly: Promise<ValidationResult> = api.validatePackage({});
const xmlOnlyWithOptions: Promise<ValidationResult> = api.validatePackage({}, null, { coreSpec: "v2016" });
declare const files: Record<string, PackageFile>;
const withFiles: Promise<PackageFilesResult> = api.validatePackage({}, files, { skipHashes: true });
void xmlOnly, xmlOnlyWithOptions, withFiles;
assert<Equals<ReturnType<typeof api.validateDocument>, Promise<ValidationResult>>>();
assert<Equals<Parameters<typeof api.validateDocument>, [xml: string, options?: DocumentValidateOptions | null]>>();
assert<Equals<ReturnType<typeof api.validateAssetMap>, Promise<ValidationResult>>>();
assert<Equals<ReturnType<typeof api.validatePkl>, Promise<ValidationResult>>>();
assert<Equals<ReturnType<typeof api.validateCpl>, Promise<ValidationResult>>>();
assert<Equals<ReturnType<typeof api.validateVolIndex>, Promise<ValidationResult>>>();
assert<Equals<ReturnType<typeof api.validateOpl>, Promise<ValidationResult>>>();
assert<Equals<ReturnType<typeof api.validateScm>, Promise<ValidationResult>>>();
assert<Equals<ReturnType<typeof api.validateTimedText>, Promise<ValidationResult>>>();
assert<Equals<ReturnType<typeof api.parsePackage>, Promise<Imferno>>>();
assert<Equals<ReturnType<typeof api.formatReport>, Promise<string>>>();
assert<Equals<Parameters<typeof api.formatReport>, [report: ValidationResult]>>();
assert<Equals<ReturnType<typeof api.toSarif>, Promise<SarifLog>>>();
assert<Equals<Parameters<typeof api.toSarif>, [report: ValidationResult | ValidationReport]>>();
assert<Equals<ReturnType<typeof api.listRules>, Promise<RuleInfo[]>>>();
assert<Equals<ReturnType<typeof api.getVersion>, Promise<string>>>();
assert<Equals<ReturnType<typeof api.init>, Promise<void>>>();

assert<Equals<Parameters<typeof api.parsePackage>, [files: Record<string, string>]>>();

// Spot checks of the serialised shape: camelCase field names throughout.
declare const r: ValidationResult;
const compliant: boolean = r.validation.isCompliant;
for (const cpl of Object.values(r.package.compositionPlaylists)) {
  if (cpl) {
    const title = cpl.contentTitle;
    void title;
  }
}
const kind: "assetmap" | "pkl" | "cpl" | "volindex" | "opl" | "scm" | "ttml" | undefined = r.document?.kind;
void compliant, kind;

// @ts-expect-error — not a core spec edition
api.validatePackage({}, null, { coreSpec: "v2019" });
// @ts-expect-error — not a rule severity
api.validatePackage({}, null, { rules: { SegmentDuration: "fatal" } });
// @ts-expect-error — the disk checks need the package files
api.validatePackage({}, null, { skipHashes: true });
// @ts-expect-error — one document has no packages it depends on
api.validateDocument("<x/>", { with: [] });
const opts: ValidateOptions = { coreSpec: "v2016" };
void opts;

const c: "ST2067-2/FileNotFound" = api.codes.ST2067_2.FileNotFound;
void c;
