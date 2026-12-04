import { useEffect, useMemo, useRef, useState } from 'react';
import { highlightXml } from './highlight';
import MxfOutlineView from './MxfOutlineView';
import { humanSize, KIND_LABEL, outlineText, outlineTree, type MxfOutline } from './mxfOutline';

// Rendered as a section inside IMFPackageViewer, so it uses the viewer's
// Tailwind vocabulary (zinc palette, `dark:` = html.rp-dark, rounded-xl
// cards, amber section icons, the same badge colours).

/** An XML document (`text`), or an MXF file (`size`, and its outline when the checks read it). */
export interface BrowserFile {
    name: string;
    /** The path in the package, when files of the same name may sit in different folders (MXF files). */
    path?: string;
    text?: string;
    /** Shown as plain text, not highlighted as XML (a README.md). */
    plain?: boolean;
    size?: number;
    outline?: MxfOutline | null;
}

type Kind = 'VOLINDEX' | 'ASSETMAP' | 'PKL' | 'CPL' | 'OPL' | 'XML' | 'TEXT' | 'MXF';

function kindOf(name: string): Kind {
    const u = name.toUpperCase();
    if (u.endsWith('.MXF')) return 'MXF';
    if (u.endsWith('.MD') || u.endsWith('.TXT')) return 'TEXT';
    if (u === 'VOLINDEX.XML') return 'VOLINDEX';
    if (u === 'ASSETMAP.XML') return 'ASSETMAP';
    if (u.startsWith('PKL_')) return 'PKL';
    if (u.startsWith('OPL_')) return 'OPL';
    if (u.startsWith('CPL_')) return 'CPL';
    return 'XML';
}

// Package order: how a receiver walks an IMP (volume → asset map →
// packing list → compositions → output profiles).
const ORDER: Kind[] = ['VOLINDEX', 'ASSETMAP', 'PKL', 'CPL', 'OPL', 'XML', 'MXF', 'TEXT'];

// Same colour vocabulary as the viewer's Badge variants.
const KIND_CLASS: Record<Kind, string> = {
    VOLINDEX: 'bg-zinc-100 dark:bg-zinc-800 text-zinc-500 dark:text-zinc-400',
    ASSETMAP: 'bg-zinc-100 dark:bg-zinc-800 text-zinc-500 dark:text-zinc-400',
    PKL: 'bg-blue-500/10 text-blue-500 border border-blue-500/20',
    CPL: 'bg-yellow-500/10 text-yellow-600 border border-yellow-500/20',
    OPL: 'bg-purple-500/10 text-purple-500 border border-purple-500/20',
    XML: 'bg-zinc-100 dark:bg-zinc-800 text-zinc-500 dark:text-zinc-400',
    TEXT: 'bg-zinc-100 dark:bg-zinc-800 text-zinc-500 dark:text-zinc-400',
    MXF: 'bg-transparent text-zinc-600 dark:text-zinc-400 border border-zinc-200 dark:border-zinc-700',
};

// An MXF file's badge says what it carries, in the colours the viewer
// gives the sequences of that kind.
const ESSENCE_CLASS: Record<string, string> = {
    picture: 'bg-blue-500/10 text-blue-500 border border-blue-500/20',
    sound: 'bg-purple-500/10 text-purple-500 border border-purple-500/20',
    sadm: 'bg-purple-500/10 text-purple-500 border border-purple-500/20',
    adm: 'bg-purple-500/10 text-purple-500 border border-purple-500/20',
    iab: 'bg-pink-500/10 text-pink-500 border border-pink-500/20',
    timed_text: 'bg-green-500/10 text-green-500 border border-green-500/20',
};

function badge(f: BrowserFile): { label: string; className: string } {
    const kind = kindOf(f.name);
    const essence = f.outline?.essenceKind;
    if (kind === 'MXF' && essence) return { label: KIND_LABEL[essence] ?? 'MXF', className: ESSENCE_CLASS[essence] ?? KIND_CLASS.MXF };
    return { label: kind, className: KIND_CLASS[kind] };
}

/** What identifies a file in the list: its path when it has one, else its name. */
const keyOf = (f: BrowserFile) => f.path ?? f.name;

const sizeOf = (f: BrowserFile) => (f.text != null ? new Blob([f.text]).size : (f.size ?? 0));

const FileCodeIcon = () => (
    <svg width={14} height={14} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" strokeLinejoin="round">
        <path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z" />
        <path d="M14 2v4a2 2 0 0 0 2 2h4" />
        <path d="m10 13-2 2 2 2" />
        <path d="m14 17 2-2-2-2" />
    </svg>
);

/** A place to show: a file, optionally a 1-based line or (MXF) a byte offset; `seq` makes a repeat click count. */
export interface FileFocus {
    file: string;
    line: number | null;
    offset?: number | null;
    seq: number;
}

export default function PackageFileBrowser({ files, focus }: { files: BrowserFile[]; focus?: FileFocus | null }) {
    const sorted = useMemo(
        () =>
            [...files].sort(
                (a, b) =>
                    ORDER.indexOf(kindOf(a.name)) - ORDER.indexOf(kindOf(b.name)) ||
                    a.name.localeCompare(b.name) ||
                    keyOf(a).localeCompare(keyOf(b)),
            ),
        [files],
    );
    const [selected, setSelected] = useState<string | null>(null);
    const [html, setHtml] = useState<string | null>(null);
    const [error, setError] = useState<string | null>(null);
    const [copied, setCopied] = useState(false);

    // Default to the first CPL when the file set changes — it's the
    // most interesting document in a package.
    useEffect(() => {
        const first = sorted.find((f) => kindOf(f.name) === 'CPL') ?? sorted[0];
        setSelected((prev) => (prev && sorted.some((f) => keyOf(f) === prev) ? prev : first ? keyOf(first) : null));
    }, [sorted]);

    // A finding's "Where" link: open that file.
    useEffect(() => {
        if (!focus) return;
        // A finding names a file by its name: keep the file in view if it
        // is the one, else open the first of that name.
        setSelected((prev) => {
            const open = sorted.find((f) => keyOf(f) === prev);
            if (open?.name === focus.file) return prev;
            const hit = sorted.find((f) => f.name === focus.file);
            return hit ? keyOf(hit) : prev;
        });
    }, [focus, sorted]);

    const current = sorted.find((f) => keyOf(f) === selected) ?? null;
    const rootRef = useRef<HTMLDivElement>(null);
    const codeRef = useRef<HTMLDivElement>(null);

    // An MXF file in view for a finding: bring the browser into view (the
    // outline marks the row).
    useEffect(() => {
        if (focus && current?.name === focus.file && current.text == null && focus.offset == null) {
            rootRef.current?.scrollIntoView({ behavior: 'smooth', block: 'start' });
        }
    }, [focus, current]);

    // Once the focused file is shown, bring it into view and mark the line.
    useEffect(() => {
        if (!focus || !html || current?.name !== focus.file) return;
        const code = codeRef.current;
        if (!code) return;
        code.querySelectorAll('.pfb-hit').forEach((el) => el.classList.remove('pfb-hit'));
        const line = focus.line != null ? (code.querySelectorAll('.line')[focus.line - 1] as HTMLElement | undefined) : undefined;
        rootRef.current?.scrollIntoView({ behavior: 'smooth', block: 'start' });
        if (line) {
            line.classList.add('pfb-hit');
            code.scrollTop = Math.max(0, line.offsetTop - code.clientHeight / 3);
        } else {
            code.scrollTop = 0;
        }
    }, [focus, html, current]);

    useEffect(() => {
        if (!current || current.text == null || current.plain) return;
        let cancelled = false;
        setHtml(null);
        setError(null);
        highlightXml(current.text)
            .then((out) => !cancelled && setHtml(out))
            .catch((e) => !cancelled && setError(String(e)));
        return () => {
            cancelled = true;
        };
    }, [current]);

    if (sorted.length === 0) return null;

    const copyText = current?.text ?? (current?.outline ? outlineText(outlineTree(current.outline)) : null);
    const copy = () => {
        if (copyText == null) return;
        navigator.clipboard?.writeText(copyText).then(() => {
            setCopied(true);
            setTimeout(() => setCopied(false), 1200);
        });
    };

    return (
        <div className="pfb mt-6" ref={rootRef} style={{ scrollMarginTop: '80px' }}>
            <div className="flex items-center justify-between mb-2.5">
                <h2 className="text-sm font-semibold flex items-center gap-1.5">
                    <span className="text-amber-600"><FileCodeIcon /></span> Package Files{' '}
                    <span className="font-normal text-zinc-400 dark:text-zinc-500">({sorted.length})</span>
                </h2>
            </div>
            <div className="border border-zinc-200 dark:border-zinc-700 rounded-xl overflow-hidden bg-white dark:bg-zinc-900 grid grid-cols-1 md:grid-cols-[260px_minmax(0,1fr)]">
                <ul
                    className="m-0 p-1.5 list-none flex flex-col gap-0.5 border-b md:border-b-0 md:border-r border-zinc-200 dark:border-zinc-700 max-h-48 md:max-h-[520px] overflow-y-auto"
                    role="listbox"
                    aria-label="Package files"
                >
                    {sorted.map((f) => {
                        const b = badge(f);
                        const active = keyOf(f) === selected;
                        return (
                            <li key={keyOf(f)} className="m-0">
                                <button
                                    type="button"
                                    role="option"
                                    aria-selected={active}
                                    onClick={() => setSelected(keyOf(f))}
                                    title={keyOf(f)}
                                    className={`w-full grid grid-cols-[72px_minmax(0,1fr)_auto] items-center gap-2 px-2 py-1.5 rounded-md text-left text-xs transition-colors cursor-pointer ${
                                        active
                                            ? 'bg-zinc-100 dark:bg-zinc-800 text-zinc-900 dark:text-zinc-100'
                                            : 'text-zinc-600 dark:text-zinc-400 hover:bg-zinc-50 dark:hover:bg-zinc-800/50'
                                    }`}
                                >
                                    <span className={`inline-flex justify-center px-1.5 py-px rounded-md text-[10px] font-semibold tracking-wide ${b.className}`}>
                                        {b.label}
                                    </span>
                                    <span className="font-mono text-[11px] truncate">{f.name}</span>
                                    <span className="text-[10px] font-mono text-zinc-400 dark:text-zinc-500">{humanSize(sizeOf(f))}</span>
                                </button>
                            </li>
                        );
                    })}
                </ul>
                <div className="flex flex-col min-w-0">
                    {current && (
                        <div className="flex items-center justify-between gap-2 px-3 py-2 border-b border-zinc-200 dark:border-zinc-700">
                            <span className="text-[11px] font-mono text-zinc-400 dark:text-zinc-500 truncate">{current.name}</span>
                            <button
                                type="button"
                                onClick={copy}
                                disabled={copyText == null}
                                className="px-2.5 py-1 text-[11px] font-medium border border-zinc-200 dark:border-zinc-700 rounded-md bg-white dark:bg-zinc-900 text-zinc-400 dark:text-zinc-500 hover:bg-zinc-50 dark:hover:bg-zinc-800/50 hover:text-amber-600 cursor-pointer transition-colors"
                            >
                                {copied ? 'Copied' : 'Copy'}
                            </button>
                        </div>
                    )}
                    <div ref={codeRef} className="relative flex-1 overflow-auto max-h-[520px] bg-zinc-50/60 dark:bg-zinc-950/40">
                        {current && current.text == null ? (
                            current.outline ? (
                                <MxfOutlineView
                                    key={keyOf(current)}
                                    outline={current.outline}
                                    focusOffset={focus && focus.file === current.name ? (focus.offset ?? null) : null}
                                    seq={focus?.seq ?? 0}
                                    scroller={codeRef}
                                />
                            ) : (
                                <p className="m-0 px-4 py-3 text-xs text-zinc-500 dark:text-zinc-400">
                                    This file was not read: no Packing List lists it as an MXF file.
                                </p>
                            )
                        ) : current?.plain ? (
                            <pre className="m-0 px-4 py-3 text-xs leading-relaxed font-mono whitespace-pre-wrap break-words">{current.text}</pre>
                        ) : error ? (
                            <pre className="m-0 px-4 py-3 text-[11px] leading-relaxed font-mono">{current?.text}</pre>
                        ) : html ? (
                            // Shiki HTML-escapes every token of the source, so
                            // user-dropped XML can't inject markup here.
                            <div dangerouslySetInnerHTML={{ __html: html }} />
                        ) : (
                            <div className="px-4 py-3 text-xs text-zinc-400 dark:text-zinc-500">Highlighting…</div>
                        )}
                    </div>
                </div>
            </div>
        </div>
    );
}
