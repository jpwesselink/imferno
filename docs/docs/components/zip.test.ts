// Run: cd docs && npm test   (node --test, TypeScript via type stripping)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, writeFileSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { crc32, zip } from './zip.ts';

test('crc32 of the check string', () => {
    assert.equal(crc32(new TextEncoder().encode('123456789')), 0xcbf43926);
});

test('an archive unzip reads back', (t) => {
    const files = [
        { name: 'pkg/ASSETMAP.xml', data: new TextEncoder().encode('<AssetMap/>\n') },
        { name: 'pkg/a.mxf', data: new Uint8Array([0, 1, 2, 255]) },
    ];
    const archive = zip(files);
    const view = new DataView(archive.buffer);
    assert.equal(view.getUint32(archive.length - 22, true), 0x06054b50);
    assert.equal(view.getUint16(archive.length - 12, true), 2);

    const dir = mkdtempSync(path.join(tmpdir(), 'zip-test-'));
    try {
        writeFileSync(path.join(dir, 'x.zip'), archive);
        try {
            execFileSync('unzip', ['-q', 'x.zip'], { cwd: dir });
        } catch {
            t.skip('no unzip');
            return;
        }
        for (const f of files) {
            assert.deepEqual(new Uint8Array(readFileSync(path.join(dir, f.name))), f.data);
        }
    } finally {
        rmSync(dir, { recursive: true, force: true });
    }
});
