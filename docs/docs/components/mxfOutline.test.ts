// Run: cd docs && npm test   (node --test, TypeScript via type stripping)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { outlineText, outlineTree, pathToOffset, type MxfOutline, type Partition } from './mxfOutline.ts';

const part = (kind: Partition['kind'], offset: number, length: number, extra: Partial<Partition> = {}): Partition => ({
    kind,
    closed: true,
    complete: true,
    offset,
    length,
    packLength: 124,
    kag: 1,
    bodySid: 0,
    indexSid: 0,
    essenceContainers: [{ ul: 'urn:smpte:ul:060e2b34.04010101.0d010301.02060200', name: 'MXFGCClipWrappedBroadcastWaveAudioData' }],
    ...extra,
});

// A clip-wrapped audio file: header, essence, index, footer (with the
// header metadata), Random Index Pack.
const outline: MxfOutline = {
    fileSize: 52944,
    runIn: 0,
    essenceKind: 'sound',
    encrypted: false,
    partitions: [
        part('header', 0, 12346, { headerMetadata: { offset: 124, length: 12222 } }),
        part('body', 12346, 36148, { bodySid: 1, essence: { offset: 12470, length: 36024, scan: 'counted', items: 1, fill: 0, encrypted: 0 } }),
        part('body', 48494, 224, {
            indexSid: 2,
            index: {
                offset: 48618,
                length: 100,
                state: 'read',
                segments: [{ offset: 48618, length: 100, indexSid: 2, editRate: '48000/1', start: 0, duration: 6000, entries: 0, editUnitByteCount: 6 }],
            },
        }),
        part('footer', 48718, 4154, { headerMetadata: { offset: 48842, length: 4030 } }),
    ],
    partitionsComplete: true,
    headerMetadata: {
        class: 'Preface',
        offset: 50040,
        length: 214,
        fields: [],
        children: [
            {
                class: 'ContentStorage',
                offset: 50412,
                length: 132,
                fields: [],
                children: [{ class: 'SourcePackage', offset: 51368, length: 256, fields: [{ name: 'PackageName', value: 'audio' }], children: [] }],
            },
        ],
    },
    headerMetadataState: 'read',
    headerMetadataPartition: 48718,
    rip: { offset: 52872, length: 72, entries: [{ bodySid: 0, offset: 0 }, { bodySid: 1, offset: 12346 }, { bodySid: 0, offset: 48494 }, { bodySid: 0, offset: 48718 }] },
    ripState: 'read',
};

test('the outline lists the partitions in file order, then the Random Index Pack', () => {
    const rows = outlineTree(outline);
    assert.deepEqual(
        rows.map((r) => r.label),
        ['Header partition', 'Body partition', 'Body partition', 'Footer partition', 'Random Index Pack'],
    );
    assert.equal(rows[1].detail, 'closed, complete · BodySID 1 · KAG 1');
    assert.deepEqual(
        rows[1].children.map((c) => [c.label, c.detail]),
        [
            ['Partition pack', undefined],
            ['Essence', '1 item'],
        ],
    );
    // The header metadata tree sits under the partition it was read from.
    const footerMetadata = rows[3].children.find((c) => c.label === 'Header metadata')!;
    assert.equal(footerMetadata.children[0].label, 'Preface');
    const headerMetadata = rows[0].children.find((c) => c.label === 'Header metadata')!;
    assert.equal(headerMetadata.children.length, 0);
    assert.equal(rows[4].detail, '4 entries');
});

test('an offset opens the deepest row that holds it', () => {
    const rows = outlineTree(outline);
    const label = (path: string[]) => {
        let list = rows;
        const out: string[] = [];
        for (const id of path) {
            const r = list.find((x) => x.id === id)!;
            out.push(r.label);
            list = r.children;
        }
        return out;
    };
    assert.deepEqual(label(pathToOffset(rows, 20000)), ['Body partition', 'Essence']);
    assert.deepEqual(label(pathToOffset(rows, 48620)), ['Body partition', 'Index table', 'Index table segment']);
    // A set is a KLV of its own: the sets it references are not inside it.
    assert.deepEqual(label(pathToOffset(rows, 51400)), ['Footer partition', 'Header metadata', 'Preface', 'ContentStorage', 'SourcePackage']);
    assert.deepEqual(label(pathToOffset(rows, 50050)), ['Footer partition', 'Header metadata', 'Preface']);
    assert.deepEqual(label(pathToOffset(rows, 52900)), ['Random Index Pack']);
    assert.deepEqual(pathToOffset(rows, 999999), []);
});

test("a finding's offset opens what it is about", () => {
    // The offsets the validator gives a finding: the key of a header
    // metadata set (as the outline found it), a partition pack, an index
    // table segment, an essence item, the Random Index Pack, and the start
    // of the header metadata when the set is not found.
    const rows = outlineTree(outline);
    const label = (path: string[]) => {
        let list = rows;
        const out: string[] = [];
        for (const id of path) {
            const r = list.find((x) => x.id === id)!;
            out.push(r.label);
            list = r.children;
        }
        return out;
    };
    assert.deepEqual(label(pathToOffset(rows, 50412)), ['Footer partition', 'Header metadata', 'Preface', 'ContentStorage']);
    assert.deepEqual(label(pathToOffset(rows, 51368)), ['Footer partition', 'Header metadata', 'Preface', 'ContentStorage', 'SourcePackage']);
    assert.deepEqual(label(pathToOffset(rows, 48718)), ['Footer partition', 'Partition pack']);
    assert.deepEqual(label(pathToOffset(rows, 12346)), ['Body partition', 'Partition pack']);
    assert.deepEqual(label(pathToOffset(rows, 48618)), ['Body partition', 'Index table', 'Index table segment']);
    assert.deepEqual(label(pathToOffset(rows, 12470)), ['Body partition', 'Essence']);
    assert.deepEqual(label(pathToOffset(rows, 52872)), ['Random Index Pack']);
    assert.deepEqual(label(pathToOffset(rows, 48842)), ['Footer partition', 'Header metadata']);
});

test('what was not read says so', () => {
    const rows = outlineTree({
        ...outline,
        partitions: [outline.partitions[0]],
        partitionsComplete: false,
        headerMetadata: null,
        headerMetadataState: 'not_read',
        headerMetadataPartition: null,
        rip: null,
        ripState: 'not_read',
    });
    assert.deepEqual(
        rows.map((r) => [r.label, r.detail ?? null, r.notRead ?? false]),
        [
            ['Header partition', 'closed, complete · KAG 1', false],
            ['Other partitions', 'not read', true],
            ['Header metadata', 'not read', true],
            ['Random Index Pack', 'not read', true],
        ],
    );
});

test('a long run of partitions shows as one row', () => {
    const rows = outlineTree({
        ...outline,
        partitionsOmitted: { after: 1, count: 2990, offset: 48494, length: 224 },
    });
    assert.equal(rows[2].label, '… 2,990 more partitions');
    assert.match(outlineText(rows), /^Header partition \(closed, complete · KAG 1\)  @ 0, 12\.1 KiB\n/);
});

test('a Generic Stream partition shows no open/closed status', () => {
    const rows = outlineTree({
        ...outline,
        partitions: [part('generic_stream', 0, 100, { closed: null, complete: null, bodySid: 3 })],
    });
    assert.equal(rows[0].detail, 'BodySID 3 · KAG 1');
});

test('what could not be read says why', () => {
    const rows = outlineTree({
        ...outline,
        partitions: [
            part('body', 0, 1000, {
                bodySid: 1,
                indexSid: 2,
                index: { offset: 124, length: 100, state: 'unreadable', error: 'bad index table segment', segments: [] },
                essence: { offset: 224, length: 776, scan: 'failed', error: 'essence item past its partition' },
                invalid: ['HeaderByteCount 18446744073709551615 runs past the end of the partition'],
            }),
        ],
        rip: { offset: 52872, length: 72, entries: [{ bodySid: 1, offset: 0 }, { bodySid: 1, offset: null }] },
    });
    assert.match(rows[0].detail!, /HeaderByteCount 18446744073709551615 runs past the end of the partition$/);
    assert.deepEqual(
        rows[0].children.slice(1).map((c) => [c.label, c.detail]),
        [
            ['Index table', 'could not be read: bad index table segment'],
            ['Essence', 'items not counted: essence item past its partition'],
        ],
    );
    const rip = rows.find((r) => r.label === 'Random Index Pack')!;
    assert.deepEqual(
        rip.children.map((c) => c.detail),
        ['partition at byte 0', 'points past the end of the file'],
    );
});

test('header metadata not converted to RegXML says it shows only the sets', () => {
    const rows = outlineTree({ ...outline, headerMetadataError: 'a set two Strong References name' });
    const footer = rows.find((r) => r.label === 'Footer partition')!;
    const hm = footer.children.find((c) => c.label === 'Header metadata')!;
    assert.equal(hm.detail, 'sets only, not converted to RegXML: a set two Strong References name');
});

test('header metadata read from a partition not listed says where it came from', () => {
    const rows = outlineTree({
        ...outline,
        partitions: [outline.partitions[0]],
        partitionsComplete: false,
    });
    const hm = rows.find((r) => r.id === 'hm')!;
    assert.equal(hm.detail, 'from the partition at byte 48,718');
    assert.equal(hm.children[0].label, 'Preface');
});
