// The playground examples: each package, built in memory by
// imferno-examples-wasm, validated by imferno-wasm as the playground does
// (validatePackageFiles over every file of the package, as for a dropped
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

/** The built package of example `id`, validated as the playground validates it. */
function validateFiles(id, files) {
    const xml = {};
    const map = {};
    const decoder = new TextDecoder();
    for (const f of files) {
        const key = `${id}/${f.name}`;
        if (!f.name.includes('/') && f.name.toLowerCase().endsWith('.xml')) xml[key] = decoder.decode(f.data);
        map[key] = { size: f.data.length, read: (offset, length) => f.data.subarray(offset, offset + length) };
    }
    return wasm.validatePackageFiles(xml, map, { rules: {}, skipHashes: false });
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
            expect(e.id).toMatch(/^[a-z0-9-]+-[0-9a-f]{8}$/);
            expect(e.recipe).toBeUndefined();
        }
    });

    it('lists every example of the index', () => {
        const index = JSON.parse(readFileSync(path.resolve(__dirname, '../../../corpus/recipes/examples.json'), 'utf-8'));
        expect(examples.listExamples().length).toBe(index.examples.length);
    });

    it('builds each package with its Asset Map, and validation gives exactly the expected outcome', () => {
        const list = examples.listExamples();
        // The codes of a package, by case ID: a fault is compared with the
        // package it changes one thing of.
        const seen = new Map();
        const codesOf = (id) => {
            if (!seen.has(id)) seen.set(id, new Set(findings(validateFiles(id, examples.buildExample(id)).validation).map((i) => i.code)));
            return seen.get(id);
        };
        for (const e of list) {
            const files = examples.buildExample(e.id);
            const names = files.map((f) => f.name);
            expect(names).toContain('ASSETMAP.xml');
            expect(names.some((n) => n.endsWith('.mxf'))).toBe(true);
            const result = validateFiles(e.id, files);
            const v = result.validation;
            // The MXF files the checks read have their outline, as the
            // file browser shows it.
            expect(Object.keys(result.mxf).length, e.id).toBeGreaterThan(0);
            const codes = new Set(findings(v).map((i) => i.code));
            seen.set(e.id, codes);
            if (e.expected === null) {
                expect([...v.critical, ...v.errors], e.id).toEqual([]);
                continue;
            }
            expect(e.base, e.id).toBeTruthy();
            const base = codesOf(e.base);
            const gained = [...codes].filter((c) => !base.has(c)).sort();
            const lost = [...base].filter((c) => !codes.has(c)).sort();
            // A rule may come with other findings by necessity (expected.also).
            expect(gained, `${e.id} against ${e.base}: gained`).toEqual([e.expected.code, ...(e.expected.also ?? [])].sort());
            expect(lost, `${e.id} against ${e.base}: lost`).toEqual([]);
            for (const h of findings(v).filter((i) => i.code === e.expected.code)) {
                expect(h.severity, e.id).toBe(e.expected.severity);
            }
        }
        // Each of the examples is built and validated in turn.
    }, 300_000);

    it('rejects an unknown case', () => {
        expect(() => examples.buildExample('no-such-case-00000000')).toThrow();
    });
});
