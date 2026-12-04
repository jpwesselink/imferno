// validatePackageFiles: a package folder validated through random access to
// its files (as the playground reads a dropped folder), against the command
// line tool on the same folder. Runs on the packages present: the builder
// cases in test-data/generated (cargo xtask build-case --all) and a real
// package with large MXF files (test-data/IAB/CompleteIMP); the comparison
// with the CLI needs a built CLI (target/debug/imferno or IMFERNO_CLI).
import { describe, it, expect, beforeAll } from 'vitest';
import { closeSync, existsSync, openSync, readdirSync, readFileSync, readSync, realpathSync, statSync } from 'fs';
import { execFileSync } from 'child_process';
import { fileURLToPath } from 'url';
import path from 'path';

import wasmInit, * as wasm from '../imferno_wasm.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(__dirname, '../../..');
const testData = path.join(root, 'test-data');
const cli = process.env.IMFERNO_CLI ?? [
    path.join(root, 'target/debug/imferno'),
    path.join(root, 'target/release/imferno'),
].find((p) => existsSync(p));

beforeAll(async () => {
    await wasmInit({ module_or_path: readFileSync(path.join(__dirname, '..', 'imferno_wasm_bg.wasm')) });
});

function walk(dir, rel = '') {
    const out = [];
    for (const e of readdirSync(dir, { withFileTypes: true })) {
        if (e.name.startsWith('.')) continue;
        const r = rel ? `${rel}/${e.name}` : e.name;
        if (e.isDirectory()) out.push(...walk(path.join(dir, e.name), r));
        else if (e.isFile()) out.push(r);
    }
    return out;
}

/** The package folder `dir` as validatePackageFiles takes it, keyed `<name>/<path>`. */
function packageOf(dir) {
    const name = path.basename(dir);
    const xml = {};
    const files = {};
    const read = {};
    for (const rel of walk(dir)) {
        const abs = path.join(dir, rel);
        const key = `${name}/${rel}`;
        if (!rel.includes('/') && rel.toLowerCase().endsWith('.xml')) {
            xml[key] = readFileSync(abs, 'utf-8');
        }
        read[key] = 0;
        files[key] = {
            size: statSync(abs).size,
            read(offset, length) {
                const buf = Buffer.alloc(length);
                const fd = openSync(abs, 'r');
                try {
                    const n = readSync(fd, buf, 0, length, offset);
                    read[key] += n;
                    return new Uint8Array(buf.buffer, buf.byteOffset, n);
                } finally {
                    closeSync(fd);
                }
            },
        };
    }
    return { xml, files, read };
}

/** A snake_case field name of the CLI's JSON as the JS API spells it. */
const camel = (k) => (/^[a-z][a-z0-9]*(_[a-z0-9]+)+$/.test(k) ? k.replace(/_([a-z0-9])/g, (_, c) => c.toUpperCase()) : k);

/**
 * Findings as sorted JSON: keys sorted and in camelCase (the CLI writes
 * snake_case), empty items dropped (the two serialisers differ there), and
 * the folder `dir` (as the CLI names it,
 * from the disk root) named as the browser names it (`/<folder name>`).
 */
function findings(validation, dir) {
    const all = ['critical', 'errors', 'warnings', 'info', 'suppressed'].flatMap((k) => validation[k] ?? []);
    const norm = (v) => {
        if (Array.isArray(v)) return v.map(norm);
        if (v && typeof v === 'object') {
            const entries = Object.keys(v)
                .map((k) => [camel(k), norm(v[k])])
                .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
                .filter(([, x]) => x !== null && x !== undefined && !(typeof x === 'object' && !Array.isArray(x) && Object.keys(x).length === 0));
            return Object.fromEntries(entries);
        }
        return v;
    };
    let text = all.map((i) => JSON.stringify(norm(i)));
    if (dir) {
        const name = `/${path.basename(dir)}`;
        for (const d of new Set([realpathSync(dir), dir])) text = text.map((t) => t.split(d).join(name));
    }
    return text.sort();
}

function cliValidation(dir) {
    let out;
    try {
        out = execFileSync(cli, ['validate', dir, '--format', 'json', '--skip-hashes'], {
            maxBuffer: 256 * 1024 * 1024,
            stdio: ['ignore', 'pipe', 'ignore'],
        });
    } catch (e) {
        out = e.stdout; // a package with errors exits non-zero
    }
    return JSON.parse(out.toString()).validation;
}

const generated = path.join(testData, 'generated');
const cases = existsSync(generated)
    ? readdirSync(generated, { withFileTypes: true }).filter((e) => e.isDirectory()).map((e) => e.name)
    : [];

describe('validatePackageFiles', () => {
    it('reads the package through the files given, with the disk checks', () => {
        const dir = path.join(testData, 'Application5/App5Test');
        const { xml, files } = packageOf(dir);
        for (const k of Object.keys(files)) if (k.endsWith('.mxf')) delete files[k];
        const result = wasm.validatePackageFiles(xml, files, { skipHashes: true });
        const codes = findings(result.validation).join('\n');
        // Its MXF files are not in the folder: missing, as on disk.
        expect(codes).toContain('FileNotFound');
        expect(codes).not.toContain('DiskChecksNotRun');
        expect(result.reads).toBeTypeOf('object');
    });

    // Turned off, the checks still did not run: the report says so and is
    // not fully validated, also with the notice switched off.
    it('with skipDiskChecks is not fully validated', () => {
        const { xml, files } = packageOf(path.join(testData, 'Application5/App5Test'));
        for (const rules of [undefined, { DiskChecksNotRun: 'off' }]) {
            const { validation } = wasm.validatePackageFiles(xml, files, { skipDiskChecks: true, rules });
            const notice = validation.info.filter((i) => i.code.endsWith('/DiskChecksNotRun'));
            if (rules) {
                expect(notice).toEqual([]);
                expect(validation.suppressed.filter((i) => i.code.endsWith('/DiskChecksNotRun'))).toHaveLength(1);
            } else {
                expect(notice).toHaveLength(1);
                expect(notice[0].message).toMatch(/turned off/);
            }
            expect(validation.isFullyValidated).toBe(false);
        }
    });

    it('rejects a file without a read function', () => {
        expect(() => wasm.validatePackageFiles({}, { 'a.mxf': { size: 1 } }, null)).toThrow(/read/);
    });

    it.skipIf(cases.length === 0 || !cli)('gives the findings of the CLI on every generated package', () => {
        const differ = [];
        for (const name of cases) {
            const dir = path.join(generated, name);
            const { xml, files } = packageOf(dir);
            const wasmResult = wasm.validatePackageFiles(xml, files, { skipHashes: true });
            const a = findings(cliValidation(dir), dir);
            const b = findings(wasmResult.validation);
            if (JSON.stringify(a) !== JSON.stringify(b)) {
                differ.push(`${name}:\n  CLI only ${a.filter((x) => !b.includes(x)).join('\n  ')}\n  WASM only ${b.filter((x) => !a.includes(x)).join('\n  ')}`);
            }
        }
        expect(differ, differ.join('\n')).toEqual([]);
    }, 600_000);

    // Real packages with large MXF files, where present with their MXF.
    // The scans of the essence of a file over 64 MiB do not run in the
    // browser (EssenceChecksNotRun): what they would find is the only
    // difference allowed.
    for (const [rel, mxfCount] of [['IAB/CompleteIMP', 3], ['MERIDIAN_161006', 3]]) {
        const large = path.join(testData, rel);
        const ready = existsSync(large) && readdirSync(large).filter((f) => f.endsWith('.mxf')).length >= mxfCount;
        it.skipIf(!ready)(`reads a small part of the MXF files of ${rel}`, () => {
            const { xml, files, read } = packageOf(large);
            const result = wasm.validatePackageFiles(xml, files, { skipHashes: true });
            let mxf = 0;
            let total = 0;
            for (const [k, f] of Object.entries(files)) {
                if (!k.endsWith('.mxf')) continue;
                mxf += read[k];
                total += f.size;
                expect(read[k]).toBe(result.reads[k].bytes);
            }
            console.log(`${rel}: read ${mxf} of ${total} bytes of MXF`);
            expect(mxf).toBeLessThan(total / 20);
            if (cli) {
                const a = findings(cliValidation(large), large);
                const b = findings(result.validation);
                const notRun = b.filter((x) => x.includes('EssenceChecksNotRun'));
                expect(b.filter((x) => !notRun.includes(x) && !a.includes(x))).toEqual([]);
                const missing = a.filter((x) => !b.includes(x));
                if (missing.length > 0) {
                    console.log(`${rel}: only from disk (essence scans):\n${missing.join('\n')}`);
                    expect(notRun.length).toBeGreaterThan(0);
                }
            }
        });
    }
});
