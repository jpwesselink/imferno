import { useEffect, useMemo, useRef, useState } from 'react';
import { humanSize, outlineTree, pathToOffset, type MxfOutline, type OutlineNode } from './mxfOutline';

// The outline of an MXF file in the file browser: a collapsible tree in
// file order, the byte offset of each row in a muted column. Same Tailwind
// vocabulary as PackageFileBrowser.

const Chevron = ({ open }: { open: boolean }) => (
    <svg width={12} height={12} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" className={`transition-transform ${open ? 'rotate-90' : ''}`}>
        <path d="m9 18 6-6-6-6" />
    </svg>
);

/** Rows open at first: the top level and the sets just under it. */
function initiallyOpen(rows: OutlineNode[], depth = 0, out = new Set<string>()): Set<string> {
    for (const r of rows) {
        if (depth < 1 || (r.id.endsWith('.hm') && depth < 2) || r.id.endsWith('.hm.set')) out.add(r.id);
        initiallyOpen(r.children, depth + 1, out);
    }
    return out;
}

function Row({
    node,
    depth,
    open,
    hit,
    toggle,
}: {
    node: OutlineNode;
    depth: number;
    open: Set<string>;
    hit: string | null;
    toggle: (id: string) => void;
}) {
    const isOpen = open.has(node.id);
    const expandable = node.children.length > 0 || (node.fields?.length ?? 0) > 0;
    return (
        <li className="m-0">
            <div
                data-node={node.id}
                className={`grid grid-cols-[minmax(0,1fr)_auto] gap-x-3 items-baseline px-2 py-0.5 rounded-md ${
                    hit === node.id ? 'bg-amber-500/15 ring-1 ring-amber-500/40' : 'hover:bg-zinc-100/70 dark:hover:bg-zinc-800/50'
                }`}
                style={{ paddingLeft: `${8 + depth * 14}px` }}
            >
                <div className="flex items-baseline gap-1.5 min-w-0">
                    {expandable ? (
                        <button
                            type="button"
                            onClick={() => toggle(node.id)}
                            aria-expanded={isOpen}
                            aria-label={isOpen ? `Close ${node.label}` : `Open ${node.label}`}
                            className="self-center shrink-0 inline-flex items-center justify-center w-4 h-4 p-0 border-0 bg-transparent text-zinc-400 dark:text-zinc-500 hover:text-amber-600 cursor-pointer"
                        >
                            <Chevron open={isOpen} />
                        </button>
                    ) : (
                        <span className="shrink-0 w-4" />
                    )}
                    <span className="min-w-0">
                        <span className={`text-xs ${node.notRead ? 'text-zinc-400 dark:text-zinc-500 italic' : 'text-zinc-800 dark:text-zinc-200'} ${node.set ? 'font-mono text-[11px]' : 'font-medium'}`}>
                            {node.label}
                        </span>
                        {node.detail && <span className="text-[11px] text-zinc-500 dark:text-zinc-400"> · {node.detail}</span>}
                    </span>
                </div>
                <span className="text-right text-[10px] font-mono text-zinc-400 dark:text-zinc-500 whitespace-nowrap">
                    {node.offset != null && <span title={`byte ${node.offset}`}>@ {node.offset.toLocaleString('en-US')}</span>}
                    {node.length != null && <span className="hidden sm:inline"> · {humanSize(node.length)}</span>}
                </span>
            </div>
            {isOpen && expandable && (
                <>
                    {node.fields && node.fields.length > 0 && (
                        <dl className="m-0 py-0.5 grid grid-cols-[minmax(0,auto)_minmax(0,1fr)] gap-x-3 text-[11px]" style={{ paddingLeft: `${30 + depth * 14}px` }}>
                            {node.fields.map((f, i) => (
                                <div key={i} className="contents">
                                    <dt className="text-zinc-500 dark:text-zinc-400">{f.name}</dt>
                                    <dd className="m-0 font-mono text-zinc-700 dark:text-zinc-300 break-words" title={f.label ?? undefined}>
                                        {f.value}
                                    </dd>
                                </div>
                            ))}
                        </dl>
                    )}
                    {node.children.length > 0 && (
                        <ul className="m-0 p-0 list-none">
                            {node.children.map((c) => (
                                <Row key={c.id} node={c} depth={depth + 1} open={open} hit={hit} toggle={toggle} />
                            ))}
                        </ul>
                    )}
                </>
            )}
        </li>
    );
}

/** `focusOffset` (with `seq` counting repeat clicks) opens and marks the row that holds that byte. */
export default function MxfOutlineView({
    outline,
    focusOffset,
    seq,
    scroller,
}: {
    outline: MxfOutline;
    focusOffset: number | null;
    seq: number;
    scroller: React.RefObject<HTMLDivElement | null>;
}) {
    const rows = useMemo(() => outlineTree(outline), [outline]);
    const [open, setOpen] = useState<Set<string>>(() => initiallyOpen(rows));
    const [hit, setHit] = useState<string | null>(null);
    const listRef = useRef<HTMLUListElement>(null);

    useEffect(() => {
        setOpen(initiallyOpen(rows));
        setHit(null);
    }, [rows]);

    useEffect(() => {
        if (focusOffset == null) {
            setHit(null);
            return;
        }
        const path = pathToOffset(rows, focusOffset);
        if (path.length === 0) {
            setHit(null);
            return;
        }
        setOpen((prev) => new Set([...prev, ...path.slice(0, -1)]));
        setHit(path[path.length - 1]);
    }, [rows, focusOffset, seq]);

    // Bring the marked row into view once it is rendered.
    useEffect(() => {
        if (!hit) return;
        const el = listRef.current?.querySelector(`[data-node="${CSS.escape(hit)}"]`) as HTMLElement | null;
        const box = scroller.current;
        if (el && box) {
            const by = el.getBoundingClientRect().top - box.getBoundingClientRect().top;
            box.scrollTop = Math.max(0, box.scrollTop + by - box.clientHeight / 3);
            el.scrollIntoView({ behavior: 'smooth', block: 'center' });
        }
    }, [hit, open, scroller]);

    const toggle = (id: string) =>
        setOpen((prev) => {
            const next = new Set(prev);
            if (next.has(id)) next.delete(id);
            else next.add(id);
            return next;
        });

    return (
        <div className="px-1.5 py-2">
            <ul ref={listRef} className="m-0 p-0 list-none relative">
                {rows.map((r) => (
                    <Row key={r.id} node={r} depth={0} open={open} hit={hit} toggle={toggle} />
                ))}
            </ul>
        </div>
    );
}
