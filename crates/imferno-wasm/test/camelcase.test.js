// The JS API uses camelCase field names: no snake_case key anywhere in what
// the module returns. Map keys (file names, rule codes) are data and keep
// their spelling, but none of them is a snake_case identifier.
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

/** Every snake_case key in `value`, with its path. */
function snakeKeys(value, at = '', out = []) {
    if (Array.isArray(value)) value.forEach((v, i) => snakeKeys(v, `${at}[${i}]`, out));
    else if (value && typeof value === 'object') {
        for (const [k, v] of Object.entries(value)) {
            if (SNAKE.test(k)) out.push(`${at}.${k}`);
            snakeKeys(v, `${at}.${k}`, out);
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

describe('camelCase keys', () => {
    it.each(findPackages(testData).map((p) => [p.slice(testData.length + 1), p]))(
        'validate(%s) has no snake_case key',
        (_, dir) => {
            const result = wasm.validate(readXmlFiles(dir), { aggregateRepeats: true });
            expect(snakeKeys(result)).toEqual([]);
        },
    );

    it('every entry point returns camelCase keys', () => {
        // An unknown rules key gives a ruleWarnings entry; an override gives
        // a suppressed finding with a context.
        const options = { rules: { BogusKey: 'off', 'ST2067-3/SegmentDuration': 'off' } };
        for (const [name, value] of [
            ['validate', wasm.validate(meridian, options)],
            ['buildReport', wasm.buildReport(meridian, options)],
            ['parsePackage', wasm.parsePackage(meridian)],
            ['listRules', wasm.listRules()],
        ]) {
            expect(snakeKeys(value), name).toEqual([]);
        }
    });
});

describe('a typical consumer', () => {
    it('validates, reads the verdict and findings, and formats them', () => {
        const result = wasm.validate(meridian);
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
