/**
 * Auto-initializing imferno WASM bindings.
 *
 * Every function initialises the WASM module on first use, so all of them
 * return Promises. Value types (`ValidationResult`, `Imferno`,
 * `ValidateOptions`, ...) live in ./types.d.ts, generated from the Rust types
 * by `cargo xtask generate-types-ts` and shared verbatim with @imferno/node.
 */

import type {
    Imferno,
    MxfOutline,
    RuleInfo,
    RulesConfig,
    TimedTextOptions,
    ValidateOptions,
    ValidationReport,
    ValidationResult,
} from './types.js';

export * from './types.js';

/**
 * A package file read by random access. `read` is synchronous and returns
 * the `length` bytes at `offset` (fewer only at the end of the file); in a
 * browser worker, `new FileReaderSync().readAsArrayBuffer(file.slice(offset,
 * offset + length))`.
 */
export interface PackageFile {
    size: number;
    read(offset: number, length: number): Uint8Array;
}

/** Options of `validatePackage` given the package files: those of the XML alone, and the disk checks. */
export interface PackageFileOptions extends ValidateOptions {
    /** Do not hash the files (hashing reads every file whole). Default: `false`. */
    skipHashes?: boolean;
    /**
     * Skip presence, size, hash and MXF checks. The result then carries an
     * `IMFERNO:Package/DiskChecksNotRun` notice and `isFullyValidated` is
     * false. Default: `false`.
     */
    skipDiskChecks?: boolean;
}

/** What was read of one file: by the checks (`bytes` in `reads`) and by hashing. */
export interface PackageFileReads {
    bytes: number;
    reads: number;
    hashed: number;
    /** A check wanted more of the file than may be read (64 MiB, 10 000 reads). */
    limited: boolean;
}

/** Options for one document (`validateDocument` and the typed document functions): no `with`, which only a package has. */
export type DocumentValidateOptions = Omit<ValidateOptions, 'with'> & TimedTextOptions;

/** The result of `validatePackage` given the package files. */
export type PackageFilesResult = ValidationResult & {
    reads: Record<string, PackageFileReads>;
    mxf: Record<string, MxfOutline>;
    mxfErrors: Record<string, string>;
};

/**
 * Parse and validate an IMF package. This is the recommended entry point
 * for a package. Parse failures are reported as findings in `validation`,
 * not thrown.
 *
 * Without `files` only the XML is checked: the MXF Track Files are not
 * read, so the result carries an `IMFERNO:Package/DiskChecksNotRun` notice
 * and `isFullyValidated` is false.
 *
 * With `files` (every file of the package, XML and MXF, read by random
 * access) the package is validated as the CLI validates a package folder:
 * asset presence and size, the MXF checks (on the partition packs, header
 * metadata, index tables and Random Index Pack of each MXF file, not the
 * whole file) and, unless `skipHashes`, the hashes. The result then also
 * has `reads`, and `mxf`, which maps the path of each MXF Track File the
 * checks read to its outline (partitions, header metadata, index tables,
 * essence, Random Index Pack), built from what the checks read; what they
 * did not read is marked `not_read`. An outline that could not be handed
 * over is left out of `mxf`, with the reason in `mxfErrors` under its path.
 * The build without the MXF checks rejects `files`.
 * @param xml Object mapping file paths (`MyPackage/ASSETMAP.xml`) to XML text
 * @param files Every file of the package, XML and MXF, by the same paths
 * @param options Optional validation options (spec selection, rules)
 * @returns `{ package, validation }` — the full parsed package and all findings.
 */
export function validatePackage(
    xml: Record<string, string>,
    files?: null,
    options?: ValidateOptions | null,
): Promise<ValidationResult>;
export function validatePackage(
    xml: Record<string, string>,
    files: Record<string, PackageFile>,
    options?: PackageFileOptions | null,
): Promise<PackageFilesResult>;

/**
 * Validate one IMF document on its own (an Asset Map, Packing List,
 * Composition Playlist, Volume Index, Output Profile List or Sidecar
 * Composition Map), its type told from its root element.
 *
 * Its schema and its own rules are checked; what needs the rest of the
 * package (cross-references, Track Files, hashes, MXF) is not, and the
 * result says so with an `IMFERNO:Package/PackageChecksNotRun` notice
 * (`isFullyValidated` is false). A document of no known type is a
 * `ParseError` finding, not a rejection.
 * @param xml The document's XML text
 * @param options Optional validation options (spec selection, rules)
 * @returns `{ package, validation, document }`: the package holds just that document.
 */
export function validateDocument(xml: string, options?: DocumentValidateOptions | null): Promise<ValidationResult>;

/** `validateDocument` for an Asset Map; a document with another root element is validated as one too (a `DocumentTypeMismatch` finding says what it is). */
export function validateAssetMap(xml: string, options?: DocumentValidateOptions | null): Promise<ValidationResult>;
/** `validateDocument` for a Packing List; a document with another root element is validated as one too (a `DocumentTypeMismatch` finding says what it is). */
export function validatePkl(xml: string, options?: DocumentValidateOptions | null): Promise<ValidationResult>;
/** `validateDocument` for a Composition Playlist; a document with another root element is validated as one too (a `DocumentTypeMismatch` finding says what it is). */
export function validateCpl(xml: string, options?: DocumentValidateOptions | null): Promise<ValidationResult>;
/** `validateDocument` for a Volume Index; a document with another root element is validated as one too (a `DocumentTypeMismatch` finding says what it is). */
export function validateVolIndex(xml: string, options?: DocumentValidateOptions | null): Promise<ValidationResult>;
/** `validateDocument` for an Output Profile List; a document with another root element is validated as one too (a `DocumentTypeMismatch` finding says what it is). */
export function validateOpl(xml: string, options?: DocumentValidateOptions | null): Promise<ValidationResult>;
/** `validateDocument` for a Sidecar Composition Map; a document with another root element is validated as one too (a `DocumentTypeMismatch` finding says what it is). */
export function validateScm(xml: string, options?: DocumentValidateOptions | null): Promise<ValidationResult>;

/**
 * Validate a timed text (TTML, IMSC) document on its own, not in a Timed
 * Text Track File: it gets the checks a Track File's document gets under
 * the ST 2067-2 edition that cites its IMSC version, with the same rule
 * codes, except those that need the Track File (a `PackageChecksNotRun`
 * notice lists them). `validateDocument` validates one too, without its
 * images.
 * @param xml The document's text
 * @param images The images it references, by path relative to the
 *   document (`{ "img/1.png": bytes }`); `null` when not given: they are
 *   then not checked, and the result says so. An image referenced but not
 *   given is a `TimedTextImageMissing` warning; one by a path that leaves
 *   the document's folder (or no relative path) a `TimedTextImageNotRead`
 *   notice.
 * @param options As for `validateDocument`, and `imsc` and `imscProfile`;
 *   without them the document's own profile signalling is read
 * @returns `{ package, validation, document, timedText }`.
 */
export function validateTimedText(
    xml: string,
    images?: Record<string, Uint8Array> | null,
    options?: DocumentValidateOptions | null,
): Promise<ValidationResult>;

/**
 * Parse an IMF package without validating it.
 * @param files Object mapping filenames to XML string content
 * @returns The full parsed package. Rejects if the package cannot be parsed.
 */
export function parsePackage(files: Record<string, string>): Promise<Imferno>;

/**
 * Pretty-print a validation result as a human-readable string.
 * @param report The object `validatePackage`, `validateDocument` or a typed document function returned.
 */
export function formatReport(report: ValidationResult): Promise<string>;

/** A SARIF 2.1.0 log (https://docs.oasis-open.org/sarif/sarif/v2.1.0/). */
export interface SarifLog {
    $schema?: string;
    version: "2.1.0";
    runs: Array<Record<string, unknown>>;
}

/**
 * Convert a validation result to a SARIF 2.1.0 log: rules by rule id
 * (`ST2067-3/SegmentDuration`), each finding pointing at the applied
 * edition's clause in that edition's taxonomy (`ST2067-3:2016`).
 * @param report The object a `validate*` function returned, or its `validation`.
 */
export function toSarif(report: ValidationResult | ValidationReport): Promise<SarifLog>;

/** The rule catalogue: one entry per rule, with its per-edition table. */
export function listRules(): Promise<RuleInfo[]>;

/**
 * Read a rules config file (the JSON `imferno validate --rules-config` takes)
 * with the CLI's parser. Every key must select a rule, edition or spec.
 * Rejects with a message naming each bad key or severity.
 */
export function parseRulesConfig(text: string): Promise<RulesConfig>;

/**
 * Write rules as a rules config file: sorted, pretty-printed JSON that
 * `imferno validate --rules-config <file>` reads back unchanged.
 */
export function formatRulesConfig(rules: RulesConfig): Promise<string>;

/** Get the library version */
export function getVersion(): Promise<string>;

/**
 * Initialise the WASM module explicitly. Optional: every function initialises
 * on first use. Pass the `.wasm` bytes to avoid fetching them.
 */
export function init(wasmBytes?: ArrayBuffer | ArrayBufferView): Promise<void>;

/** Rule ids (`SPEC/Name`) per spec, for use as rules-config keys */
export { codes } from './codes.js';
