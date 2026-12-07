/* tslint:disable */
/* eslint-disable */

/**
 * Build the package of example `caseName` in memory: an array of
 * `{ name, data }`, `data` a `Uint8Array`: the MXF Track Files, CPLs,
 * Packing List, `ASSETMAP.xml` and `VOLINDEX.xml`.
 */
export function buildExample(caseName: string): Array<any>;

/**
 * The example packages: `{ name, title, kind, standard, description?,
 * rule?, base?, expected }` each, `name` the case name
 * (`presets/app2e2020-base`),
 * where `kind` is `"preset"` (a valid package, `expected` null) or
 * `"mutation"` (one fault: `expected` is `{ code, severity, also? }`, the
 * finding the package adds to the example `base` it changes one thing of,
 * and the codes that come with it by necessity).
 */
export function listExamples(): any;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly buildExample: (a: number, b: number, c: number) => void;
    readonly listExamples: (a: number) => void;
    readonly __wbindgen_export: (a: number) => void;
    readonly __wbindgen_export2: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_add_to_stack_pointer: (a: number) => number;
    readonly __wbindgen_export3: (a: number, b: number) => number;
    readonly __wbindgen_export4: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_export5: (a: number, b: number, c: number) => void;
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
