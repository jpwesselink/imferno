/* tslint:disable */
/* eslint-disable */

/**
 * Format a validation result as a human-readable string.
 *
 * Pass the object `validatePackage`, `validateDocument` or a typed
 * document function returned.
 */
export function formatReport(report: any): string;

/**
 * Write a rules object (key to severity) as a rules config file: the text
 * `imferno validate --rules-config <file>` reads back unchanged.
 */
export function formatRulesConfig(rules: any): string;

/**
 * The version of this package. The publish workflow passes the npm version
 * in `IMFERNO_VERSION` at build time, because it differs from the crate
 * version (beta builds, for one). A local build reports the crate version.
 */
export function getVersion(): string;

/**
 * Initialize the WASM module
 */
export function init(): void;

/**
 * The rule catalogue: one entry per rule with its per-edition table.
 */
export function listRules(): any;

/**
 * Parse an IMF package from in-memory files, returning the full parsed package.
 *
 * Returns the complete `Imferno` struct with all essence descriptors,
 * locales, content versions, etc., without validating it.
 */
export function parsePackage(files: any): any;

/**
 * Read a rules config file (JSON text) with the CLI's parser. Every key
 * must select a rule, edition or spec of the catalogue. Returns the rules
 * object (key to severity); throws a readable message naming each bad key.
 */
export function parseRulesConfig(text: string): any;

/**
 * Convert a validation result (or its `validation` report) to a SARIF 2.1.0 log.
 */
export function toSarif(report: any): any;

/**
 * `validateDocument` for an Asset Map.
 */
export function validateAssetMap(xml: string, options: any): any;

/**
 * `validateDocument` for a Composition Playlist.
 */
export function validateCpl(xml: string, options: any): any;

/**
 * Validate one IMF document on its own (an Asset Map, Packing List,
 * Composition Playlist, Volume Index, Output Profile List or Sidecar
 * Composition Map), its type told from its root element.
 *
 * Its schema and its own rules are checked; what needs the rest of the
 * package (cross-references, Track Files, hashes, MXF) is not, and the
 * report says so with `IMFERNO:Package/PackageChecksNotRun`
 * (`isFullyValidated` is false). Returns `{ package, validation, document }`:
 * the package holds just that document. A document of no known type is a
 * `ParseError` finding. A typed function validates the document as its
 * type also when the root element is another: a `DocumentTypeMismatch`
 * finding says what it is, and the schema and reader of that type report
 * what is wrong with it.
 *
 * Options: `coreSpec`, `cplSpec`, `iabSpec`, `app2eSpec`, `rules`,
 * `aggregateRepeats`.
 */
export function validateDocument(xml: string, options: any): any;

/**
 * `validateDocument` for an Output Profile List.
 */
export function validateOpl(xml: string, options: any): any;

/**
 * Parse and validate an IMF package. This is the recommended entry point
 * for a package.
 *
 * `xml` maps each XML file of the package to its text. Without `files`,
 * only the XML is checked: the MXF Track Files are not read, so the report
 * carries an `IMFERNO:Package/DiskChecksNotRun` notice and is not fully
 * validated. With `files` (every file of the package, read by random
 * access, as `{ size, read(offset, length) }`), the disk and MXF checks run
 * too, as the CLI runs them on a package folder.
 *
 * Options: `coreSpec`, `cplSpec`, `iabSpec`, `app2eSpec`, `rules`,
 * `aggregateRepeats`, `with`; with `files` also `skipHashes` and
 * `skipDiskChecks`.
 */
export function validatePackage(xml: any, files: any, options: any): any;

/**
 * `validateDocument` for a Packing List.
 */
export function validatePkl(xml: string, options: any): any;

/**
 * `validateDocument` for a Sidecar Composition Map.
 */
export function validateScm(xml: string, options: any): any;

/**
 * Validate a timed text (TTML, IMSC) document on its own, not in a Timed
 * Text Track File: it gets the checks a Track File's document gets under
 * the ST 2067-2 edition that cites its IMSC version, with the same rule
 * codes, except those that need the Track File (a
 * `PackageChecksNotRun` notice lists them).
 *
 * `images`: the images it references, `{ "relative/path.png": Uint8Array }`
 * by their path relative to the document; `null` or `undefined` when they
 * are not given (they are then not checked, and the report says so). An
 * image referenced but not given is a `TimedTextImageMissing` warning;
 * one by a path that leaves the document's folder (or no relative path)
 * a `TimedTextImageNotRead` notice.
 *
 * Options: those of `validateDocument`, and `imsc` (`"1.0"` or `"1.1"`)
 * and `imscProfile` (`"text"` or `"image"`); without them the document's
 * own profile signalling is read. Returns `{ package, validation,
 * document, timedText }`.
 */
export function validateTimedText(xml: string, images: any, options: any): any;

/**
 * `validateDocument` for a Volume Index.
 */
export function validateVolIndex(xml: string, options: any): any;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly formatReport: (a: number, b: any) => void;
    readonly formatRulesConfig: (a: number, b: any) => void;
    readonly getVersion: (a: number) => void;
    readonly init: () => void;
    readonly listRules: (a: number) => void;
    readonly parsePackage: (a: number, b: any) => void;
    readonly parseRulesConfig: (a: number, b: number, c: number) => void;
    readonly toSarif: (a: number, b: any) => void;
    readonly validateAssetMap: (a: number, b: number, c: number, d: any) => void;
    readonly validateCpl: (a: number, b: number, c: number, d: any) => void;
    readonly validateDocument: (a: number, b: number, c: number, d: any) => void;
    readonly validateOpl: (a: number, b: number, c: number, d: any) => void;
    readonly validatePackage: (a: number, b: any, c: any, d: any) => void;
    readonly validatePkl: (a: number, b: number, c: number, d: any) => void;
    readonly validateScm: (a: number, b: number, c: number, d: any) => void;
    readonly validateTimedText: (a: number, b: number, c: number, d: any, e: any) => void;
    readonly validateVolIndex: (a: number, b: number, c: number, d: any) => void;
    readonly __wbindgen_export: (a: number, b: number) => number;
    readonly __wbindgen_export2: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_export3: (a: number, b: number, c: number) => void;
    readonly __wbindgen_export4: (a: number) => void;
    readonly __wbindgen_export5: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_add_to_stack_pointer: (a: number) => number;
    readonly __wbindgen_export6: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
