// Contract test: what the WASM bindings return must conform to the types
// declared in types.d.ts (generated from the Rust types and shared with
// @imferno/node). The JSON Schema is derived from the .d.ts itself, with
// closed objects, so a drift between declaration and serialisation fails here.
import { describe, it, expect, beforeAll } from 'vitest';
import { readFileSync, readdirSync } from 'fs';
import { fileURLToPath } from 'url';
import path from 'path';
import Ajv from 'ajv';
import { createGenerator } from 'ts-json-schema-generator';
import { execFileSync } from 'child_process';
import { createRequire } from 'module';
import ts from 'typescript';
import { inspectDeclarations } from '../../../scripts/dts-contract.mjs';
import * as api from '../index.js';

import wasmInit, * as wasm from '../imferno_wasm.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const testData = path.resolve(__dirname, '../../../test-data');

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

const packages = findPackages(testData).sort();
const validators = {};

function check(typeName, value, label) {
    const v = validators[typeName];
    if (!v(value)) {
        const errs = v.errors
            .slice(0, 10)
            .map((e) => `  ${e.instancePath || '/'} ${e.message} ${JSON.stringify(e.params)}`)
            .join('\n');
        throw new Error(`${label}: output violates declared type ${typeName}\n${errs}`);
    }
}

beforeAll(async () => {
    await wasmInit(readFileSync(path.join(__dirname, '..', 'imferno_wasm_bg.wasm')));
    const schema = createGenerator({
        path: path.join(__dirname, '..', 'types.d.ts'),
        type: '*',
        expose: 'export',
        additionalProperties: false,
        skipTypeCheck: true,
        topRef: true,
    }).createSchema('*');
    const ajv = new Ajv({ strict: false, allErrors: true });
    ajv.addSchema(schema, 'types');
    for (const t of ['ValidationResult', 'Imferno']) {
        validators[t] = ajv.getSchema(`types#/definitions/${t}`);
        if (!validators[t]) throw new Error(`type ${t} not found in types.d.ts`);
    }
}, 120_000);

describe('declarations', () => {
    const entry = path.join(__dirname, '..', 'index.d.ts');

    it('type-check (tsc, strict) including the type-level contract', () => {
        const tsc = createRequire(import.meta.url).resolve('typescript/bin/tsc');
        execFileSync(process.execPath, [tsc, '-p', path.join(__dirname, 'tsconfig.json')], { stdio: 'pipe' });
    }, 120_000);

    it('reach no `any` from any export (functions, properties, nested types)', () => {
        expect(inspectDeclarations(ts, entry).anyPaths).toEqual([]);
    });

    it('declare exactly the values index.js exports', () => {
        expect(inspectDeclarations(ts, entry).valueExports).toEqual(Object.keys(api).sort());
    });
});

describe('WASM outputs conform to types.d.ts', () => {
    it('finds the test-data packages', () => {
        expect(packages.length).toBeGreaterThan(20);
    });

    it.each(packages.map((p) => [p.slice(testData.length + 1), p]))('%s', (_name, dir) => {
        const files = readXmlFiles(dir);
        const result = wasm.validatePackage(files, undefined, undefined);
        check('ValidationResult', result, 'validatePackage');
        // formatReport accepts what validatePackage returns.
        expect(typeof wasm.formatReport(result)).toBe('string');
        check(
            'ValidationResult',
            wasm.validatePackage(files, null, { aggregateRepeats: true }),
            'validatePackage(aggregateRepeats)',
        );
        for (const [name, xml] of Object.entries(files)) {
            const doc = wasm.validateDocument(xml, undefined);
            check('ValidationResult', doc, `validateDocument(${name})`);
            expect(typeof wasm.formatReport(doc)).toBe('string');
        }
        let parsed;
        try {
            parsed = wasm.parsePackage(files);
        } catch {
            // Unparseable packages reject; validatePackage() above still covered them.
        }
        if (parsed !== undefined) {
            check('Imferno', parsed, 'parsePackage');
        }
    });

    it('the S-ADM fixture exercises the ExtensionSequence shape', () => {
        const files = readXmlFiles(path.join(testData, 'SADM/ST2067-203_audio_track_file__compliant'));
        const result = wasm.validatePackage(files, undefined, undefined);
        check('ValidationResult', result, 'validatePackage(SADM)');
        const [cpl] = Object.values(result.package.compositionPlaylists);
        const ext = cpl.segmentList.segments[0].sequenceList.extensionSequences;
        expect(ext).toHaveLength(1);
        expect(ext[0].name).toBe('MGASADMSignalSequence');
        expect(ext[0].namespace).toBe('http://www.smpte-ra.org/ns/2067-203/2022');
        expect(ext[0].resourceList.resources[0].sourceEncoding).toBe('27487f12-11ac-48a6-b415-8a4322456bc6');
        expect(result.validation.errors.map((i) => i.code)).not.toContain(
            'ST2067-3:2020:6.1.10.1/DanglingEssenceDescriptor',
        );
        // The S-ADM content is not validated: compliant for what was checked,
        // but not fully validated.
        expect(result.validation.warnings.map((i) => i.code)).toContain(
            'IMFERNO:Cpl/ExtensionSequenceNotValidated',
        );
        expect(result.validation.isCompliant).toBe(true);
        expect(result.validation.isFullyValidated).toBe(false);
    });

    it('degenerate inputs still return a ValidationResult', () => {
        check('ValidationResult', wasm.validatePackage({}, undefined, undefined), 'validatePackage({})');
        check(
            'ValidationResult',
            wasm.validatePackage({ 'ASSETMAP.xml': '<not-xml' }, undefined, undefined),
            'validatePackage(garbage)',
        );
        check('ValidationResult', wasm.validateDocument('<not-xml', undefined), 'validateDocument(garbage)');
        check('ValidationResult', wasm.validateCpl('<AssetMap/>', undefined), 'validateCpl(an Asset Map)');
    });
});
