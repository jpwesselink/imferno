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

// ─── buildReport ─────────────────────────────────────────────────────────────
describe('buildReport', () => {
    it('builds a report from a valid package', () => {
        const result = wasm.buildReport(packageFiles);
        expect(result).toBeDefined();
        expect(result).toHaveProperty('package');
        expect(result).toHaveProperty('cpls');
        expect(result).toHaveProperty('validation');
    });

    it('package summary has expected fields', () => {
        const result = wasm.buildReport(packageFiles);
        const pkg = result.package;
        expect(pkg.assetMapId).toBe('aa8669d7-6ebc-4839-9855-b5d7f9aa7f21');
        expect(pkg.assetCount).toBe(5);
        expect(pkg.cplCount).toBeGreaterThan(0);
        expect(pkg.pklCount).toBeGreaterThan(0);
    });

    it('returns CPL reports with sequences', () => {
        const result = wasm.buildReport(packageFiles);
        expect(Array.isArray(result.cpls)).toBe(true);
        expect(result.cpls.length).toBeGreaterThan(0);
        const cpl = result.cpls[0];
        expect(cpl).toHaveProperty('id');
        expect(cpl).toHaveProperty('title');
        expect(cpl).toHaveProperty('segmentCount');
        expect(cpl).toHaveProperty('sequences');
        expect(Array.isArray(cpl.sequences)).toBe(true);
    });

    it('sequences have resources with durations', () => {
        const result = wasm.buildReport(packageFiles);
        const cpl = result.cpls[0];
        if (cpl.sequences.length > 0) {
            const seq = cpl.sequences[0];
            expect(seq).toHaveProperty('type');
            expect(seq).toHaveProperty('id');
            expect(seq).toHaveProperty('trackId');
            expect(Array.isArray(seq.resources)).toBe(true);
            if (seq.resources.length > 0) {
                const res = seq.resources[0];
                expect(res).toHaveProperty('id');
                expect(res).toHaveProperty('intrinsicDuration');
            }
        }
    });

    it('validation report has expected shape', () => {
        const result = wasm.buildReport(packageFiles);
        const v = result.validation;
        expect(v).toHaveProperty('errors');
        expect(v).toHaveProperty('warnings');
        expect(v).toHaveProperty('info');
        expect(Array.isArray(v.errors)).toBe(true);
    });

    it('throws on missing ASSETMAP', () => {
        const files = { 'random.xml': '<foo/>' };
        expect(() => wasm.buildReport(files)).toThrow();
    });

    it('accepts coreSpec option', () => {
        const result = wasm.buildReport(packageFiles, {
            coreSpec: 'v2020',
        });
        expect(result).toBeDefined();
        expect(result.validation).toHaveProperty('errors');
    });

    it('accepts app2eSpec option', () => {
        const result = wasm.buildReport(packageFiles, {
            app2eSpec: 'v2023',
        });
        expect(result).toBeDefined();
    });

    it('accepts rules option', () => {
        const result = wasm.buildReport(packageFiles, { rules: {} });
        expect(result).toBeDefined();
    });

    it('rejects invalid coreSpec', () => {
        expect(() => wasm.buildReport(packageFiles, { coreSpec: 'v9999' })).toThrow();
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
        const pinned = findings(wasm.buildReport(meridianFiles, { coreSpec: 'v2016' }));
        expect(pinned.some((i) => i.rule === 'IMFERNO/EditionConflict')).toBe(false);
        const cpl = pinned.filter((i) => i.spec === 'ST2067-3');
        expect(cpl.length).toBeGreaterThan(0);
        for (const i of cpl) expect(i.edition, i.code).toBe('2016');
        const both = findings(
            wasm.buildReport(meridianFiles, { coreSpec: 'v2016', cplSpec: 'v2013' }),
        );
        for (const i of both.filter((i) => i.spec === 'ST2067-3')) {
            expect(i.edition, i.code).toBe('2013');
        }
    });

    it('announces every pinned edition (EditionPinned)', () => {
        const pinned = (opts) =>
            findings(wasm.buildReport(meridianFiles, opts)).filter(
                (i) => i.rule === 'IMFERNO/EditionPinned',
            );
        expect(pinned({})).toHaveLength(0);
        const notices = pinned({ coreSpec: 'v2016' });
        expect(notices).toHaveLength(3);
        for (const n of notices) expect(n.message).toContain('coreSpec / --core-spec');
    });
});

// ─── formatReport ────────────────────────────────────────────────────────────
describe('formatReport', () => {
    it('formats a report as a string', () => {
        const report = wasm.buildReport(packageFiles);
        const formatted = wasm.formatReport(report);
        expect(typeof formatted).toBe('string');
        expect(formatted.length).toBeGreaterThan(0);
    });

    it('output contains validation info', () => {
        const report = wasm.buildReport(packageFiles);
        const formatted = wasm.formatReport(report);
        expect(formatted).toMatch(/ok|error|warning|valid/i);
    });
});

// ─── SARIF + rule catalogue ──────────────────────────────────────────────────
describe('report timestamp', () => {
    // RFC 3339 UTC, `+00:00` offset (never `Z`), fraction absent or 3/6/9
    // digits: the shape chrono's to_rfc3339() produced, kept after jiff.
    // Also guards the wasm clock: std's SystemTime::now() panics here.
    it('is RFC 3339 UTC in the pinned shape', () => {
        const result = wasm.validate(packageFiles);
        expect(result.validation.timestamp).toMatch(
            /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{3}|\.\d{6}|\.\d{9})?\+00:00$/,
        );
    });
});

describe('toSarif', () => {
    it('returns a SARIF 2.1.0 log with one result per finding', () => {
        const result = wasm.validate(packageFiles);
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
        const result = wasm.validate(packageFiles, { rules: { BogusKey: 'off' } });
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
            'imf-report', 'validation-report',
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

    it('rejects invalid data against imf-report schema', () => {
        const schema = loadSchema('imf-report');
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

    it('buildReport works through wrapper', async () => {
        const result = await wrapper.buildReport(packageFiles);
        expect(result).toHaveProperty('package');
        expect(result).toHaveProperty('cpls');
        expect(result).toHaveProperty('validation');
        expect(result.package.assetMapId).toBe('aa8669d7-6ebc-4839-9855-b5d7f9aa7f21');
    });

    it('formatReport works through wrapper', async () => {
        const report = await wrapper.buildReport(packageFiles);
        const formatted = await wrapper.formatReport(report);
        expect(typeof formatted).toBe('string');
        expect(formatted.length).toBeGreaterThan(0);
    });

    it('getVersion works through wrapper', async () => {
        const version = await wrapper.getVersion();
        expect(version).toMatch(/^\d+\.\d+\.\d+/);
    });

    it('buildReport with options works through wrapper', async () => {
        const result = await wrapper.buildReport(packageFiles, { coreSpec: 'auto' });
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
    ])('validate(files, %j) throws', (opts, re) => {
        expect(() => wasm.validate(packageFiles, opts)).toThrow(re);
        expect(() => wasm.buildReport(packageFiles, opts)).toThrow(re);
    });

    it('null and undefined mean not set', () => {
        expect(() => wasm.validate(packageFiles, { coreSpec: null, app2eSpec: undefined })).not.toThrow();
    });

    // A known disk key WASM does not take is fine as null.
    it('null means not set for every known key', () => {
        expect(() => wasm.validate(packageFiles, { skipHashes: null, skipDiskChecks: null })).not.toThrow();
        expect(() => wasm.buildReport(packageFiles, { skipHashes: null, credentials: null })).not.toThrow();
    });

    // An unknown key is an error even when null: a typo does not pass silently.
    it('an unknown key is an error even when null', () => {
        expect(() => wasm.validate(packageFiles, { skipHash: null })).toThrow(/skipHash/);
        expect(() => wasm.buildReport(packageFiles, { core_spec: null })).toThrow(/core_spec/);
    });
});

describe('in-memory input has no disk', () => {
    // Only the XML is checked and the MXF Track Files are not read: the
    // report says so and is not fully validated.
    it('reports DiskChecksNotRun and is not fully validated', () => {
        for (const { validation } of [wasm.validate(packageFiles), wasm.buildReport(packageFiles)]) {
            const notice = validation.info.filter((i) => i.code.endsWith('/DiskChecksNotRun'));
            expect(notice).toHaveLength(1);
            expect(notice[0].message).toMatch(/only the XML was/);
            expect(validation.isFullyValidated).toBe(false);
        }
    });

    // Switching the notice off hides the message, not the fact.
    it('keeps the flag false with the notice switched off', () => {
        const { validation } = wasm.validate(packageFiles, { rules: { DiskChecksNotRun: 'off' } });
        expect(validation.info.filter((i) => i.code.endsWith('/DiskChecksNotRun'))).toEqual([]);
        expect(validation.suppressed.filter((i) => i.code.endsWith('/DiskChecksNotRun'))).toHaveLength(1);
        expect(validation.isFullyValidated).toBe(false);
    });
});

describe('buildReport keeps rule warnings', () => {
    it('returns ruleWarnings for a rules key that matches nothing', () => {
        const r = wasm.buildReport(packageFiles, { rules: { SegmentDurations: 'off' } });
        expect(r.ruleWarnings?.map((w) => w.key)).toEqual(['SegmentDurations']);
    });
});

describe('an unloaded package is not fully validated', () => {
    it('says so, also when the rules turn ParseError off', () => {
        for (const rules of [undefined, { ParseError: 'off' }]) {
            const { validation } = wasm.validate({}, rules ? { rules } : undefined);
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
