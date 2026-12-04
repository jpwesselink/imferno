// A dropped or picked package folder with its MXF files, validated as the
// command line tool validates a folder: the XML documents, asset presence
// and size, the MXF checks and, when asked, the hashes. The validator runs
// in a worker and reads each file a slice at a time (File.slice with
// FileReaderSync), only the parts the checks need; hashing reads every
// file whole, in chunks. Nothing leaves the browser.

import type { PickedFile } from './collectFiles';

const isHidden = (name: string) => name.startsWith('.');

/** Largest XML document read as text, as the command line tool reads them. */
const MAX_XML_BYTES = 64 * 1024 * 1024;

/** Largest text file (README.md, a sidecar .txt) shown in the file browser. */
const MAX_TEXT_BYTES = 1024 * 1024;

/** A small text file of the package folder, shown as text: `.md`, `.txt`. */
const isText = (name: string) => /\.(md|txt)$/i.test(name);

export interface PackageSelection {
    /** Folder of the Asset Map, as a path prefix (`MyPackage/`, or `` for loose files). */
    root: string;
    /** The XML documents in that folder, read as text (keys: their paths). */
    xml: PickedFile[];
    /** The small text files in that folder (a README.md), shown as text; not validated as XML. */
    text: PickedFile[];
    /** Every file under that folder, XML and MXF. */
    files: PickedFile[];
    /** How many of them are MXF files. */
    mxf: number;
}

/** How much of an Asset Map is read to find its VolumeCount (before its AssetList). */
const ASSETMAP_HEAD_BYTES = 64 * 1024;

/**
 * The VolumeCount of an Asset Map, read from its text before the
 * AssetList; `null` when it gives none.
 */
export function volumeCount(assetMap: string): number | null {
    const head = assetMap.split(/<(?:[\w.-]+:)?AssetList[\s>]/)[0];
    const m = /<(?:[\w.-]+:)?VolumeCount>\s*(\d+)\s*</.exec(head);
    return m ? Number(m[1]) : null;
}

/**
 * The package of a drop or pick: the folder of the Asset Map nearest the
 * top, its XML documents and every file under it. The files are checked as
 * the command line tool checks a folder (presence, size, hash, MXF headers),
 * also when there are no MXF files among them. `null` without an Asset Map
 * (then only the XML is checked).
 *
 * A folder of volumes is read as the command line tool reads one: when
 * folders side by side each hold an Asset Map and one of those names more
 * than one volume (VolumeCount above 1), their parent is the package
 * folder, the XML of each such volume folder is read, and of the other
 * folders beside them only the Asset Map, so the validator can say they
 * were left out. Otherwise (two ordinary packages side by side, say) the
 * package is that of the Asset Map nearest the top, first by path.
 */
export async function selectPackage(picked: PickedFile[]): Promise<PackageSelection | null> {
    // Hidden files (`.DS_Store`, macOS `._*` resource forks) are package
    // files like any other, as the command line tool lists the folder: one
    // that is not in the Asset Map is reported (UnlistedEssence). They are
    // not read as XML documents or taken for the Asset Map.
    const visible = picked.filter((p) => !p.path.split('/').some(isHidden));
    const maps = visible
        .filter((p) => p.file.name.toLowerCase() === 'assetmap.xml')
        .sort((a, b) => a.path.split('/').length - b.path.split('/').length || (a.path < b.path ? -1 : 1));
    if (maps.length === 0) return null;
    const dirOf = (p: PickedFile) => p.path.slice(0, p.path.length - p.file.name.length);
    const depth = maps[0].path.split('/').length;
    const parentOf = (dir: string) => dir.slice(0, dir.slice(0, -1).lastIndexOf('/') + 1);
    // The folders with an Asset Map at the top depth, under one parent.
    const siblings = maps.filter((m) => m.path.split('/').length === depth && parentOf(dirOf(m)) === parentOf(dirOf(maps[0])));
    let volumes: string[] = [];
    if (siblings.length >= 2 && depth > 1) {
        for (const m of siblings) {
            const count = volumeCount(await m.file.slice(0, ASSETMAP_HEAD_BYTES).text());
            if (count !== null && count > 1) volumes.push(dirOf(m));
        }
    }
    const asVolumes = volumes.length > 0;
    if (!asVolumes) volumes = [];
    const root = asVolumes ? parentOf(dirOf(siblings[0])) : dirOf(maps[0]);
    // The other folders beside the volumes: their Asset Map only.
    const others = asVolumes ? siblings.filter((m) => !volumes.includes(dirOf(m))) : [];
    const xmlDirs = asVolumes ? volumes : [root];
    const files = [...new Map(picked.filter((p) => p.path.startsWith(root)).map((p) => [p.path, p])).values()];
    const mxf = files.filter((p) => p.file.name.toLowerCase().endsWith('.mxf')).length;
    const inXmlDir = (p: PickedFile) => xmlDirs.includes(dirOf(p));
    const xml = files.filter(
        (p) =>
            !isHidden(p.file.name) &&
            p.file.name.toLowerCase().endsWith('.xml') &&
            (inXmlDir(p) || others.includes(p)) &&
            p.file.size <= MAX_XML_BYTES,
    );
    const text = files.filter(
        (p) => !isHidden(p.file.name) && isText(p.file.name) && inXmlDir(p) && p.file.size <= MAX_TEXT_BYTES,
    );
    return { root, xml, text, files, mxf };
}

/** Bytes read so far of one file. */
export interface FileProgress {
    path: string;
    size: number;
    read: number;
}

export interface PackageRun {
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    result: Promise<{ result: any; read: Record<string, number> }>;
    cancel: () => void;
}

// The worker: loads the validator, gives it each file as { size, read }
// (a synchronous slice read), and posts the bytes read per file.
const WORKER = `
let mod = null;
self.onmessage = async (e) => {
    const { moduleUrl, wasmUrl, xml, files, options } = e.data;
    try {
        if (!mod) {
            mod = await import(moduleUrl);
            await mod.default(wasmUrl);
        }
        const reader = new FileReaderSync();
        const read = {};
        let last = 0;
        const map = {};
        for (const { path, file } of files) {
            read[path] = 0;
            map[path] = {
                size: file.size,
                read(offset, length) {
                    const buf = reader.readAsArrayBuffer(file.slice(offset, offset + length));
                    read[path] += buf.byteLength;
                    const now = Date.now();
                    if (now - last > 100) {
                        last = now;
                        self.postMessage({ type: 'progress', path, size: file.size, read: read[path] });
                    }
                    return new Uint8Array(buf);
                },
            };
        }
        const result = mod.validatePackageFiles(xml, map, options);
        self.postMessage({ type: 'done', result, read });
    } catch (err) {
        self.postMessage({ type: 'error', error: String(err && err.message ? err.message : err) });
    }
};
`;

/**
 * Validate the package in a worker. `moduleUrl` and `wasmUrl` locate the
 * validator (the same files the page loads). `onProgress` gets the bytes
 * read of a file as they grow; `cancel` stops the worker at once.
 */
export function validatePackageInWorker(
    selection: PackageSelection,
    xml: Record<string, string>,
    options: Record<string, unknown>,
    urls: { moduleUrl: string; wasmUrl: string },
    onProgress: (p: FileProgress) => void,
): PackageRun {
    const blobUrl = URL.createObjectURL(new Blob([WORKER], { type: 'text/javascript' }));
    const worker = new Worker(blobUrl, { type: 'module' });
    let settle: ((e: Error) => void) | null = null;
    const result = new Promise<{ result: unknown; read: Record<string, number> }>((resolve, reject) => {
        settle = reject;
        worker.onmessage = (e) => {
            const m = e.data;
            if (m.type === 'progress') onProgress({ path: m.path, size: m.size, read: m.read });
            else {
                worker.terminate();
                URL.revokeObjectURL(blobUrl);
                if (m.type === 'done') resolve({ result: m.result, read: m.read });
                else reject(new Error(m.error));
            }
        };
        worker.onerror = (e) => {
            worker.terminate();
            URL.revokeObjectURL(blobUrl);
            reject(new Error(e.message || 'the validator worker failed'));
        };
    });
    worker.postMessage({
        ...urls,
        xml,
        files: selection.files.map((p) => ({ path: p.path, file: p.file })),
        options,
    });
    return {
        result,
        cancel: () => {
            worker.terminate();
            URL.revokeObjectURL(blobUrl);
            settle?.(new Error('cancelled'));
        },
    };
}
