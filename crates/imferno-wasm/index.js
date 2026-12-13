/**
 * Auto-initializing IMF Parser
 *
 * Automatically handles WASM initialization so developers
 * don't have to deal with init() functions or WASM buffers.
 */
import wasmInit, * as wasm from './imferno_wasm.js';
import { readFileSync } from 'fs';
import { fileURLToPath } from 'url';
import path from 'path';

let initPromise = null;

function ensureInit() {
    if (!initPromise) {
        if (typeof process !== 'undefined' && process.versions && process.versions.node) {
            try {
                const __dirname = path.dirname(fileURLToPath(import.meta.url));
                const wasmPath = path.join(__dirname, 'imferno_wasm_bg.wasm');
                const wasmBuffer = readFileSync(wasmPath);
                initPromise = wasmInit({ module_or_path: wasmBuffer });
            } catch (error) {
                console.error('Failed to load WASM in Node.js:', error);
                throw error;
            }
        } else {
            initPromise = wasmInit();
        }
    }
    return initPromise;
}

// Format a validation result as a human-readable string
export async function formatReport(report) {
    await ensureInit();
    return wasm.formatReport(report);
}

// Parse an IMF package, returning the full Imferno struct (no validation)
export async function parsePackage(files) {
    await ensureInit();
    return wasm.parsePackage(files);
}

// Parse + validate a package — returns { package, validation }. With
// `files` (random access to every package file, XML and MXF) also presence,
// size, the MXF checks and, unless skipHashes, the hashes
export async function validatePackage(xml, files, options) {
    await ensureInit();
    return wasm.validatePackage(xml, files, options);
}

// Validate one document on its own, its type told from its root element
export async function validateDocument(xml, options) {
    await ensureInit();
    return wasm.validateDocument(xml, options);
}

// The same, for a document of one type
export async function validateAssetMap(xml, options) {
    await ensureInit();
    return wasm.validateAssetMap(xml, options);
}

export async function validatePkl(xml, options) {
    await ensureInit();
    return wasm.validatePkl(xml, options);
}

export async function validateCpl(xml, options) {
    await ensureInit();
    return wasm.validateCpl(xml, options);
}

export async function validateVolIndex(xml, options) {
    await ensureInit();
    return wasm.validateVolIndex(xml, options);
}

export async function validateOpl(xml, options) {
    await ensureInit();
    return wasm.validateOpl(xml, options);
}

export async function validateScm(xml, options) {
    await ensureInit();
    return wasm.validateScm(xml, options);
}

// A timed text (TTML) document on its own, with the images it references
// by relative path ({ path: Uint8Array }, or null when not given)
export async function validateTimedText(xml, images, options) {
    await ensureInit();
    return wasm.validateTimedText(xml, images ?? null, options);
}

// Validation findings as a SARIF 2.1.0 log
export async function toSarif(report) {
    await ensureInit();
    return wasm.toSarif(report);
}

// The rule catalogue (one entry per rule, with its per-edition table)
export async function listRules() {
    await ensureInit();
    return wasm.listRules();
}

// Rules config file (the CLI's --rules-config): parse it, or write one
export async function parseRulesConfig(text) {
    await ensureInit();
    return wasm.parseRulesConfig(text);
}

export async function formatRulesConfig(rules) {
    await ensureInit();
    return wasm.formatRulesConfig(rules);
}

// Utility
export async function getVersion() {
    await ensureInit();
    return wasm.getVersion();
}

// Typed validation codes
export { codes } from './codes.js';

/**
 * Initialise the WASM module explicitly (optional — every function does it on
 * first use). Pass the `.wasm` bytes or a compiled module to skip fetching.
 */
export function init(wasmBytes) {
    if (!initPromise) {
        initPromise = wasmInit(wasmBytes === undefined ? undefined : { module_or_path: wasmBytes });
    }
    return initPromise.then(() => undefined);
}
