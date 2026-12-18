// validatePackage with the package files: a package folder validated through random access to
// its files (as the playground reads a dropped folder), against the command
// line tool on the same folder. Runs on the packages present: the builder
// cases in test-data/generated (cargo xtask build-case --all) and a real
// package with large MXF files (test-data/IAB/CompleteIMP); the comparison
// with the CLI needs a built CLI (target/debug/imferno or IMFERNO_CLI).
import { describe, it, expect, beforeAll } from 'vitest';
import { closeSync, cpSync, existsSync, mkdtempSync, openSync, readdirSync, readFileSync, readSync, realpathSync, rmSync, statSync } from 'fs';
import { tmpdir } from 'os';
import { execFileSync } from 'child_process';
import { fileURLToPath } from 'url';
import path from 'path';

import wasmInit, * as wasm from '../imferno_wasm.js';
import { selectPackage } from '../../../docs/content/components/packageFiles.ts';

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

/**
 * The package folder `dir` as validatePackage takes it with its files, keyed
 * `<name>/<path>`: the files and XML the playground selects from it when
 * the folder is dropped (`selectPackage`, shared with the playground: a
 * folder of volumes, two packages side by side).
 */
async function packageOf(dir) {
    const name = path.basename(dir);
    const all = walk(dir);
    // The playground reads the XML (and the head of each Asset Map) from
    // the File; the other files are given by size and slice reads below.
    const picked = all.map((rel) => {
        const abs = path.join(dir, rel);
        const base = path.basename(rel);
        const file = rel.toLowerCase().endsWith('.xml') ? new File([readFileSync(abs)], base) : new File([], base);
        return { file, path: `${name}/${rel}` };
    });
    const selection = await selectPackage(picked);
    const xml = {};
    const files = {};
    const read = {};
    for (const p of selection?.xml ?? []) {
        xml[p.path] = readFileSync(path.join(dir, p.path.slice(name.length + 1)), 'utf-8');
    }
    const chosen = selection ? selection.files.map((p) => p.path) : picked.map((p) => p.path);
    for (const key of chosen) {
        const abs = path.join(dir, key.slice(name.length + 1));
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

/**
 * An MXF file of one closed, complete header partition pack (ST 377-1
 * §7.1): OP1a, one JPEG 2000 essence container label, no header metadata.
 */
function headerPartitionOnly({ headerByteCount = 0n, indexByteCount = 0n, bodySid = 0 } = {}) {
    const value = new Uint8Array(88 + 16);
    const v = new DataView(value.buffer);
    v.setUint16(0, 1);
    v.setUint16(2, 3);
    v.setUint32(4, 1); // KAG
    v.setBigUint64(32, headerByteCount);
    v.setBigUint64(40, indexByteCount);
    v.setUint32(60, bodySid);
    value.set([0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x01, 0x09, 0x00], 64);
    v.setUint32(80, 1);
    v.setUint32(84, 16);
    value.set([0x06, 0x0e, 0x2b, 0x34, 0x04, 0x01, 0x01, 0x0d, 0x0d, 0x01, 0x03, 0x01, 0x02, 0x0c, 0x06, 0x00], 88);
    const key = [0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x02, 0x04, 0x00];
    return Uint8Array.from([...key, value.length, ...value]);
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

describe('validatePackage with the package files', () => {
    it('reads the package through the files given, with the disk checks', async () => {
        const dir = path.join(testData, 'Application5/App5Test');
        const { xml, files } = await packageOf(dir);
        for (const k of Object.keys(files)) if (k.endsWith('.mxf')) delete files[k];
        const result = wasm.validatePackage(xml, files, { skipHashes: true });
        const codes = findings(result.validation).join('\n');
        // Its MXF files are not in the folder: missing, as on disk.
        expect(codes).toContain('FileNotFound');
        expect(codes).not.toContain('DiskChecksNotRun');
        expect(result.reads).toBeTypeOf('object');
    });

    // Turned off, the checks still did not run: the report says so and is
    // not fully validated, also with the notice switched off.
    it('with skipDiskChecks is not fully validated', async () => {
        const { xml, files } = await packageOf(path.join(testData, 'Application5/App5Test'));
        for (const rules of [undefined, { DiskChecksNotRun: 'off' }]) {
            const { validation } = wasm.validatePackage(xml, files, { skipDiskChecks: true, rules });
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

    it('gives the outline of each MXF file it read, built from what the checks read', async () => {
        const dir = path.join(testData, 'Application5/App5Test');
        const { xml, files } = await packageOf(dir);
        for (const k of Object.keys(files)) if (k.endsWith('.mxf')) delete files[k];
        // One of the MXF files: a header partition pack and nothing else.
        const bytes = headerPartitionOnly();
        files['App5Test/reel1.mxf'] = {
            size: bytes.length,
            read: (offset, length) => bytes.slice(offset, offset + length),
        };
        const result = wasm.validatePackage(xml, files, { skipHashes: true });
        expect(Object.keys(result.mxf)).toEqual(['App5Test/reel1.mxf']);
        const o = result.mxf['App5Test/reel1.mxf'];
        expect(o.fileSize).toBe(bytes.length);
        expect(o.partitions.map((p) => [p.kind, p.closed, p.complete, p.offset, p.packLength, p.kag])).toEqual([
            ['header', true, true, 0, bytes.length, 1],
        ]);
        expect(o.partitions[0].essenceContainers).toEqual([
            { ul: 'urn:smpte:ul:060e2b34.0401010d.0d010301.020c0600', name: 'MXFGCP1FrameWrappedPictureElement' },
        ]);
        expect(o.essenceKind).toBe('picture');
        // The footer and the Random Index Pack it does not have: read, absent.
        expect(o.partitionsComplete).toBe(false);
        expect(o.ripState).toBe('absent');
        expect(o.headerMetadataState).toBe('absent');
    });

    it('keeps the findings and the outline of a file with implausible numbers', async () => {
        const dir = path.join(testData, 'Application5/App5Test');
        const { xml, files } = await packageOf(dir);
        for (const k of Object.keys(files)) if (k.endsWith('.mxf')) delete files[k];
        // HeaderByteCount and IndexByteCount near 2^64, then a Random Index
        // Pack whose second entry points near 2^64.
        const pack = headerPartitionOnly({ headerByteCount: 0xfffffffffffffff0n, indexByteCount: 0xffffffffffffffffn, bodySid: 1 });
        const rip = new Uint8Array(16 + 5 + 2 * 12 + 4);
        const r = new DataView(rip.buffer);
        rip.set([0x06, 0x0e, 0x2b, 0x34, 0x02, 0x05, 0x01, 0x01, 0x0d, 0x01, 0x02, 0x01, 0x01, 0x11, 0x01, 0x00, 0x84], 0);
        r.setUint32(17, 2 * 12 + 4);
        r.setUint32(21, 0);
        r.setBigUint64(25, 0n);
        r.setUint32(33, 1);
        r.setBigUint64(37, 0xfffffffffffffff0n);
        r.setUint32(45, rip.length);
        const bytes = Uint8Array.from([...pack, ...new Uint8Array(32), ...rip]);
        files['App5Test/reel1.mxf'] = {
            size: bytes.length,
            read: (offset, length) => bytes.slice(offset, offset + length),
        };
        const result = wasm.validatePackage(xml, files, { skipHashes: true });
        expect(result.validation).toBeTypeOf('object');
        expect(result.mxfErrors).toEqual({});
        const o = result.mxf['App5Test/reel1.mxf'];
        const p = o.partitions[0];
        expect(p.invalid).toHaveLength(2);
        expect(p.headerMetadata.offset + p.headerMetadata.length).toBe(p.offset + p.length);
        expect(o.rip.entries).toEqual([{ bodySid: 0, offset: 0 }, { bodySid: 1 }]);
        // Every number is one a JS number holds exactly.
        const numbers = [];
        JSON.stringify(o, (_, x) => (typeof x === 'number' && numbers.push(x), x));
        expect(numbers.every(Number.isSafeInteger)).toBe(true);
    });

    it('gives no outline when only XML is given', async () => {
        const dir = path.join(testData, 'Application5/App5Test');
        const { xml, files } = await packageOf(dir);
        for (const k of Object.keys(files)) if (k.endsWith('.mxf')) delete files[k];
        const result = wasm.validatePackage(xml, files, { skipHashes: true });
        expect(result.mxf).toEqual({});
    });

    it.skipIf(cases.length === 0)('gives an outline for every MXF file of the generated packages', async () => {
        for (const name of cases.slice(0, 10)) {
            const dir = path.join(generated, name);
            const { xml, files } = await packageOf(dir);
            const result = wasm.validatePackage(xml, files, { skipHashes: true });
            for (const k of Object.keys(files).filter((f) => f.endsWith('.mxf'))) {
                const o = result.mxf[k];
                expect(o, `${name}: ${k}`).toBeTypeOf('object');
                expect(o.fileSize).toBe(files[k].size);
                expect(o.partitions[0].kind).toBe('header');
                expect(o.headerMetadata?.class).toBe('Preface');
            }
        }
    }, 120_000);

    it('rejects a file without a read function', async () => {
        expect(() => wasm.validatePackage({}, { 'a.mxf': { size: 1 } }, null)).toThrow(/read/);
    });

    it.skipIf(cases.length === 0 || !cli)('gives the findings of the CLI on every generated package', async () => {
        const differ = [];
        for (const name of cases) {
            const dir = path.join(generated, name);
            const { xml, files } = await packageOf(dir);
            const wasmResult = wasm.validatePackage(xml, files, { skipHashes: true });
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
        it.skipIf(!ready)(`reads a small part of the MXF files of ${rel}`, async () => {
            const { xml, files, read } = await packageOf(large);
            const result = wasm.validatePackage(xml, files, { skipHashes: true });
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
                // The checks that do not run on a file read by random
                // access, and say so.
                const notRun = b.filter((x) =>
                    ['EssenceChecksNotRun', 'IabFramesNotChecked', 'CodestreamNotChecked'].some((n) =>
                        x.includes(`IMFERNO:Mxf/${n}`),
                    ),
                );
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

// The packages on several volumes (corpus/recipes/volumes, built with
// cargo xtask build-case into test-data/generated/volumes): the parent
// folder of the volumes dropped whole, as in the playground, gives the
// findings the recipe expects and is fully validated, also with the volume
// folders under other names, in another order.
const volumesDir = path.join(generated, 'volumes');
const volumeCases = existsSync(volumesDir)
    ? readdirSync(volumesDir, { withFileTypes: true }).filter((e) => e.isDirectory()).map((e) => e.name)
    : [];

/** The findings a volume case's recipe expects, as `code severity` with counts. */
function expectedOf(name) {
    const toml = readFileSync(path.join(root, 'corpus/recipes/volumes', `${name}.toml`), 'utf-8');
    const expect = /^expect = "(.*)"$/m.exec(toml)[1];
    const counts = {};
    for (const f of expect.split(';').map((s) => s.trim())) counts[f] = (counts[f] ?? 0) + 1;
    return counts;
}

/** The findings of a validation as `code severity` with counts, the essence container trace left out. */
function countsOf(validation) {
    const counts = {};
    for (const [key, severity] of [['critical', 'Critical'], ['errors', 'Error'], ['warnings', 'Warning'], ['info', 'Info']]) {
        for (const i of validation[key] ?? []) {
            if (i.code === 'IMFERNO:Mxf/EssenceContainersDetected') continue;
            const k = `${i.code} ${severity}`;
            counts[k] = (counts[k] ?? 0) + 1;
        }
    }
    return counts;
}

describe('a dropped folder of volumes', () => {
    it.skipIf(volumeCases.length === 0)('gives the findings each volume case expects', async () => {
        for (const name of volumeCases) {
            const dir = path.join(volumesDir, name);
            const { xml, files } = await packageOf(dir);
            const { validation } = wasm.validatePackage(xml, files, {});
            expect(countsOf(validation), name).toEqual(expectedOf(name));
            expect(validation.isFullyValidated, name).toBe(true);
        }
    }, 120_000);

    it.skipIf(volumeCases.length === 0)('reads the volumes by their Index, not their folder names', async () => {
        for (const name of volumeCases) {
            const src = path.join(volumesDir, name);
            const vols = readdirSync(src).filter((v) => /^vol\d+$/.test(v)).sort();
            const tmp = mkdtempSync(path.join(tmpdir(), 'imferno-volumes-'));
            try {
                const dir = path.join(tmp, name);
                // Volume 1 as the last name (disk-b of two, disk-c of three),
                // the others from disk-a: the names sort in another order
                // than the Indexes.
                const names = vols.map((_, n) => `disk-${'abcdefghijklmnop'[(n + vols.length - 1) % vols.length]}`);
                vols.forEach((v, n) => cpSync(path.join(src, v), path.join(dir, names[n]), { recursive: true }));
                const { xml, files } = await packageOf(dir);
                const { validation } = wasm.validatePackage(xml, files, {});
                expect(countsOf(validation), name).toEqual(expectedOf(name));
                expect(validation.isFullyValidated, name).toBe(true);
            } finally {
                rmSync(tmp, { recursive: true, force: true });
            }
        }
    }, 120_000);
});
