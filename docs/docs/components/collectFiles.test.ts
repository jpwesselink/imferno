// Run: cd docs && npm test   (node --test, TypeScript via type stripping)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
    filesFromDataTransfer,
    filesFromList,
    selectPackageFiles,
    walkEntry,
    type FileEntryLike,
    type PickedFile,
} from './collectFiles.ts';

const MAX = 2 * 1024 * 1024;

function file(name: string, size = 10): File {
    return new File(['x'.repeat(size)], name);
}

function fileEntry(name: string, size = 10): FileEntryLike {
    return { isFile: true, isDirectory: false, name, file: (ok) => ok(file(name, size)) };
}

/** A directory whose reader hands out `batchSize` entries per readEntries call. */
function dirEntry(name: string, children: FileEntryLike[], batchSize = 2): FileEntryLike {
    return {
        isFile: false,
        isDirectory: true,
        name,
        createReader: () => {
            let i = 0;
            return {
                readEntries: (ok) => {
                    const batch = children.slice(i, i + batchSize);
                    i += batchSize;
                    setTimeout(() => ok(batch), 0);
                },
            };
        },
    };
}

const paths = (ps: PickedFile[]) => ps.map((p) => p.path).sort();

test('walkEntry reads every batch of a directory and recurses', async () => {
    const pkg = dirEntry('PKG', [
        fileEntry('ASSETMAP.xml'),
        fileEntry('VOLINDEX.xml'),
        fileEntry('PKL_1.xml'),
        fileEntry('video.mxf'),
        dirEntry('CPL', [fileEntry('CPL_a.xml'), dirEntry('deeper', [fileEntry('CPL_b.xml')])]),
    ]);
    const out = await walkEntry(pkg);
    assert.deepEqual(paths(out), [
        'PKG/ASSETMAP.xml',
        'PKG/CPL/CPL_a.xml',
        'PKG/CPL/deeper/CPL_b.xml',
        'PKG/PKL_1.xml',
        'PKG/VOLINDEX.xml',
        'PKG/video.mxf',
    ]);
});

test('walkEntry handles more entries than one batch (Chrome returns 100 at a time)', async () => {
    const many = Array.from({ length: 250 }, (_, i) => fileEntry(`f${i}.mxf`));
    const out = await walkEntry(dirEntry('big', many, 100));
    assert.equal(out.length, 250);
});

test('walkEntry does not enter hidden folders', async () => {
    const out = await walkEntry(dirEntry('PKG', [fileEntry('ASSETMAP.xml'), dirEntry('.Trashes', [fileEntry('CPL_x.xml')])]));
    assert.deepEqual(paths(out), ['PKG/ASSETMAP.xml']);
});

test('selectPackageFiles keeps XML, counts non-XML, ignores hidden files', () => {
    const picked: PickedFile[] = [
        { file: file('ASSETMAP.xml'), path: 'PKG/ASSETMAP.xml' },
        { file: file('PKL_1.XML'), path: 'PKG/PKL_1.XML' },
        { file: file('video.mxf'), path: 'PKG/video.mxf' },
        { file: file('audio.mxf'), path: 'PKG/audio.mxf' },
        { file: file('.DS_Store'), path: 'PKG/.DS_Store' },
        { file: file('._ASSETMAP.xml'), path: 'PKG/._ASSETMAP.xml' },
    ];
    const s = selectPackageFiles(picked, MAX);
    assert.deepEqual(paths(s.xml), ['PKG/ASSETMAP.xml', 'PKG/PKL_1.XML']);
    assert.equal(s.skipped, 2);
    assert.deepEqual(s.duplicates, []);
    assert.deepEqual(s.tooLarge, []);
});

test('selectPackageFiles reports XML over the size limit', () => {
    const s = selectPackageFiles([{ file: file('CPL_big.xml', 50), path: 'CPL_big.xml' }], 20);
    assert.deepEqual(s.xml, []);
    assert.deepEqual(paths(s.tooLarge), ['CPL_big.xml']);
});

test('duplicate basenames: shallowest path wins, then alphabetical, others reported', () => {
    const picked: PickedFile[] = [
        { file: file('CPL_a.xml'), path: 'PKG/old/CPL_a.xml' },
        { file: file('CPL_a.xml'), path: 'PKG/CPL_a.xml' },
        { file: file('CPL_a.xml'), path: 'PKG/backup/CPL_a.xml' },
        { file: file('ASSETMAP.xml'), path: 'PKG/ASSETMAP.xml' },
    ];
    const s = selectPackageFiles(picked, MAX);
    assert.deepEqual(paths(s.xml), ['PKG/ASSETMAP.xml', 'PKG/CPL_a.xml']);
    assert.deepEqual(s.duplicates, [
        { name: 'CPL_a.xml', kept: 'PKG/CPL_a.xml', ignored: ['PKG/backup/CPL_a.xml', 'PKG/old/CPL_a.xml'] },
    ]);
});

test('the same file picked twice is not a duplicate', () => {
    const f = file('ASSETMAP.xml');
    const s = selectPackageFiles([{ file: f, path: 'ASSETMAP.xml' }, { file: f, path: 'ASSETMAP.xml' }], MAX);
    assert.equal(s.xml.length, 1);
    assert.deepEqual(s.duplicates, []);
});

test('filesFromDataTransfer: folders and loose files in one drop', async () => {
    const items = [
        { kind: 'file', webkitGetAsEntry: () => dirEntry('PKG', [fileEntry('ASSETMAP.xml'), fileEntry('PKL_1.xml')]), getAsFile: () => null },
        { kind: 'file', webkitGetAsEntry: () => fileEntry('CPL_x.xml'), getAsFile: () => null },
        { kind: 'string', webkitGetAsEntry: () => null, getAsFile: () => null },
    ];
    const dt = { items, files: [] } as unknown as DataTransfer;
    assert.deepEqual(paths(await filesFromDataTransfer(dt)), ['CPL_x.xml', 'PKG/ASSETMAP.xml', 'PKG/PKL_1.xml']);
});

test('filesFromDataTransfer falls back to files without webkitGetAsEntry', async () => {
    const dt = { items: [{ kind: 'file' }], files: [file('ASSETMAP.xml')] } as unknown as DataTransfer;
    assert.deepEqual(paths(await filesFromDataTransfer(dt)), ['ASSETMAP.xml']);
});

test('filesFromList uses webkitRelativePath from a folder pick', () => {
    const f = file('CPL_a.xml');
    Object.defineProperty(f, 'webkitRelativePath', { value: 'PKG/CPL/CPL_a.xml' });
    assert.deepEqual(paths(filesFromList([f, file('ASSETMAP.xml')])), ['ASSETMAP.xml', 'PKG/CPL/CPL_a.xml']);
});
