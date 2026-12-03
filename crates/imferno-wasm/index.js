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

// Build a structured report from an IMF package
export async function buildReport(files, options) {
    await ensureInit();
    return wasm.buildReport(files, options);
}

// Format an ImfReport as a human-readable string
export async function formatReport(report) {
    await ensureInit();
    return wasm.formatReport(report);
}

// Parse an IMF package, returning the full Imferno struct (no validation)
export async function parsePackage(files) {
    await ensureInit();
    return wasm.parsePackage(files);
}

// Parse + validate — returns { package, validation }
export async function validate(files, options) {
    await ensureInit();
    return wasm.validate(files, options);
}

// Parse + validate with random access to every package file (XML and MXF):
// presence, size, MXF checks and, unless skipHashes, hashes
export async function validatePackageFiles(xml, files, options) {
    await ensureInit();
    return wasm.validatePackageFiles(xml, files, options);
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
