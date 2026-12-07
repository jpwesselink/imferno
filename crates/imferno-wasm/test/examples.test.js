// The playground examples: each package, built in memory by
// imferno-examples-wasm, validated by imferno-wasm as the playground does
// (validatePackage with the package files over every file of the package, as for a dropped
// folder, with the hashes verified), gives the outcome its index entry
// names: a valid package has no Error, and a package with one fault adds
// exactly that finding to the package it changes, and loses none.
//
// Needs crates/imferno-examples-wasm/pkg (wasm-pack build --target web).

import { describe, it, expect, beforeAll } from 'vitest';
import { existsSync, readFileSync } from 'fs';
import { fileURLToPath } from 'url';
import path from 'path';

import wasmInit, * as wasm from '../imferno_wasm.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const examplesPkg = path.resolve(__dirname, '../../imferno-examples-wasm/pkg');

let examples;

beforeAll(async () => {
    await wasmInit(readFileSync(path.join(__dirname, '..', 'imferno_wasm_bg.wasm')));
    if (!existsSync(examplesPkg)) {
        throw new Error(`build ${examplesPkg} first (wasm-pack build --target web)`);
    }
    examples = await import(path.join(examplesPkg, 'imferno_examples_wasm.js'));
    await examples.default(readFileSync(path.join(examplesPkg, 'imferno_examples_wasm_bg.wasm')));
});

/** The built package of example `name`, validated as the playground validates it. */
function validateFiles(name, files) {
    const xml = {};
    const map = {};
    const decoder = new TextDecoder();
    for (const f of files) {
        const key = `${name}/${f.name}`;
        if (!f.name.includes('/') && f.name.toLowerCase().endsWith('.xml')) xml[key] = decoder.decode(f.data);
        map[key] = { size: f.data.length, read: (offset, length) => f.data.subarray(offset, offset + length) };
    }
    return wasm.validatePackage(xml, map, { rules: {}, skipHashes: false });
}

function findings(v) {
    return [...v.critical, ...v.errors, ...v.warnings, ...v.info];
}

describe('playground examples', () => {
    it('lists valid packages and one-fault packages', () => {
        const list = examples.listExamples();
        expect(list.some((e) => e.kind === 'preset')).toBe(true);
        expect(list.some((e) => e.kind === 'mutation')).toBe(true);
        for (const e of list) {
            expect(e.name).toMatch(/^(presets|mutations\/[a-z0-9-]+)\/[a-z0-9-]+$/);
            expect(e.recipe).toBeUndefined();
        }
    });

    it('lists every example of the index', () => {
        const index = JSON.parse(readFileSync(path.resolve(__dirname, '../../../corpus/recipes/examples.json'), 'utf-8'));
        expect(examples.listExamples().length).toBe(index.examples.length);
    });

    it('builds each package with its Asset Map, and validation gives exactly the expected outcome', () => {
        const list = examples.listExamples();
        // The codes of a package, by case name: a fault is compared with the
        // package it changes one thing of.
        const seen = new Map();
        const codesOf = (name) => {
            if (!seen.has(name)) seen.set(name, new Set(findings(validateFiles(name, examples.buildExample(name)).validation).map((i) => i.code)));
            return seen.get(name);
        };
        for (const e of list) {
            const files = examples.buildExample(e.name);
            const names = files.map((f) => f.name);
            // The Asset Map, named exactly so but in one example (AssetMapFileName).
            expect(names.some((n) => n.toLowerCase() === 'assetmap.xml')).toBe(true);
            expect(names.some((n) => n.endsWith('.mxf'))).toBe(true);
            const result = validateFiles(e.name, files);
            const v = result.validation;
            // The MXF files the checks read have their outline, as the
            // file browser shows it.
            expect(Object.keys(result.mxf).length, e.name).toBeGreaterThan(0);
            const codes = new Set(findings(v).map((i) => i.code));
            seen.set(e.name, codes);
            if (e.expected === null) {
                expect([...v.critical, ...v.errors], e.name).toEqual([]);
                continue;
            }
            expect(e.base, e.name).toBeTruthy();
            const base = codesOf(e.base);
            const gained = [...codes].filter((c) => !base.has(c)).sort();
            const lost = [...base].filter((c) => !codes.has(c)).sort();
            // A rule may come with other findings by necessity (expected.also).
            expect(gained, `${e.name} against ${e.base}: gained`).toEqual([e.expected.code, ...(e.expected.also ?? [])].sort());
            expect(lost, `${e.name} against ${e.base}: lost`).toEqual([]);
            for (const h of findings(v).filter((i) => i.code === e.expected.code)) {
                expect(h.severity, e.name).toBe(e.expected.severity);
            }
        }
        // Each of the examples is built and validated in turn.
    }, 300_000);

    it('rejects an unknown case', () => {
        expect(() => examples.buildExample('presets/no-such-case')).toThrow();
    });
});
