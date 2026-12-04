import { useState } from 'react';

// The playground's results: a plain verdict, the counts, the findings
// (errors first), and a plain-text report to copy and pass on.

// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Issue = any;

type SevKey = 'error' | 'warning' | 'info';
const sevKey = (s: string): SevKey => {
    const v = (s || '').toLowerCase();
    return v === 'critical' || v === 'error' ? 'error' : v === 'warning' ? 'warning' : 'info';
};
const SEV_ORDER: Record<SevKey, number> = { error: 0, warning: 1, info: 2 };
const SEV_STYLE: Record<SevKey, { text: string; item: string }> = {
    error: { text: 'text-red-600 dark:text-red-400', item: 'border-l-red-500 bg-red-50/60 dark:bg-red-950/20' },
    warning: { text: 'text-amber-600 dark:text-amber-400', item: 'border-l-amber-500 bg-amber-50/60 dark:bg-amber-950/20' },
    info: { text: 'text-sky-600 dark:text-sky-400', item: 'border-l-sky-400 bg-zinc-50 dark:bg-zinc-800/40' },
};
const SEV_LABEL: Record<SevKey, string> = { error: 'Error', warning: 'Warning', info: 'Info' };

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

export function summarize(issues: Issue[]) {
    const counts: Record<SevKey, number> = { error: 0, warning: 0, info: 0 };
    for (const i of issues) counts[sevKey(i.severity)]++;
    const sorted = [...issues].sort((a, b) => SEV_ORDER[sevKey(a.severity)] - SEV_ORDER[sevKey(b.severity)]);
    const verdict =
        counts.error > 0
            ? `${plural(counts.error, 'problem', 'problems')} found that ${counts.error === 1 ? 'needs' : 'need'} fixing`
            : 'No problems found in the XML files';
    const parts = [
        plural(counts.error, 'error', 'errors'),
        plural(counts.warning, 'warning', 'warnings'),
        ...(counts.info ? [`${counts.info} info`] : []),
    ];
    return { counts, sorted, verdict, countsLabel: parts.join(' · ') };
}

/**
 * Where a finding is, as the CLI prints it: the file with its line and
 * column (`CPL_x.xml:41:7`) or byte offset, then the element path, or else
 * the place in the composition (`Segment 2 › Sequence 1a2b3c4d`).
 */
export function whereOf(loc: Issue): { file: string | null; line: number | null; offset: number | null; label: string | null; place: string | null } | null {
    if (!loc) return null;
    const cplId = loc.cplId ?? null;
    const fileName: string | null = loc.file ?? loc.cplFilename ?? null;
    let label: string | null = fileName ?? (cplId ? `CPL ${cplId}` : null);
    if (label) {
        if (loc.line != null) label += `:${loc.line}${loc.column != null ? `:${loc.column}` : ''}`;
        else if (loc.offset != null) label += ` @ byte ${loc.offset}`;
    }
    let place: string | null = loc.path ?? null;
    if (!place) {
        const parts: string[] = [];
        const seg = loc.segment ?? null;
        if (seg != null) parts.push(`Segment ${Number(seg) + 1}`);
        const seq = loc.sequenceId ?? null;
        if (seq) parts.push(`Sequence ${String(seq).replace(/^urn:uuid:/, '').substring(0, 8)}`);
        const res = loc.resourceId ?? null;
        if (res != null) parts.push(/^\d+$/.test(String(res)) ? `Resource ${Number(res) + 1}` : `Resource ${res}`);
        if (parts.length) place = parts.join(' › ');
    }
    if (!label && !place) return null;
    const base = fileName ? String(fileName).split(/[\\/]/).pop() ?? null : null;
    return { file: base, line: loc.line ?? null, offset: loc.line == null ? (loc.offset ?? null) : null, label, place };
}

/** What a check from XML alone covers, for the copied report. */
export const XML_ONLY_SCOPE = 'Only the XML files were checked (MXF files and hashes were not).';

/** The report as plain text, for an email or a ticket to the package maker. */
export function reportText(title: string, issues: Issue[], scope: string = XML_ONLY_SCOPE): string {
    const s = summarize(issues);
    const out = [
        `imferno check: ${title}`,
        scope,
        '',
        `${s.verdict}. ${s.countsLabel}.`,
    ];
    s.sorted.forEach((issue, n) => {
        const where = whereOf(issue.location);
        out.push('', `${n + 1}. ${SEV_LABEL[sevKey(issue.severity)]}: ${issue.message}`);
        if (where) out.push(`   Where: ${[where.label, where.place].filter(Boolean).join(' · ')}`);
        if (issue.suggestion) out.push(`   Fix: ${issue.suggestion}`);
        if (issue.code) out.push(`   Rule: ${issue.code}`);
    });
    return out.join('\n') + '\n';
}

function FindingItem({ issue, canOpen, onOpen }: { issue: Issue; canOpen: (file: string) => boolean; onOpen: (file: string, line: number | null, offset: number | null) => void }) {
    const sev = sevKey(issue.severity);
    const st = SEV_STYLE[sev];
    const where = whereOf(issue.location);
    const hasTech = Boolean(issue.detail || issue.code);
    return (
        <li className={`m-0 border-l-2 rounded-r-md px-3 py-2 text-xs leading-relaxed ${st.item}`}>
            <div className="flex items-start gap-2">
                <span className={`flex-shrink-0 font-semibold uppercase tracking-wide text-[10px] mt-[2px] ${st.text}`}>{SEV_LABEL[sev]}</span>
                <span className="text-zinc-800 dark:text-zinc-100 break-words min-w-0">{issue.message}</span>
            </div>
            {where && (
                <div className="mt-1 text-[11px] text-zinc-500 dark:text-zinc-400 break-all">
                    <span className="font-semibold">Where</span>{' '}
                    {where.label &&
                        (where.file && canOpen(where.file) ? (
                            <button
                                type="button"
                                onClick={() => onOpen(where.file!, where.line, where.offset)}
                                title="Show this place in the file"
                                className="font-mono text-amber-700 dark:text-amber-500 underline underline-offset-2 cursor-pointer bg-transparent border-0 p-0 break-all text-left"
                            >
                                {where.label}
                            </button>
                        ) : (
                            <span className="font-mono text-zinc-700 dark:text-zinc-200">{where.label}</span>
                        ))}
                    {where.label && where.place && ' · '}
                    {where.place && <span className="font-mono">{where.place}</span>}
                </div>
            )}
            {issue.suggestion && <div className="mt-1 text-zinc-600 dark:text-zinc-300">{'→'} {issue.suggestion}</div>}
            {hasTech && (
                <details className="mt-1">
                    <summary className="cursor-pointer select-none text-[11px] text-zinc-400 dark:text-zinc-500 hover:text-zinc-600 dark:hover:text-zinc-300">
                        Rule and details
                    </summary>
                    <div className="mt-1 space-y-0.5 text-[11px] text-zinc-500 dark:text-zinc-400">
                        {issue.detail && <div className="break-words">{issue.detail}</div>}
                        <div className="font-mono break-all">{issue.code}</div>
                    </div>
                </details>
            )}
        </li>
    );
}

export default function Findings({
    title,
    scope,
    issues,
    canOpen,
    onOpen,
}: {
    /** What was checked, e.g. the sample's name; used in the copied report. */
    title: string;
    /** What the check covered, for the copied report. */
    scope?: string;
    issues: Issue[];
    canOpen: (file: string) => boolean;
    onOpen: (file: string, line: number | null, offset: number | null) => void;
}) {
    const [copied, setCopied] = useState<'ok' | 'failed' | null>(null);
    const s = summarize(issues);
    const bad = s.counts.error > 0;
    const copy = () => {
        const done = (r: 'ok' | 'failed') => {
            setCopied(r);
            setTimeout(() => setCopied(null), 1500);
        };
        if (!navigator.clipboard) return done('failed');
        navigator.clipboard.writeText(reportText(title, issues, scope)).then(() => done('ok'), () => done('failed'));
    };
    return (
        <div className="mb-5 px-4 py-4 rounded-xl border border-zinc-200 dark:border-zinc-700 bg-white dark:bg-zinc-900" aria-live="polite">
            <div className="flex items-start justify-between gap-3 flex-wrap">
                <div className="min-w-0">
                    <p className={`m-0 text-base font-semibold ${bad ? 'text-red-600 dark:text-red-400' : 'text-emerald-600 dark:text-emerald-400'}`}>
                        {s.verdict}
                    </p>
                    <p className="m-0 mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">{s.countsLabel}</p>
                </div>
                <button
                    type="button"
                    onClick={copy}
                    className="px-3 py-1.5 text-xs font-medium border border-zinc-200 dark:border-zinc-700 rounded-lg bg-white dark:bg-zinc-900 text-zinc-600 dark:text-zinc-300 hover:border-amber-600/60 hover:text-amber-600 cursor-pointer transition-colors"
                >
                    {copied === 'ok' ? 'Copied' : copied === 'failed' ? 'Could not copy' : 'Copy report'}
                </button>
            </div>
            {s.sorted.length > 0 && (
                <ul className="m-0 mt-3 p-0 list-none flex flex-col gap-1.5">
                    {s.sorted.map((issue, i) => (
                        <FindingItem key={i} issue={issue} canOpen={canOpen} onOpen={onOpen} />
                    ))}
                </ul>
            )}
        </div>
    );
}
