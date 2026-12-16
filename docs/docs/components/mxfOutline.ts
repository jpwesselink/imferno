// The outline of an MXF file as validatePackage returns it (`mxf` in
// its result, one per MXF file), turned into the rows of a collapsible tree:
// partitions in file order with their header metadata, index tables and
// essence, then the Random Index Pack. Each row knows the bytes it covers,
// so a finding at a byte offset opens the row that holds that offset.

import type {
    MxfEssenceKind,
    MxfField,
    MxfLabel,
    MxfMetadataSet,
    MxfOmitted,
    MxfOutline,
    MxfPartition,
    MxfRange,
} from '../../../crates/imferno-wasm/types';

// The types are those generated from imferno-core (types.d.ts of
// @imferno/wasm).
export type { MxfOutline };
export type Partition = MxfPartition;
export type Field = MxfField;
type Label = MxfLabel;
type MetadataSet = MxfMetadataSet;
type Omitted = MxfOmitted;
type Range = MxfRange;
type EssenceKind = MxfEssenceKind;

/** One row of the tree. */
export interface OutlineNode {
    id: string;
    label: string;
    /** A short line after the label (plain text). */
    detail?: string;
    /** Name/value pairs shown when the row is open. */
    fields?: Field[];
    offset?: number;
    length?: number;
    /** A set of the header metadata (its label is a class name). */
    set?: boolean;
    /** Not read by imferno (read caps, or no check needed it). */
    notRead?: boolean;
    children: OutlineNode[];
}

/** The badge of an MXF file in the file list, by what it carries. */
export const KIND_LABEL: Record<EssenceKind, string> = {
    picture: 'PICTURE',
    sound: 'SOUND',
    timed_text: 'TEXT',
    iab: 'IAB',
    isxd: 'ISXD',
    sadm: 'S-ADM',
    adm: 'ADM',
    data: 'DATA',
};

export function humanSize(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
    if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MiB`;
    return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GiB`;
}

const n = (x: number) => x.toLocaleString('en-US');
const plural = (count: number, one: string, many = `${one}s`) => `${n(count)} ${count === 1 ? one : many}`;
const labelName = (l: Label) => l.name ?? l.ul;

const PARTITION_LABEL: Record<Partition['kind'], string> = {
    header: 'Header partition',
    body: 'Body partition',
    footer: 'Footer partition',
    generic_stream: 'Generic stream partition',
};

function omittedNode(id: string, o: Omitted, what: string): OutlineNode {
    return { id, label: `… ${n(o.count)} more ${what}`, offset: o.offset, length: o.length, children: [] };
}

function setNode(set: MetadataSet, id: string): OutlineNode {
    const children = set.children.map((c, i) => setNode(c, `${id}.${i}`));
    if (set.omitted) children.push({ id: `${id}.more`, label: `… ${n(set.omitted)} more sets`, children: [] });
    return {
        id,
        label: set.class,
        set: true,
        fields: set.fields,
        offset: set.offset ?? undefined,
        length: set.length ?? undefined,
        children,
    };
}

function headerMetadataNode(o: MxfOutline, id: string, range: Range | null): OutlineNode {
    const node: OutlineNode = {
        id,
        label: 'Header metadata',
        offset: range?.offset,
        length: range?.length,
        children: [],
    };
    if (o.headerMetadata) node.children.push(setNode(o.headerMetadata, `${id}.set`));
    // Read, but not converted to RegXML: the sets without their items.
    if (o.headerMetadataState === 'read' && o.headerMetadataError) {
        node.detail = `sets only, not converted to RegXML: ${o.headerMetadataError}`;
    }
    return node;
}

function partitionNode(o: MxfOutline, p: Partition, id: string): OutlineNode {
    const sids = [p.bodySid ? `BodySID ${p.bodySid}` : null, p.indexSid ? `IndexSID ${p.indexSid}` : null].filter(Boolean);
    // A Generic Stream partition has no open/closed, complete/incomplete status.
    const status = p.closed == null || p.complete == null ? null : `${p.closed ? 'closed' : 'open'}, ${p.complete ? 'complete' : 'incomplete'}`;
    const node: OutlineNode = {
        id,
        label: PARTITION_LABEL[p.kind],
        detail: [status, ...sids, `KAG ${p.kag}`, ...(p.invalid ?? [])].filter(Boolean).join(' · '),
        offset: p.offset,
        length: p.length,
        children: [],
    };
    node.children.push({
        id: `${id}.pack`,
        label: 'Partition pack',
        offset: p.offset,
        length: p.packLength,
        fields: p.essenceContainers.map((l) => ({ name: 'Essence container', value: labelName(l), label: l.name ? l.ul : null })),
        children: [],
    });
    const holdsTree = o.headerMetadata && o.headerMetadataPartition === p.offset;
    if (p.headerMetadata || holdsTree) {
        node.children.push(headerMetadataNode(holdsTree ? o : { ...o, headerMetadata: null }, `${id}.hm`, p.headerMetadata ?? null));
    }
    if (p.index) {
        const ix = p.index;
        const idx: OutlineNode = {
            id: `${id}.index`,
            label: 'Index table',
            offset: ix.offset,
            length: ix.length,
            notRead: ix.state === 'not_read',
            detail:
                ix.state === 'not_read'
                    ? 'not read'
                    : ix.state === 'unreadable'
                      ? `could not be read${ix.error ? `: ${ix.error}` : ''}`
                      : plural(ix.segments.length + (ix.omitted?.count ?? 0), 'segment'),
            children: [],
        };
        ix.segments.forEach((s, i) => {
            idx.children.push({
                id: `${id}.index.${i}`,
                label: 'Index table segment',
                detail: [s.editRate ? `edit rate ${s.editRate}` : null, `start ${s.start != null ? n(s.start) : 'out of range'}`, `duration ${s.duration != null ? n(s.duration) : 'out of range'}`, s.entries ? plural(s.entries, 'entry', 'entries') : s.editUnitByteCount ? `${n(s.editUnitByteCount)} bytes per edit unit` : null]
                    .filter(Boolean)
                    .join(' · '),
                offset: s.offset,
                length: s.length,
                children: [],
            });
            if (ix.omitted && ix.omitted.after === i) idx.children.push(omittedNode(`${id}.index.more`, ix.omitted, 'segments'));
        });
        node.children.push(idx);
    }
    if (p.essence) {
        const e = p.essence;
        let detail: string;
        if (e.scan === 'counted') {
            const parts = [plural(e.items ?? 0, 'item')];
            if (e.encrypted) parts.push(`${n(e.encrypted)} encrypted`);
            if (e.fill) parts.push(`${n(e.fill)} fill`);
            detail = parts.join(' · ');
        } else if (e.scan === 'not_scanned') {
            detail = 'items not counted: the file is over 64 MiB';
        } else if (e.scan === 'failed') {
            detail = `items not counted${e.error ? `: ${e.error}` : ''}`;
        } else {
            detail = 'items not read';
        }
        node.children.push({ id: `${id}.essence`, label: 'Essence', detail, offset: e.offset, length: e.length, children: [] });
    }
    return node;
}

/** The rows of the outline, top level first. */
export function outlineTree(o: MxfOutline): OutlineNode[] {
    const rows: OutlineNode[] = [];
    if (o.runIn > 0) rows.push({ id: 'runin', label: 'Run-In', offset: 0, length: o.runIn, children: [] });
    o.partitions.forEach((p, i) => {
        rows.push(partitionNode(o, p, `p${i}`));
        if (o.partitionsOmitted && o.partitionsOmitted.after === i) rows.push(omittedNode('p.more', o.partitionsOmitted, 'partitions'));
    });
    if (!o.partitionsComplete) {
        rows.push({ id: 'p.unread', label: 'Other partitions', detail: 'not read', notRead: true, children: [] });
    }
    // Header metadata that no listed partition holds (or that was not read).
    const placed = o.partitions.some((p) => o.headerMetadataPartition != null && p.offset === o.headerMetadataPartition);
    if (o.headerMetadataState !== 'read' || (o.headerMetadata && !placed)) {
        const node = headerMetadataNode(o, 'hm', null);
        if (o.headerMetadataState === 'not_read') {
            node.detail = 'not read';
            node.notRead = true;
        } else if (o.headerMetadataState === 'absent' || o.headerMetadataState === 'unreadable') {
            node.detail = o.headerMetadataError ? `could not be read: ${o.headerMetadataError}` : 'none';
        } else if (o.headerMetadataPartition != null) {
            // Read from a partition that is not listed (not every partition was found).
            node.detail = `from the partition at byte ${n(o.headerMetadataPartition)}`;
        }
        rows.push(node);
    }
    if (o.rip) {
        const rip: OutlineNode = {
            id: 'rip',
            label: 'Random Index Pack',
            detail: plural(o.rip.entries.length + (o.rip.omitted?.count ?? 0), 'entry', 'entries'),
            offset: o.rip.offset,
            length: o.rip.length,
            children: [],
        };
        o.rip.entries.forEach((e, i) => {
            rip.children.push({
                id: `rip.${i}`,
                label: `BodySID ${e.bodySid}`,
                detail: e.offset != null ? `partition at byte ${n(e.offset)}` : 'points past the end of the file',
                children: [],
            });
            if (o.rip!.omitted && o.rip!.omitted.after === i) {
                rip.children.push({ id: 'rip.more', label: `… ${n(o.rip!.omitted.count)} more entries`, children: [] });
            }
        });
        rows.push(rip);
    } else {
        rows.push({
            id: 'rip',
            label: 'Random Index Pack',
            detail: o.ripState === 'not_read' ? 'not read' : o.ripState === 'unreadable' ? 'could not be read' : 'none',
            notRead: o.ripState === 'not_read',
            children: [],
        });
    }
    return rows;
}

/** The ids from the top row down to the deepest row whose bytes hold `offset`. */
export function pathToOffset(rows: OutlineNode[], offset: number, above: string[] = []): string[] {
    // Every row is searched: a set of the header metadata is a KLV of its
    // own, so the sets it references are not inside its bytes.
    let best: string[] = [];
    for (const row of rows) {
        const path = [...above, row.id];
        if (row.offset != null && row.length != null && offset >= row.offset && offset < row.offset + row.length) {
            if (path.length > best.length) best = path;
        }
        const inner = pathToOffset(row.children, offset, path);
        if (inner.length > best.length) best = inner;
    }
    return best;
}

/** The outline as indented text (for Copy). */
export function outlineText(rows: OutlineNode[], depth = 0): string {
    let out = '';
    for (const r of rows) {
        const at = r.offset != null ? `  @ ${n(r.offset)}${r.length != null ? `, ${humanSize(r.length)}` : ''}` : '';
        out += `${'  '.repeat(depth)}${r.label}${r.detail ? ` (${r.detail})` : ''}${at}\n`;
        for (const f of r.fields ?? []) out += `${'  '.repeat(depth + 1)}${f.name}: ${f.value}\n`;
        out += outlineText(r.children, depth + 1);
    }
    return out;
}
