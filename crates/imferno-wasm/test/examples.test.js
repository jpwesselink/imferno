// The playground examples: each package, built in memory by
// imferno-examples-wasm, validated by imferno-wasm as the playground does
// (XML documents only), gives the outcome its index entry names.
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

function validateFiles(files) {
    const xml = {};
    const decoder = new TextDecoder();
    for (const f of files) {
        if (f.name.toLowerCase().endsWith('.xml')) xml[f.name] = decoder.decode(f.data);
    }
    return wasm.validate(xml, { rules: { FileNotFound: 'info' } }).validation;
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
            const v = validateFiles(files);
            if (e.expected === null) {
                expect([...v.critical, ...v.errors], e.id).toEqual([]);
            } else {
                const hits = findings(v).filter((i) => i.code === e.expected.code);
                expect(hits.length, `${e.id}: ${e.expected.code}`).toBeGreaterThan(0);
                for (const h of hits) expect(h.severity, e.id).toBe(e.expected.severity);
            }
        }
        // Each of the ~250 examples is built and validated in turn.
    }, 60_000);

    it('rejects an unknown case', () => {
        expect(() => examples.buildExample('no-such-case-00000000')).toThrow();
    });
});
