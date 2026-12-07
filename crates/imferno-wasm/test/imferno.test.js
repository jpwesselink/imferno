import { describe, it, expect, beforeAll } from 'vitest';
import { readFileSync } from 'fs';
import { fileURLToPath } from 'url';
import path from 'path';
import Ajv from 'ajv';

import wasmInit, * as wasm from '../imferno_wasm.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const testData = path.resolve(__dirname, '../../../test-data');

function fixture(rel) {
    return readFileSync(path.join(testData, rel), 'utf-8');
}

beforeAll(async () => {
    const wasmPath = path.join(__dirname, '..', 'imferno_wasm_bg.wasm');
    const wasmBuffer = readFileSync(wasmPath);
    await wasmInit(wasmBuffer);
});

const app5 = 'Application5/App5Test';
const volindexXml = fixture(`${app5}/VOLINDEX.xml`);
const assetmapXml = fixture(`${app5}/ASSETMAP.xml`);
const pklXml = fixture(`${app5}/PKL_f45a2034-317d-40fa-b07f-b9c5f3f15cfa.xml`);
const cplXml = fixture(`${app5}/CPL_cfad00b4-77b5-4d06-bd9d-48bc21c8fc0e.xml`);

const packageFiles = {
    'ASSETMAP.xml': assetmapXml,
    'PKL_f45a2034-317d-40fa-b07f-b9c5f3f15cfa.xml': pklXml,
    'CPL_cfad00b4-77b5-4d06-bd9d-48bc21c8fc0e.xml': cplXml,
    'VOLINDEX.xml': volindexXml,
};

// ─── getVersion ──────────────────────────────────────────────────────────────
describe('getVersion', () => {
    it('returns a semver string', () => {
        const version = wasm.getVersion();
        expect(version).toMatch(/^\d+\.\d+\.\d+/);
    });
});

// ─── validatePackage ─────────────────────────────────────────────────────────
describe('validatePackage', () => {
    it('validates a package from its XML', () => {
        const result = wasm.validatePackage(packageFiles);
        expect(result).toHaveProperty('package');
        expect(result).toHaveProperty('validation');
        expect(result.document).toBeUndefined();
        expect(result.package.assetMap.id).toBe('aa8669d7-6ebc-4839-9855-b5d7f9aa7f21');
        expect(Object.keys(result.package.compositionPlaylists).length).toBeGreaterThan(0);
        expect(Object.keys(result.package.packingLists).length).toBeGreaterThan(0);
    });

    it('validation report has expected shape', () => {
        const v = wasm.validatePackage(packageFiles).validation;
        expect(Array.isArray(v.errors)).toBe(true);
        expect(Array.isArray(v.warnings)).toBe(true);
        expect(Array.isArray(v.info)).toBe(true);
    });

    it('a package without an Asset Map is a ParseError finding, not thrown', () => {
        const { validation } = wasm.validatePackage({ 'random.xml': '<foo/>' });
        expect(validation.critical.map((i) => i.code)).toEqual(['IMFERNO:Package/ParseError']);
    });

    it('takes the options with files null or undefined', () => {
        for (const files of [null, undefined]) {
            const result = wasm.validatePackage(packageFiles, files, { coreSpec: 'v2020', app2eSpec: 'v2023', rules: {} });
            expect(result.validation).toHaveProperty('errors');
        }
    });

    it('rejects invalid coreSpec', () => {
        expect(() => wasm.validatePackage(packageFiles, null, { coreSpec: 'v9999' })).toThrow();
    });

    // MERIDIAN: 2013 namespaces, App #2E 2016 ApplicationIdentification.
    const meridian = 'MERIDIAN_161006';
    const meridianFiles = Object.fromEntries(
        [
            'ASSETMAP.xml',
            'VOLINDEX.xml',
            'PKL_f5e93462-aed2-44ad-a4ba-2adb65823e7c.xml',
            'CPL_0eb3d1b9-b77b-4d3f-bbe5-7c69b15dca85.xml',
            'OPL_8cf83c32-4949-4f00-b081-01e12b18932f.xml',
        ].map((f) => [f, fixture(`${meridian}/${f}`)]),
    );
    const findings = (r) =>
        ['critical', 'errors', 'warnings', 'info'].flatMap((k) => r.validation[k] ?? []);

    it('coreSpec pins the ST 2067-3 edition it cites unless cplSpec pins it', () => {
        const pinned = findings(wasm.validatePackage(meridianFiles, null, { coreSpec: 'v2016' }));
        expect(pinned.some((i) => i.rule === 'IMFERNO/EditionConflict')).toBe(false);
        const cpl = pinned.filter((i) => i.spec === 'ST2067-3');
        expect(cpl.length).toBeGreaterThan(0);
        for (const i of cpl) expect(i.edition, i.code).toBe('2016');
        const both = findings(
            wasm.validatePackage(meridianFiles, null, { coreSpec: 'v2016', cplSpec: 'v2013' }),
        );
        for (const i of both.filter((i) => i.spec === 'ST2067-3')) {
            expect(i.edition, i.code).toBe('2013');
        }
    });

    it('announces every pinned edition (EditionPinned)', () => {
        const pinned = (opts) =>
            findings(wasm.validatePackage(meridianFiles, null, opts)).filter(
                (i) => i.rule === 'IMFERNO/EditionPinned',
            );
        expect(pinned({})).toHaveLength(0);
        const notices = pinned({ coreSpec: 'v2016' });
        expect(notices).toHaveLength(3);
        for (const n of notices) expect(n.message).toContain('coreSpec / --core-spec');
    });
});

// ─── validateDocument ────────────────────────────────────────────────────────
describe('validateDocument', () => {
    const scm = fixture('SCM/SidecarIMP/SCM_a0000000-0000-4000-8000-000000000004.xml');
    const documents = [
        ['assetmap', 'validateAssetMap', assetmapXml],
        ['pkl', 'validatePkl', pklXml],
        ['cpl', 'validateCpl', cplXml],
        ['volindex', 'validateVolIndex', volindexXml],
        ['opl', 'validateOpl', fixture('MERIDIAN_161006/OPL_8cf83c32-4949-4f00-b081-01e12b18932f.xml')],
        ['scm', 'validateScm', scm],
    ];
    const codes = (r) =>
        ['critical', 'errors', 'warnings', 'info'].flatMap((k) => r.validation[k] ?? []).map((i) => i.code);

    it.each(documents)('tells a %s from its root element; the typed function agrees', (kind, typed, xml) => {
        const r = wasm.validateDocument(xml);
        expect(r.document.kind).toBe(kind);
        expect(r.validation.isFullyValidated).toBe(false);
        expect(codes(r)).toContain('IMFERNO:Package/PackageChecksNotRun');
        expect(codes(r).some((c) => /\/(DiskChecksNotRun|NoPackingList|FileNotFound|VolindexMissing)$/.test(c))).toBe(false);
        expect(codes(wasm[typed](xml))).toEqual(codes(r));
    });

    it('a typed function given another type validates it as that type and says what it is', () => {
        const r = wasm.validateCpl(pklXml);
        expect(r.document.kind).toBe('cpl');
        const mismatch = r.validation.errors.find((i) => i.code === 'IMFERNO:Package/DocumentTypeMismatch');
        expect(mismatch.message).toContain('is a Packing List, not a Composition Playlist');
        // Read as a CPL: what the CPL reader says about it.
        expect(codes(r).some((c) => /NotImfCompositionPlaylist|CplUnparseable/.test(c))).toBe(true);
        expect(r.validation.isFullyValidated).toBe(false);
    });

    it('a document of no known type is a ParseError finding', () => {
        const r = wasm.validateDocument('<foo/>');
        expect(r.validation.critical.map((i) => i.code)).toEqual(['IMFERNO:Package/ParseError']);
    });

    it('takes the in-memory options, without with', () => {
        expect(() => wasm.validateDocument(cplXml, { cplSpec: 'v2016', rules: {} })).not.toThrow();
        expect(() => wasm.validateDocument(cplXml, { with: [packageFiles] })).toThrow(/with/);
        expect(() => wasm.validateDocument(cplXml, { skipHashes: true })).toThrow(/skipHashes/);
    });
});

// ─── formatReport ────────────────────────────────────────────────────────────
describe('formatReport', () => {
    it('formats a result as a string', () => {
        const formatted = wasm.formatReport(wasm.validatePackage(packageFiles));
        expect(typeof formatted).toBe('string');
        expect(formatted).toMatch(/ok|error|warning|valid/i);
    });

    it('formats a document result', () => {
        const formatted = wasm.formatReport(wasm.validateDocument(cplXml));
        expect(formatted).toContain('Composition Playlist CPL.xml (validated on its own)');
    });
});

// ─── SARIF + rule catalogue ──────────────────────────────────────────────────
describe('report timestamp', () => {
    // RFC 3339 UTC, `+00:00` offset (never `Z`), fraction absent or 3/6/9
    // digits: the shape chrono's to_rfc3339() produced, kept after jiff.
    // Also guards the wasm clock: std's SystemTime::now() panics here.
    it('is RFC 3339 UTC in the pinned shape', () => {
        const result = wasm.validatePackage(packageFiles);
        expect(result.validation.timestamp).toMatch(
            /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{3}|\.\d{6}|\.\d{9})?\+00:00$/,
        );
    });
});

describe('toSarif', () => {
    it('returns a SARIF 2.1.0 log with one result per finding', () => {
        const result = wasm.validatePackage(packageFiles);
        const log = wasm.toSarif(result);
        expect(log.version).toBe('2.1.0');
        const v = result.validation;
        const findings = ['critical', 'errors', 'warnings', 'info', 'suppressed']
            .reduce((n, k) => n + (v[k]?.length ?? 0), 0);
        expect(log.runs[0].results.length).toBe(findings);
        for (const r of log.runs[0].results) {
            expect(r.ruleId).toMatch(/^[A-Z0-9-]+\/[A-Za-z0-9]+$/);
        }
    });

    it('reports unknown rules keys as ruleWarnings', () => {
        const result = wasm.validatePackage(packageFiles, null, { rules: { BogusKey: 'off' } });
        expect(result.ruleWarnings).toEqual([
            { key: 'BogusKey', reason: { kind: 'matches_nothing' } },
        ]);
    });

    it('rejects a non-report', () => {
        expect(() => wasm.toSarif({ nope: true })).toThrow();
    });
});

describe('listRules', () => {
    it('returns every rule with its edition table', () => {
        const rules = wasm.listRules();
        expect(rules.length).toBeGreaterThan(100);
        const seg = rules.find((r) => r.id === 'ST2067-3/SegmentDuration');
        expect(seg.editions.map((e) => e.edition)).toEqual(['2013', '2016', '2020']);
        expect(seg.editions[1].code).toBe('ST2067-3:2016:7.2/SegmentDuration');
    });
});

// ─── Schema validation ──────────────────────────────────────────────────────
describe('schema validation', () => {
    const schemasDir = path.resolve(__dirname, '../../imferno-core/npm/schema/schemas');
    const ajv = new Ajv({ strict: false });

    function loadSchema(name) {
        return JSON.parse(readFileSync(path.join(schemasDir, `${name}.json`), 'utf-8'));
    }

    it('all schemas compile without errors', () => {
        const names = [
            'validation-result', 'validation-report',
            'rules-config',
        ];
        for (const name of names) {
            const schema = loadSchema(name);
            expect(() => ajv.compile(schema)).not.toThrow();
        }
    });

    // The @imferno/schema schemas describe the CLI's JSON output (Rust
    // field names); what this package returns has camelCase field names and
    // is checked against its own types.d.ts in types-contract.test.js.

    it('rejects invalid data against validation-result schema', () => {
        const schema = loadSchema('validation-result');
        const validate = ajv.compile(schema);
        expect(validate({ bogus: true })).toBe(false);
        expect(validate.errors.length).toBeGreaterThan(0);
    });

    it('rules-config schema validates valid config', () => {
        const schema = loadSchema('rules-config');
        const validate = ajv.compile(schema);
        expect(validate({ SegmentDuration: 'warn', SomeRule: 'off' })).toBe(true);
    });

    it('rules-config schema rejects invalid severity', () => {
        const schema = loadSchema('rules-config');
        const validate = ajv.compile(schema);
        expect(validate({ SegmentDuration: 'banana' })).toBe(false);
    });
});

// ─── Auto-init wrapper ──────────────────────────────────────────────────────
describe('auto-init wrapper (index.js)', () => {
    let wrapper;

    beforeAll(async () => {
        wrapper = await import('../index.js');
    });

    it('validatePackage works through wrapper', async () => {
        const result = await wrapper.validatePackage(packageFiles);
        expect(result).toHaveProperty('package');
        expect(result).toHaveProperty('validation');
        expect(result.package.assetMap.id).toBe('aa8669d7-6ebc-4839-9855-b5d7f9aa7f21');
    });

    it('validateDocument and the typed functions work through wrapper', async () => {
        expect((await wrapper.validateDocument(cplXml)).document.kind).toBe('cpl');
        expect((await wrapper.validateCpl(cplXml)).document.kind).toBe('cpl');
        expect((await wrapper.validateAssetMap(assetmapXml)).document.kind).toBe('assetmap');
        expect((await wrapper.validatePkl(pklXml)).document.kind).toBe('pkl');
        expect((await wrapper.validateVolIndex(volindexXml)).document.kind).toBe('volindex');
        expect(typeof wrapper.validateOpl).toBe('function');
        expect(typeof wrapper.validateScm).toBe('function');
    });

    it('formatReport works through wrapper', async () => {
        const result = await wrapper.validatePackage(packageFiles);
        const formatted = await wrapper.formatReport(result);
        expect(typeof formatted).toBe('string');
        expect(formatted.length).toBeGreaterThan(0);
    });

    it('getVersion works through wrapper', async () => {
        const version = await wrapper.getVersion();
        expect(version).toMatch(/^\d+\.\d+\.\d+/);
    });

    it('validatePackage with options works through wrapper', async () => {
        const result = await wrapper.validatePackage(packageFiles, null, { coreSpec: 'auto' });
        expect(result).toHaveProperty('package');
    });
});

// ─── Options are strict (same parser as @imferno/node) ──────────────────────
describe('malformed options are errors', () => {
    it.each([
        [{ coreSpec: 2016 }, /coreSpec/],
        [{ cplSpec: ['v2016'] }, /cplSpec/],
        [{ iabSpec: true }, /iabSpec/],
        [{ app2eSpec: 2020 }, /app2eSpec/],
        [{ aggregateRepeats: 'yes' }, /aggregateRepeats/],
        [{ core_spec: 'v2013' }, /core_spec/],
        [{ appSpec: 'v2020' }, /appSpec/],
        [{ skipHashes: true }, /skipHashes/],
        [{ skipDiskChecks: true }, /skipDiskChecks/],
    ])('validatePackage(files, null, %j) and validateDocument throw', (opts, re) => {
        expect(() => wasm.validatePackage(packageFiles, null, opts)).toThrow(re);
        expect(() => wasm.validateDocument(cplXml, opts)).toThrow(re);
    });

    it('null and undefined mean not set', () => {
        expect(() => wasm.validatePackage(packageFiles, null, { coreSpec: null, app2eSpec: undefined })).not.toThrow();
    });

    // A known disk key WASM does not take is fine as null.
    it('null means not set for every known key', () => {
        expect(() => wasm.validatePackage(packageFiles, null, { skipHashes: null, skipDiskChecks: null })).not.toThrow();
        expect(() => wasm.validateDocument(cplXml, { skipHashes: null, credentials: null })).not.toThrow();
    });

    // An unknown key is an error even when null: a typo does not pass silently.
    it('an unknown key is an error even when null', () => {
        expect(() => wasm.validatePackage(packageFiles, null, { skipHash: null })).toThrow(/skipHash/);
        expect(() => wasm.validateDocument(cplXml, { core_spec: null })).toThrow(/core_spec/);
    });
});

describe('in-memory input has no disk', () => {
    // Only the XML is checked and the MXF Track Files are not read: the
    // report says so and is not fully validated.
    it('reports DiskChecksNotRun and is not fully validated', () => {
        for (const { validation } of [wasm.validatePackage(packageFiles)]) {
            const notice = validation.info.filter((i) => i.code.endsWith('/DiskChecksNotRun'));
            expect(notice).toHaveLength(1);
            expect(notice[0].message).toMatch(/only the XML was/);
            expect(validation.isFullyValidated).toBe(false);
        }
    });

    // Switching the notice off hides the message, not the fact.
    it('keeps the flag false with the notice switched off', () => {
        const { validation } = wasm.validatePackage(packageFiles, null, { rules: { DiskChecksNotRun: 'off' } });
        expect(validation.info.filter((i) => i.code.endsWith('/DiskChecksNotRun'))).toEqual([]);
        expect(validation.suppressed.filter((i) => i.code.endsWith('/DiskChecksNotRun'))).toHaveLength(1);
        expect(validation.isFullyValidated).toBe(false);
    });
});

describe('rule warnings', () => {
    it('are returned for a rules key that matches nothing', () => {
        const opts = { rules: { SegmentDurations: 'off' } };
        for (const r of [wasm.validatePackage(packageFiles, null, opts), wasm.validateDocument(cplXml, opts)]) {
            expect(r.ruleWarnings?.map((w) => w.key)).toEqual(['SegmentDurations']);
        }
    });
});

describe('an unloaded package is not fully validated', () => {
    it('says so, also when the rules turn ParseError off', () => {
        for (const rules of [undefined, { ParseError: 'off' }]) {
            const { validation } = wasm.validatePackage({}, null, rules ? { rules } : undefined);
            expect(validation.isFullyValidated).toBe(false);
            expect(validation.isCompliant).toBe(rules !== undefined);
        }
    });
});

describe('rules config file (playground profiles)', () => {
    it('round-trips through the CLI file format', () => {
        const rules = { 'ST2067-3/SegmentDuration': 'off', FileNotFound: 'info' };
        const text = wasm.formatRulesConfig(rules);
        expect(text).toBe('{\n  "FileNotFound": "info",\n  "ST2067-3/SegmentDuration": "off"\n}\n');
        expect(wasm.parseRulesConfig(text)).toEqual(rules);
    });

    it('writes the file the CLI test loads with --rules-config', () => {
        // crates/imferno/tests/cli_settings.rs runs the CLI on this file.
        const file = fixture('RulesConfig/playground-profile.imferno.json');
        const rules = { 'ST2067-2:2020/FileNotFound': 'info', ChecksumMismatch: 'warn' };
        expect(wasm.formatRulesConfig(rules)).toBe(file);
        expect(wasm.parseRulesConfig(file)).toEqual(rules);
    });

    it('rejects bad files with a message naming the key', () => {
        expect(() => wasm.parseRulesConfig('{"FileNotFound": "fatal"}')).toThrow(
            /`FileNotFound`: unknown severity `fatal`/,
        );
        expect(() => wasm.parseRulesConfig('{"SegmentDurations": "off"}')).toThrow(
            /`SegmentDurations` matches no rule, edition or spec/,
        );
        expect(() => wasm.parseRulesConfig('not json')).toThrow(/not valid JSON/);
        expect(() => wasm.formatRulesConfig({ FileNotFound: 3 })).toThrow(/severity must be a string/);
    });
});
