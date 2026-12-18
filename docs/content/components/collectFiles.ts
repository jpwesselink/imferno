// Collect the files of a drop or picker selection, including whole folders,
// and choose the ones the validator reads.
//
// The validator takes a flat { basename: xml } map: ASSETMAP.xml is the entry
// point and the PKL/CPL files are found by the basename of the Asset Map's
// <Path>. So subfolders are walked, every XML file is keyed by its basename,
// and when two subfolders hold a file with the same name one is kept and the
// others are reported.

/** A file plus where it was found, relative to the dropped/picked root. */
export interface PickedFile {
    file: File;
    /** e.g. `MyPackage/CPL/CPL_x.xml`; just the name for a loose file. */
    path: string;
}

export interface DuplicateName {
    name: string;
    kept: string;
    ignored: string[];
}

export interface Selection {
    /** XML files to read, one per basename. */
    xml: PickedFile[];
    /** Non-XML files (MXF essence and the like), not read. */
    skipped: number;
    /** XML files over the size limit, not read. */
    tooLarge: PickedFile[];
    /** Basenames found more than once; the kept path is the shallowest. */
    duplicates: DuplicateName[];
}

const isHidden = (name: string) => name.startsWith('.');
const depth = (path: string) => path.split('/').length;

/**
 * Pick the files the validator reads. Hidden files (`.DS_Store`, macOS
 * `._*` resource forks, which end in `.xml` too) are dropped without being
 * counted. For a duplicated basename the copy closest to the root wins (an
 * Asset Map sits at the package root, so its own files are usually nearest),
 * then the alphabetically first path.
 */
export function selectPackageFiles(picked: PickedFile[], maxBytes: number): Selection {
    const visible = picked.filter((p) => !isHidden(p.file.name));
    const isXml = (p: PickedFile) => p.file.name.toLowerCase().endsWith('.xml');
    const skipped = visible.filter((p) => !isXml(p)).length;
    const tooLarge = visible.filter((p) => isXml(p) && p.file.size > maxBytes);

    const byName = new Map<string, PickedFile[]>();
    for (const p of visible) {
        if (!isXml(p) || p.file.size > maxBytes) continue;
        const list = byName.get(p.file.name) ?? [];
        list.push(p);
        byName.set(p.file.name, list);
    }

    const xml: PickedFile[] = [];
    const duplicates: DuplicateName[] = [];
    for (const [name, list] of byName) {
        // Two entries with the same path are the same file picked twice.
        const unique = [...new Map(list.map((p) => [p.path, p])).values()];
        unique.sort((a, b) => depth(a.path) - depth(b.path) || (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));
        xml.push(unique[0]);
        if (unique.length > 1) {
            duplicates.push({ name, kept: unique[0].path, ignored: unique.slice(1).map((p) => p.path) });
        }
    }
    return { xml, skipped, tooLarge, duplicates };
}

// ─── File and Directory Entries API (drag and drop) ─────────────────────────
//
// Minimal structural types, so the walker can be tested with plain objects.

export interface FileEntryLike {
    isFile: boolean;
    isDirectory: boolean;
    name: string;
    file?: (ok: (f: File) => void, err?: (e: unknown) => void) => void;
    createReader?: () => { readEntries: (ok: (batch: FileEntryLike[]) => void, err?: (e: unknown) => void) => void };
}

/** All entries of a directory: readEntries returns batches (Chrome: 100) until an empty one. */
async function readAll(dir: FileEntryLike): Promise<FileEntryLike[]> {
    const reader = dir.createReader!();
    const out: FileEntryLike[] = [];
    for (;;) {
        const batch = await new Promise<FileEntryLike[]>((ok, err) => reader.readEntries(ok, err));
        if (batch.length === 0) return out;
        out.push(...batch);
    }
}

/** Every file below an entry, with its path. Hidden folders are not entered. */
export async function walkEntry(entry: FileEntryLike, prefix = ''): Promise<PickedFile[]> {
    const path = prefix ? `${prefix}/${entry.name}` : entry.name;
    if (entry.isFile) {
        const file = await new Promise<File>((ok, err) => entry.file!(ok, err));
        return [{ file, path }];
    }
    if (!entry.isDirectory || isHidden(entry.name)) return [];
    const children = await readAll(entry);
    const nested = await Promise.all(children.map((c) => walkEntry(c, path)));
    return nested.flat();
}

/**
 * Files of a drop, folders walked recursively. Entries are taken
 * synchronously, before any await: the DataTransfer is emptied once the
 * drop handler returns. Without webkitGetAsEntry, only the plain files.
 */
export function filesFromDataTransfer(dt: DataTransfer): Promise<PickedFile[]> {
    const items = Array.from(dt.items ?? []).filter((i) => i.kind === 'file');
    const canWalk = items.length > 0 && typeof items[0].webkitGetAsEntry === 'function';
    if (!canWalk) return Promise.resolve(filesFromList(dt.files));
    const entries: FileEntryLike[] = [];
    const loose: File[] = [];
    for (const item of items) {
        const entry = item.webkitGetAsEntry() as FileEntryLike | null;
        if (entry) entries.push(entry);
        else {
            const f = item.getAsFile();
            if (f) loose.push(f);
        }
    }
    return Promise.all(entries.map((e) => walkEntry(e))).then((nested) => [
        ...nested.flat(),
        ...loose.map((file) => ({ file, path: file.name })),
    ]);
}

/** Files from an <input type="file">, with paths for a folder pick (webkitdirectory). */
export function filesFromList(list: FileList | File[]): PickedFile[] {
    return Array.from(list).map((file) => ({ file, path: file.webkitRelativePath || file.name }));
}
