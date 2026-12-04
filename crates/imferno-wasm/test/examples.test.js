// The playground examples: each package, built in memory by
// imferno-examples-wasm, validated by imferno-wasm as the playground does
// (validatePackageFiles over every file of the package, as for a dropped
// folder, with the hashes verified), gives the outcome its index entry
// names.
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

    it('builds each package with its Asset Map, and validation gives the expected outcome', () => {
        for (const e of examples.listExamples()) {
            const files = examples.buildExample(e.id);
            const names = files.map((f) => f.name);
            expect(names).toContain('ASSETMAP.xml');
            expect(names.some((n) => n.endsWith('.mxf'))).toBe(true);
            const result = validateFiles(e.id, files);
            const v = result.validation;
            // The MXF files the checks read have their outline, as the
            // file browser shows it.
            expect(Object.keys(result.mxf).length, e.id).toBeGreaterThan(0);
            if (e.expected === null) {
                expect([...v.critical, ...v.errors], e.id).toEqual([]);
            } else {
                const hits = findings(v).filter((i) => i.code === e.expected.code);
                expect(hits.length, `${e.id}: ${e.expected.code}`).toBeGreaterThan(0);
                for (const h of hits) expect(h.severity, e.id).toBe(e.expected.severity);
            }
        }
        // Each of the 570 examples is built and validated in turn.
    }, 300_000);

    it('rejects an unknown case', () => {
        expect(() => examples.buildExample('no-such-case-00000000')).toThrow();
    });
});
