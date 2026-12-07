// The JS API uses camelCase field names: no snake_case or PascalCase key
// anywhere in what the module returns. Map keys (file names, rule codes,
// UUIDs) are data and keep their spelling, but none of them is a snake_case
// or PascalCase identifier; the PascalCase keys that do occur are the enum
// variant names in PASCAL_ALLOWED.
import { describe, it, expect, beforeAll } from 'vitest';
import { readFileSync, readdirSync } from 'fs';
import { fileURLToPath } from 'url';
import path from 'path';

import wasmInit, * as wasm from '../imferno_wasm.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const testData = path.resolve(__dirname, '../../../test-data');

beforeAll(async () => {
    await wasmInit(readFileSync(path.join(__dirname, '..', 'imferno_wasm_bg.wasm')));
});

const SNAKE = /^[a-z][a-z0-9]*(_[a-z0-9]+)+$/;
const PASCAL = /^[A-Z][a-z][A-Za-z0-9]*$/;
// Enum variant names that serde writes as an object key ({ Variant: payload }).
const PASCAL_ALLOWED = new Set(['Other', 'Unknown']);

/** Every snake_case or PascalCase field name in `value`, with its path. */
function badKeys(value, at = '', out = []) {
    if (Array.isArray(value)) value.forEach((v, i) => badKeys(v, `${at}[${i}]`, out));
    else if (value && typeof value === 'object') {
        for (const [k, v] of Object.entries(value)) {
            if (SNAKE.test(k) || (PASCAL.test(k) && !PASCAL_ALLOWED.has(k))) out.push(`${at}.${k}`);
            badKeys(v, `${at}.${k}`, out);
        }
    }
    return out;
}

function findPackages(dir) {
    const out = [];
    for (const e of readdirSync(dir, { withFileTypes: true })) {
        const p = path.join(dir, e.name);
        if (e.isDirectory()) out.push(...findPackages(p));
        else if (/^assetmap/i.test(e.name) && !out.includes(dir)) out.push(dir);
    }
    return out;
}

function readXmlFiles(dir) {
    const files = {};
    for (const f of readdirSync(dir)) {
        if (f.toLowerCase().endsWith('.xml')) files[f] = readFileSync(path.join(dir, f), 'utf-8');
    }
    return files;
}

const meridian = readXmlFiles(path.join(testData, 'MERIDIAN_161006'));

/** Files given as `{ size, read }`, for validatePackage with the package files. */
function inMemory(files) {
    const out = {};
    for (const [name, text] of Object.entries(files)) {
        const bytes = new TextEncoder().encode(text);
        out[name] = { size: bytes.length, read: (offset, length) => bytes.slice(offset, offset + length) };
    }
    return out;
}

describe('camelCase keys', () => {
    it.each(findPackages(testData).map((p) => [p.slice(testData.length + 1), p]))(
        'validatePackage(%s) has no snake_case or PascalCase key',
        (_, dir) => {
            const result = wasm.validatePackage(readXmlFiles(dir), null, { aggregateRepeats: true });
            expect(badKeys(result)).toEqual([]);
        },
    );

    it('every entry point returns camelCase keys', () => {
        // An unknown rules key gives a ruleWarnings entry; an override gives
        // a suppressed finding with a context.
        const options = { rules: { BogusKey: 'off', 'ST2067-3/SegmentDuration': 'off' } };
        for (const [name, value] of [
            ['validatePackage', wasm.validatePackage(meridian, null, options)],
            ['validateDocument', wasm.validateDocument(meridian['ASSETMAP.xml'], options)],
            ['validateCpl', wasm.validateCpl(meridian['CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml'], options)],
            ['parsePackage', wasm.parsePackage(meridian)],
            ['listRules', wasm.listRules()],
            ['validatePackage with files', wasm.validatePackage(meridian, inMemory(meridian), options)],
        ]) {
            expect(badKeys(value), name).toEqual([]);
        }
    });
});

describe('a typical consumer', () => {
    it('validates, reads the verdict and findings, and formats them', () => {
        const result = wasm.validatePackage(meridian);
        const { validation } = result;
        expect(typeof validation.isCompliant).toBe('boolean');
        expect(typeof validation.isPlayable).toBe('boolean');
        expect(typeof validation.isFullyValidated).toBe('boolean');
        for (const issue of [...validation.critical, ...validation.errors, ...validation.warnings]) {
            expect(typeof issue.code).toBe('string');
            expect(typeof issue.message).toBe('string');
            expect(issue.severity).toMatch(/^(Critical|Error|Warning|Info)$/);
        }
        const [cpl] = Object.values(result.package.compositionPlaylists);
        expect(cpl.contentTitle).toBeTruthy();
        expect(cpl.segmentList.segments.length).toBeGreaterThan(0);

        // The result goes back in as returned.
        expect(wasm.formatReport(result)).toContain('ASSETMAP.xml');
        expect(wasm.toSarif(result).runs[0].results.length).toBeGreaterThan(0);
    });
});
