// Run: cd docs && npm test   (node --test, TypeScript via type stripping)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { selectPackage } from './packageFiles.ts';
import type { PickedFile } from './collectFiles.ts';

const file = (name: string) => new File(['x'], name);

test('selectPackage keeps hidden files as package files, not as XML', () => {
    const picked: PickedFile[] = [
        { file: file('ASSETMAP.xml'), path: 'PKG/ASSETMAP.xml' },
        { file: file('PKL_1.xml'), path: 'PKG/PKL_1.xml' },
        { file: file('video.mxf'), path: 'PKG/video.mxf' },
        { file: file('.DS_Store'), path: 'PKG/.DS_Store' },
        { file: file('._ASSETMAP.xml'), path: 'PKG/._ASSETMAP.xml' },
    ];
    const s = selectPackage(picked);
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

test('selectPackage takes a package folder without MXF files', () => {
    const picked: PickedFile[] = [
        { file: file('ASSETMAP.xml'), path: 'PKG/ASSETMAP.xml' },
        { file: file('PKL_1.xml'), path: 'PKG/PKL_1.xml' },
        { file: file('CPL_1.xml'), path: 'PKG/CPL_1.xml' },
    ];
    const s = selectPackage(picked);
    assert.ok(s);
    assert.equal(s.mxf, 0);
    assert.equal(s.files.length, 3);
});

test('selectPackage shows the README as text, not as XML', () => {
    const picked: PickedFile[] = [
        { file: file('ASSETMAP.xml'), path: 'PKG/ASSETMAP.xml' },
        { file: file('README.md'), path: 'PKG/README.md' },
        { file: file('notes.md'), path: 'PKG/sub/notes.md' },
    ];
    const s = selectPackage(picked);
    assert.ok(s);
    assert.deepEqual(s.text.map((p) => p.path), ['PKG/README.md']);
    assert.deepEqual(s.xml.map((p) => p.path), ['PKG/ASSETMAP.xml']);
});

test('selectPackage needs an Asset Map', () => {
    const picked: PickedFile[] = [
        { file: file('PKL_1.xml'), path: 'PKG/PKL_1.xml' },
        { file: file('video.mxf'), path: 'PKG/video.mxf' },
    ];
    assert.equal(selectPackage(picked), null);
});
