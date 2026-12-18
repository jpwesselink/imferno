// Run: cd docs && npm test   (node --test, TypeScript via type stripping)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { selectPackage, volumeCount } from './packageFiles.ts';
import type { PickedFile } from './collectFiles.ts';

const file = (name: string, text = 'x') => new File([text], name);

/** An Asset Map of `count` volumes, with Id `id`. */
const assetMap = (count: number, id = 'urn:uuid:0a0a0a0a-0000-4000-8000-000000000001') =>
    file(
        'ASSETMAP.xml',
        `<?xml version="1.0"?><AssetMap xmlns="http://www.smpte-ra.org/schemas/429-9/2007/AM"><Id>${id}</Id><VolumeCount>${count}</VolumeCount><AssetList/></AssetMap>`,
    );

test('selectPackage keeps hidden files as package files, not as XML', async () => {
    const picked: PickedFile[] = [
        { file: file('ASSETMAP.xml'), path: 'PKG/ASSETMAP.xml' },
        { file: file('PKL_1.xml'), path: 'PKG/PKL_1.xml' },
        { file: file('video.mxf'), path: 'PKG/video.mxf' },
        { file: file('.DS_Store'), path: 'PKG/.DS_Store' },
        { file: file('._ASSETMAP.xml'), path: 'PKG/._ASSETMAP.xml' },
    ];
    const s = await selectPackage(picked);
    assert.ok(s);
    assert.equal(s.root, 'PKG/');
    // Listed like the command line tool lists the folder: a hidden file not
    // in the Asset Map is reported, not dropped silently.
    assert.deepEqual(s.files.map((p) => p.path).sort(), [
        'PKG/.DS_Store',
        'PKG/._ASSETMAP.xml',
        'PKG/ASSETMAP.xml',
        'PKG/PKL_1.xml',
        'PKG/video.mxf',
    ]);
    assert.deepEqual(s.xml.map((p) => p.path).sort(), ['PKG/ASSETMAP.xml', 'PKG/PKL_1.xml']);
    assert.equal(s.mxf, 1);
});

test('selectPackage takes a package folder without MXF files', async () => {
    const picked: PickedFile[] = [
        { file: file('ASSETMAP.xml'), path: 'PKG/ASSETMAP.xml' },
        { file: file('PKL_1.xml'), path: 'PKG/PKL_1.xml' },
        { file: file('CPL_1.xml'), path: 'PKG/CPL_1.xml' },
    ];
    const s = await selectPackage(picked);
    assert.ok(s);
    assert.equal(s.mxf, 0);
    assert.equal(s.files.length, 3);
});

test('selectPackage shows the README as text, not as XML', async () => {
    const picked: PickedFile[] = [
        { file: file('ASSETMAP.xml'), path: 'PKG/ASSETMAP.xml' },
        { file: file('README.md'), path: 'PKG/README.md' },
        { file: file('notes.md'), path: 'PKG/sub/notes.md' },
    ];
    const s = await selectPackage(picked);
    assert.ok(s);
    assert.deepEqual(s.text.map((p) => p.path), ['PKG/README.md']);
    assert.deepEqual(s.xml.map((p) => p.path), ['PKG/ASSETMAP.xml']);
});

test('selectPackage needs an Asset Map', async () => {
    const picked: PickedFile[] = [
        { file: file('PKL_1.xml'), path: 'PKG/PKL_1.xml' },
        { file: file('video.mxf'), path: 'PKG/video.mxf' },
    ];
    assert.equal(await selectPackage(picked), null);
});

test('selectPackage reads the volume folders of a package on two volumes', async () => {
    const picked: PickedFile[] = [
        { file: assetMap(2), path: 'PKG/vol1/ASSETMAP.xml' },
        { file: file('VOLINDEX.xml'), path: 'PKG/vol1/VOLINDEX.xml' },
        { file: file('PKL_1.xml'), path: 'PKG/vol1/PKL_1.xml' },
        { file: file('README.md'), path: 'PKG/vol1/README.md' },
        { file: file('video.mxf.aa'), path: 'PKG/vol1/video.mxf.aa' },
        { file: assetMap(2), path: 'PKG/vol2/ASSETMAP.xml' },
        { file: file('VOLINDEX.xml'), path: 'PKG/vol2/VOLINDEX.xml' },
        { file: file('video.mxf.ab'), path: 'PKG/vol2/video.mxf.ab' },
    ];
    const s = await selectPackage(picked);
    assert.ok(s);
    assert.equal(s.root, 'PKG/');
    assert.equal(s.files.length, 8);
    assert.deepEqual(s.xml.map((p) => p.path).sort(), [
        'PKG/vol1/ASSETMAP.xml',
        'PKG/vol1/PKL_1.xml',
        'PKG/vol1/VOLINDEX.xml',
        'PKG/vol2/ASSETMAP.xml',
        'PKG/vol2/VOLINDEX.xml',
    ]);
    assert.deepEqual(s.text.map((p) => p.path), ['PKG/vol1/README.md']);
});

test('selectPackage reads three volume folders under any names', async () => {
    const picked: PickedFile[] = [
        { file: assetMap(3), path: 'PKG/disk-c/ASSETMAP.xml' },
        { file: file('VOLINDEX.xml'), path: 'PKG/disk-c/VOLINDEX.xml' },
        { file: file('PKL_1.xml'), path: 'PKG/disk-c/PKL_1.xml' },
        { file: file('video.mxf.aa'), path: 'PKG/disk-c/video.mxf.aa' },
        { file: assetMap(3), path: 'PKG/disk-a/ASSETMAP.xml' },
        { file: file('VOLINDEX.xml'), path: 'PKG/disk-a/VOLINDEX.xml' },
        { file: file('video.mxf.ab'), path: 'PKG/disk-a/video.mxf.ab' },
        { file: file('audio.mxf'), path: 'PKG/disk-a/audio.mxf' },
        { file: assetMap(3), path: 'PKG/disk-b/ASSETMAP.xml' },
        { file: file('VOLINDEX.xml'), path: 'PKG/disk-b/VOLINDEX.xml' },
        { file: file('video.mxf.ac'), path: 'PKG/disk-b/video.mxf.ac' },
    ];
    const s = await selectPackage(picked);
    assert.ok(s);
    assert.equal(s.root, 'PKG/');
    assert.equal(s.files.length, 11);
    assert.deepEqual(s.xml.map((p) => p.path).sort(), [
        'PKG/disk-a/ASSETMAP.xml',
        'PKG/disk-a/VOLINDEX.xml',
        'PKG/disk-b/ASSETMAP.xml',
        'PKG/disk-b/VOLINDEX.xml',
        'PKG/disk-c/ASSETMAP.xml',
        'PKG/disk-c/PKL_1.xml',
        'PKG/disk-c/VOLINDEX.xml',
    ]);
});

test('selectPackage takes one volume folder as the package', async () => {
    const picked: PickedFile[] = [
        { file: file('ASSETMAP.xml'), path: 'vol1/ASSETMAP.xml' },
        { file: file('VOLINDEX.xml'), path: 'vol1/VOLINDEX.xml' },
        { file: file('PKL_1.xml'), path: 'vol1/PKL_1.xml' },
    ];
    const s = await selectPackage(picked);
    assert.ok(s);
    assert.equal(s.root, 'vol1/');
    assert.equal(s.xml.length, 3);
});

test('selectPackage reads one of two ordinary packages side by side, not both', async () => {
    // Every package of ST 2067-2:2016 or 2020 has an ASSETMAP.xml and a
    // VOLINDEX.xml: two such folders are not a volume set.
    const picked: PickedFile[] = [
        { file: assetMap(1), path: 'DROP/A/ASSETMAP.xml' },
        { file: file('VOLINDEX.xml'), path: 'DROP/A/VOLINDEX.xml' },
        { file: file('PKL_1.xml'), path: 'DROP/A/PKL_1.xml' },
        { file: file('video.mxf'), path: 'DROP/A/video.mxf' },
        { file: assetMap(1, 'urn:uuid:0b0b0b0b-0000-4000-8000-000000000001'), path: 'DROP/B/ASSETMAP.xml' },
        { file: file('VOLINDEX.xml'), path: 'DROP/B/VOLINDEX.xml' },
        { file: file('PKL_2.xml'), path: 'DROP/B/PKL_2.xml' },
        { file: file('video.mxf'), path: 'DROP/B/video.mxf' },
    ];
    const s = await selectPackage(picked);
    assert.ok(s);
    assert.equal(s.root, 'DROP/A/');
    assert.deepEqual(s.files.map((p) => p.path).sort(), [
        'DROP/A/ASSETMAP.xml',
        'DROP/A/PKL_1.xml',
        'DROP/A/VOLINDEX.xml',
        'DROP/A/video.mxf',
    ]);
    assert.deepEqual(s.xml.map((p) => p.path).sort(), ['DROP/A/ASSETMAP.xml', 'DROP/A/PKL_1.xml', 'DROP/A/VOLINDEX.xml']);
});

test('selectPackage gives the Asset Map of another package beside the volumes, to be reported', async () => {
    const picked: PickedFile[] = [
        { file: assetMap(2), path: 'PKG/vol1/ASSETMAP.xml' },
        { file: file('VOLINDEX.xml'), path: 'PKG/vol1/VOLINDEX.xml' },
        { file: file('PKL_1.xml'), path: 'PKG/vol1/PKL_1.xml' },
        { file: assetMap(1, 'urn:uuid:0b0b0b0b-0000-4000-8000-000000000001'), path: 'PKG/other/ASSETMAP.xml' },
        { file: file('VOLINDEX.xml'), path: 'PKG/other/VOLINDEX.xml' },
        { file: file('PKL_2.xml'), path: 'PKG/other/PKL_2.xml' },
    ];
    const s = await selectPackage(picked);
    assert.ok(s);
    assert.equal(s.root, 'PKG/');
    assert.deepEqual(s.xml.map((p) => p.path).sort(), [
        'PKG/other/ASSETMAP.xml',
        'PKG/vol1/ASSETMAP.xml',
        'PKG/vol1/PKL_1.xml',
        'PKG/vol1/VOLINDEX.xml',
    ]);
});

test('volumeCount reads the VolumeCount before the AssetList', () => {
    assert.equal(volumeCount('<AssetMap><VolumeCount> 3 </VolumeCount><AssetList/></AssetMap>'), 3);
    assert.equal(volumeCount('<am:AssetMap><am:VolumeCount>1</am:VolumeCount></am:AssetMap>'), 1);
    assert.equal(volumeCount('<AssetMap><AssetList><VolumeCount>2</VolumeCount></AssetList></AssetMap>'), null);
});
