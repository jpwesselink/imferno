import { useState, useRef, useCallback, useEffect } from 'react';

// ─── configurable rules ───────────────────────────────────────────────────────

import { AdvancedRules, SeverityControl, rulesNamed, useCatalogue, type RuleSeverity } from './RuleSettings';

// Playground defaults: strict, except that a missing asset file is
// informational when only the XML is checked (loose XML files without an
// Asset Map, or a bundled sample). A package folder keeps the default
// severity (an Error, as the command line tool reports it); see
// `packageRules`.
const DEFAULT_RULES: Record<string, RuleSeverity> = {
    FileNotFound: 'info',
};

// The rules for a package folder checked with its files: a missing file is
// then an Error unless FileNotFound was set to something other than the
// XML-only default.
function packageRules(rules: Record<string, RuleSeverity>): Record<string, RuleSeverity> {
    if (rules.FileNotFound !== DEFAULT_RULES.FileNotFound) return rules;
    const { FileNotFound: _xmlOnly, ...rest } = rules;
    return rest;
}

// Rules surfaced above "Advanced", by stable name. Each one is listed per
// spec edition straight from the catalogue — never as a cross-edition wildcard.
const QUICK_RULES: Array<{ name: string; hint: string }> = [
    { name: 'FileNotFound', hint: 'Asset file not found (Info by default only when checking the XML alone)' },
    { name: 'SegmentDuration', hint: 'Unequal segment durations across tracks' },
];
import IMFPackageViewer from './IMFPackageViewer';
import RuleProfiles from './RuleProfiles';
import PackageFileBrowser, { type BrowserFile } from './PackageFileBrowser';
import ExamplePicker, { type BuiltExample } from './ExamplePicker';
import Findings from './Findings';
import { type FileFocus } from './PackageFileBrowser';
import { type MxfOutline } from './mxfOutline';
import { loadWasm } from './wasmLoader';
import { base } from './base';
import { filesFromDataTransfer, filesFromList, selectPackageFiles, type PickedFile, type Selection } from './collectFiles';
import { selectPackage, validatePackageInWorker, type FileProgress, type PackageRun, type PackageSelection } from './packageFiles';

// ─── sample packages (docs/content/public/samples/<id>/) ─────────────────────────────

// `specs`: the standards and editions each document of the sample declares
// (namespaces and ApplicationIdentification), checked against the files in
// docs/content/public/samples/<id>/.
const SAMPLES: Array<{ id: string; label: string; year: string; tags: string[]; specs: string[] }> = [
    {
        id: 'sol-levante', label: 'Sol Levante', year: '2020',
        tags: ['UHD', '24 fps', 'Dolby Vision', '2× JA audio'],
        specs: ['App #2E ST 2067-21:2016', 'CPL ST 2067-3:2013', 'PKL ST 2067-2:2016', 'Asset Map ST 429-9', 'OPL ST 2067-100:2014'],
    },
    {
        id: 'meridian', label: 'Meridian', year: '2016',
        tags: ['UHD', '59.94 fps', '5.1 audio', 'Timed text'],
        specs: ['App #2E ST 2067-21:2016', 'CPL ST 2067-3:2013', 'PKL ST 429-8:2007', 'Asset Map ST 429-9', 'OPL ST 2067-100:2014', 'Macros ST 2067-101/-102/-103:2014'],
    },
];

interface SampleIndex {
    id: string;
    title: string;
    description: string;
    attribution: string;
    attributionUrl: string;
    files: string[];
}

// ─── global WASM handle ───────────────────────────────────────────────────────

declare global {
    interface Window {
        // eslint-disable-next-line @typescript-eslint/no-explicit-any
        __imfWasm?: any;
        __imfWasmError?: string;
    }
}

// eslint-disable-next-line @typescript-eslint/no-explicit-any
function getWasmModule(): any | null {
    return typeof window !== 'undefined' ? window.__imfWasm ?? null : null;
}

// ─── types ────────────────────────────────────────────────────────────────────

type FileKind = 'volindex' | 'assetmap' | 'cpl' | 'pkl' | 'opl';

interface UploadedFile {
    uid: string;
    name: string;
    size: number;
    kind: FileKind | 'unknown';
}

// ─── helpers ──────────────────────────────────────────────────────────────────

const MAX_BYTES = 2 * 1024 * 1024; // 2 MiB
// The largest MXF file whose essence the browser scans item by item (the
// validator's ESSENCE_SCAN_MAX_LEN).
const ESSENCE_SCAN_MAX = 64 * 1024 * 1024;

function formatBytes(n: number): string {
    if (n < 1024) return `${n} B`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KiB`;
    if (n < 1024 * 1024 * 1024) return `${(n / 1024 / 1024).toFixed(1)} MiB`;
    return `${(n / 1024 / 1024 / 1024).toFixed(2)} GiB`;
}

/**
 * The validator with the MXF checks, for the worker. The page itself loads
 * the smaller XML-only build (`wasm/`), so checking XML alone does not
 * download the MXF code.
 */
function validatorUrls() {
    const dir = new URL(`${base}wasm-mxf/`, window.location.href).href;
    return { moduleUrl: `${dir}imferno_wasm.js`, wasmUrl: `${dir}imferno_wasm_bg.wasm` };
}

// ─── progress of a package run: bytes read per file ─────────────────────────

function RunProgress({ progress, hashing, onCancel }: { progress: FileProgress[]; hashing: boolean; onCancel: () => void }) {
    return (
        <div className="mb-3 p-3 rounded-lg border border-zinc-200 dark:border-zinc-700 bg-white dark:bg-zinc-900" role="status">
            <div className="flex items-center gap-3 mb-2">
                <span className="flex-1 text-xs text-zinc-700 dark:text-zinc-300">
                    {hashing ? 'Checking the package and hashing its files…' : 'Checking the package…'}
                </span>
                <button type="button" onClick={onCancel} className={secondaryButton}>Cancel</button>
            </div>
            {progress.map((p) => (
                <div key={p.path} className="mb-1">
                    <div className="flex gap-2 text-[11px] text-zinc-500 dark:text-zinc-400">
                        <span className="flex-1 min-w-0 truncate">{p.path}</span>
                        <span>{formatBytes(p.read)} of {formatBytes(p.size)}</span>
                    </div>
                    <div className="h-1 rounded bg-zinc-100 dark:bg-zinc-800 overflow-hidden">
                        <div className="h-1 bg-amber-600" style={{ width: `${p.size ? Math.min(100, (100 * p.read) / p.size) : 100}%` }} />
                    </div>
                </div>
            ))}
        </div>
    );
}

function detectKind(name: string): FileKind | 'unknown' {
    const u = name.toUpperCase();
    if (u === 'VOLINDEX.XML') return 'volindex';
    if (u === 'ASSETMAP.XML') return 'assetmap';
    if (u.startsWith('PKL_') && u.endsWith('.XML')) return 'pkl';
    if (u.startsWith('OPL_') && u.endsWith('.XML')) return 'opl';
    if (u.endsWith('.XML')) return 'cpl';
    return 'unknown';
}

function makeUid() {
    return Math.random().toString(36).slice(2);
}

// ─── map validatePackage() result → IMFPackageViewer data ────────────────────
//
// validatePackage() returns { package: Imferno, validation: ValidationReport }, with
// camelCase field names throughout (see types.d.ts in @imferno/wasm).

// eslint-disable-next-line @typescript-eslint/no-explicit-any
function langFromDescriptor(ed: any): string | null {
    const sfLang = ed?.wavePCMDescriptor?.subDescriptors?.soundfieldGroupLabelSubDescriptor?.rfc5646SpokenLanguage;
    if (sfLang) return String(sfLang);
    const ttLangs = ed?.dcTimedTextDescriptor?.rfc5646LanguageTagList;
    if (Array.isArray(ttLangs) && ttLangs.length > 0) return String(ttLangs[0]);
    const iabLang = ed?.iabEssenceDescriptor?.subDescriptors?.iabSoundfieldLabelSubDescriptor?.rfc5646SpokenLanguage;
    if (iabLang) return String(iabLang);
    return null;
}

// eslint-disable-next-line @typescript-eslint/no-explicit-any
function channelsFromDescriptor(ed: any): number | null {
    const ch = ed?.wavePCMDescriptor?.channelCount ?? ed?.iabEssenceDescriptor?.channelCount;
    return ch != null ? Number(ch) : null;
}

// The MCATagSymbol as written in the descriptor. The JSON carries the Rust
// variant name ("Sg51") for a known symbol and { Other: "..." } otherwise.
const MCA_TAG_SYMBOLS: Record<string, string> = {
    Sg51: 'sg51', Sg71: 'sg71', SgSds: 'sgSDS', Sg61: 'sg61', SgM: 'sgM',
    SgSt: 'sgST', SgDm: 'sgDM', SgDns: 'sgDNS', Sg30: 'sg30', Sg40: 'sg40',
    Sg50: 'sg50', Sg60: 'sg60', Sg70: 'sg70', SgLtRt: 'sgLtRt', Sg51Ex: 'sg51EX',
    SgHa: 'sgHA', SgVa: 'sgVA', Iab: 'IAB',
};

// eslint-disable-next-line @typescript-eslint/no-explicit-any
function mcaTagSymbol(sym: any): string | null {
    if (typeof sym === 'string') return MCA_TAG_SYMBOLS[sym] ?? sym;
    if (sym && typeof sym.Other === 'string') return sym.Other;
    return null;
}

// eslint-disable-next-line @typescript-eslint/no-explicit-any
function soundfieldFromDescriptor(ed: any): string | null {
    const sf = ed?.wavePCMDescriptor?.subDescriptors?.soundfieldGroupLabelSubDescriptor;
    const label = mcaTagSymbol(sf?.mcaTagSymbol) ?? sf?.mcaTagName;
    if (label) return String(label);
    if (ed?.iabEssenceDescriptor) return 'IAB';
    return null;
}

// eslint-disable-next-line @typescript-eslint/no-explicit-any
function mapValidateResult(result: any): any {
    const pkg = result.package;
    const v = result.validation;

    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const flatIssues: any[] = [
        ...(v.critical ?? []),
        ...(v.errors ?? []),
        ...(v.warnings ?? []),
        ...(v.info ?? []),
    ];

    const valid = !(v.critical?.length > 0) && !(v.errors?.length > 0);

    // Build descriptor map per CPL: id → EssenceDescriptor
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    function descriptorMap(cpl: any): Record<string, any> {
        const m: Record<string, any> = {}; // eslint-disable-line @typescript-eslint/no-explicit-any
        for (const ed of cpl.essenceDescriptorList?.essenceDescriptors ?? []) {
            if (ed.id) m[ed.id] = ed;
        }
        return m;
    }

    const cplEntries = Object.entries(pkg?.compositionPlaylists ?? {});

    return {
        package: {
            assetMapId: pkg?.assetMap?.id ?? '',
            volumeIndex: pkg?.volumeIndex?.index ?? 1,
            assetCount: pkg?.assetMap?.assetList?.assets?.length ?? 0,
            cplCount: cplEntries.length,
            pklCount: Object.keys(pkg?.packingLists ?? {}).length,
        },
        // eslint-disable-next-line @typescript-eslint/no-explicit-any
        cpls: cplEntries.map(([, cpl]: [string, any]) => {
            const er = cpl.editRate;
            const editRate = er ? `${er.numerator} ${er.denominator}` : null;
            const descs = descriptorMap(cpl);
            const rawTitle = cpl.contentTitle;
            const title = typeof rawTitle === 'string' ? rawTitle : rawTitle?.['$text'] ?? rawTitle?.text ?? '';
            const segments = cpl.segmentList?.segments ?? [];
            if (!Array.isArray(segments)) return null; // skip malformed CPLs
            const contentKind = typeof cpl.contentKind === 'string' ? cpl.contentKind : cpl.contentKind?.value ?? null;

            // Flatten sequences across segments, merge by trackId
            // Sequence type keys → IMFPackageViewer type names
            const seqTypeKeys: [string, string][] = [
                ['mainImageSequences', 'MainImageSequence'],
                ['mainAudioSequences', 'MainAudioSequence'],
                ['subtitlesSequences', 'SubtitlesSequence'],
                ['hearingImpairedCaptionsSequences', 'HearingImpairedCaptionsSequence'],
                ['visuallyImpairedTextSequences', 'VisuallyImpairedTextSequence'],
                ['commentarySequences', 'CommentarySequence'],
                ['karaokeSequences', 'KaraokeSequence'],
                ['forcedNarrativeSequences', 'ForcedNarrativeSequence'],
                ['iabSequences', 'IABSequence'],
                ['isxdSequences', 'ISXDSequence'],
            ];

            // eslint-disable-next-line @typescript-eslint/no-explicit-any
            const sequences: any[] = [];
            // eslint-disable-next-line @typescript-eslint/no-explicit-any
            for (const seg of segments) {
                const sl = seg.sequenceList ?? {};
                for (const [key, typeName] of seqTypeKeys) {
                    const arr = sl[key];
                    if (!Array.isArray(arr)) continue;
                    // eslint-disable-next-line @typescript-eslint/no-explicit-any
                    for (const seq of arr) {
                        const trackId = seq.trackId ?? '';
                        const resources = (seq.resourceList?.resources ?? []).map((r: any) => ({ // eslint-disable-line @typescript-eslint/no-explicit-any
                            id: r.id ?? '',
                            intrinsicDuration: r.intrinsicDuration ?? 0,
                            sourceDuration: r.sourceDuration ?? r.intrinsicDuration ?? 0,
                            sourceEncoding: r.sourceEncoding ?? null,
                            trackFileId: r.trackFileId ?? null,
                            editRate: r.editRate ? `${r.editRate.numerator} ${r.editRate.denominator}` : editRate,
                            entryPoint: r.entryPoint ?? null,
                        }));
                        const existing = sequences.find((s: any) => s.trackId === trackId); // eslint-disable-line @typescript-eslint/no-explicit-any
                        if (existing) {
                            existing.sequenceResources.push(...resources);
                        } else {
                            const seUuid = (seq.resourceList?.resources ?? [])[0]?.sourceEncoding;
                            const ed = seUuid ? descs[seUuid] : null;
                            sequences.push({
                                type: typeName,
                                id: seq.id ?? '',
                                trackId,
                                language: ed ? langFromDescriptor(ed) : null,
                                channelCount: ed ? channelsFromDescriptor(ed) : null,
                                soundfield: ed ? soundfieldFromDescriptor(ed) : null,
                                segmentId: null,
                                sequenceNumber: sequences.length,
                                sequenceResources: resources,
                            });
                        }
                    }
                }
            }

            // Markers
            // eslint-disable-next-line @typescript-eslint/no-explicit-any
            const markers: any[] = [];
            for (const seg of segments) {
                for (const ms of seg.sequenceList?.markerSequences ?? []) {
                    for (const r of ms.resourceList?.resources ?? []) {
                        for (const m of r.markers ?? []) {
                            markers.push({
                                label: typeof m.label === 'string' ? m.label : m.label?.value ?? '',
                                offset: m.offset ?? null,
                                scope: m.label?.scope ?? null,
                            });
                        }
                    }
                }
            }

            return {
                id: cpl.id ?? '',
                title,
                applicationProfile: cpl.extensionProperties?.applicationIdentification ?? null,
                segmentCount: segments.length,
                timecodeStart: cpl.compositionTimecode?.timecodeStartAddress ?? null,
                isSupplemental: false,
                markers,
                sourceAsset: {
                    contentKind,
                    contentTitle: title,
                    territory: null,
                    editRate,
                    frameRate: editRate ? (() => {
                        const parts = editRate.split(/\s+/);
                        if (parts.length === 2) {
                            const fps = parseInt(parts[0]) / parseInt(parts[1]);
                            return fps ? Math.round(fps * 100) / 100 : null;
                        }
                        return null;
                    })() : null,
                    duration: null,
                    audioLanguages: [...new Set(sequences.filter(s => s.type === 'MainAudioSequence' && s.language).map(s => s.language))],
                    subtitleLanguages: [...new Set(sequences.filter(s => s.type === 'SubtitlesSequence' && s.language).map(s => s.language))],
                    forcedNarrativeLanguages: [...new Set(sequences.filter(s => s.type === 'ForcedNarrativeSequence' && s.language).map(s => s.language))],
                    audioType: null,
                    videoQuality: null,
                    videoDynamicRange: null,
                    tracks: { VIDEO: [], AUDIO: [], SUBTITLES: [], CAPTIONS: [], FORCED_NARRATIVE: [] },
                    sequences,
                },
            };
        }),
        validation: {
            valid,
            // eslint-disable-next-line @typescript-eslint/no-explicit-any
            issues: flatIssues.map((issue: any) => ({
                severity: String(issue.severity ?? ''),
                category: String(issue.category ?? ''),
                code: String(issue.code ?? ''),
                message: String(issue.message ?? ''),
                suggestion: issue.suggestion ?? null,
                detail: issue.detail ?? null,
                cplId: issue.location?.cplId ?? undefined,
                location: issue.location ?? null,
            })),
        },
    };
}

// ─── what was picked: a one-line summary ─────────────────────────────────────

type RootKind = 'cpl' | 'pkl' | 'assetmap' | 'volindex' | 'opl' | 'other';

/** The kind of IMF document, from its root element. */
function rootKind(text: string): RootKind {
    const head = text.slice(0, 8000).replace(/<\?[\s\S]*?\?>|<!--[\s\S]*?-->|<![^>]*>/g, '');
    const m = head.match(/<(?:[A-Za-z_][\w.-]*:)?([A-Za-z_][\w.-]*)/);
    switch (m?.[1]) {
        case 'CompositionPlaylist': return 'cpl';
        case 'PackingList': return 'pkl';
        case 'AssetMap': return 'assetmap';
        case 'VolumeIndex': return 'volindex';
        case 'OutputProfileList': return 'opl';
        default: return 'other';
    }
}

function selectionSummary(xmlMap: Record<string, string>): { text: string; missing: boolean } {
    const kinds = Object.values(xmlMap).map(rootKind);
    const count = (k: RootKind) => kinds.filter((x) => x === k).length;
    const n = kinds.length;
    const cpl = count('cpl');
    const pkl = count('pkl');
    const hasMap = count('assetmap') > 0;
    const parts = [
        `${n} XML file${n === 1 ? '' : 's'}`,
        `${cpl} CPL${cpl === 1 ? '' : 's'}`,
        `${pkl} Packing List${pkl === 1 ? '' : 's'}`,
        hasMap ? 'ASSETMAP.xml found' : 'no ASSETMAP.xml',
    ];
    return { text: parts.join(' · '), missing: !hasMap || pkl === 0 || cpl === 0 };
}

// ─── notice: files a drop or pick did not read ───────────────────────────────

function LeftOutNotice({ skipped, tooLarge, duplicates, empty }: Omit<Selection, 'xml'> & { empty: boolean }) {
    const lines: string[] = [];
    if (empty) lines.push('No XML files found. Choose the package folder, or its ASSETMAP.xml with the Packing List and CPL files.');
    if (skipped > 0) {
        lines.push(`Skipped ${skipped} MXF or other non-XML file${skipped === 1 ? '' : 's'}: without the package's ASSETMAP.xml only the XML files are checked.`);
    }
    if (tooLarge.length > 0) {
        lines.push(`Not read, over 2 MiB: ${tooLarge.map((p) => p.path).join(', ')}.`);
    }
    if (duplicates.length > 0) {
        // The validator finds files by name, so only one of each can be used.
        const shown = duplicates.slice(0, 3).map((d) => `${d.name}: used ${d.kept}, ignored ${d.ignored.join(', ')}`);
        const more = duplicates.length > 3 ? ` (and ${duplicates.length - 3} more)` : '';
        lines.push(`Same file name in more than one folder. ${shown.join('; ')}${more}.`);
    }
    if (lines.length === 0) return null;
    return (
        <div className="mb-1 text-xs text-zinc-500 dark:text-zinc-400 break-words">
            {lines.map((l) => <p key={l} className="m-0">{l}</p>)}
        </div>
    );
}

// ─── main component ───────────────────────────────────────────────────────────

const card = 'min-w-0 p-4 rounded-xl border border-zinc-200 dark:border-zinc-700 bg-white dark:bg-zinc-900';
const cardTitle = 'm-0 mb-1 text-base font-semibold text-zinc-900 dark:text-zinc-100';
const secondaryButton =
    'px-3 py-2 text-xs font-medium rounded-lg border border-zinc-300 dark:border-zinc-600 bg-white dark:bg-zinc-900 text-zinc-700 dark:text-zinc-200 hover:border-amber-600/60 hover:text-amber-600 cursor-pointer disabled:cursor-default disabled:opacity-50 transition-colors';

export default function ImfPlayground() {
    const [files, setFiles] = useState<UploadedFile[]>([]);
    const [wasmReady, setWasmReady] = useState(false);
    const [wasmError, setWasmError] = useState<string | null>(null);
    const [dragging, setDragging] = useState(false);
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const [packageData, setPackageData] = useState<any | null>(null);
    const [parseError, setParseError] = useState<string | null>(null);
    // What a drop or pick left out: non-XML, oversized and duplicate names.
    const [leftOut, setLeftOut] = useState<Omit<Selection, 'xml'> & { empty: boolean } | null>(null);
    const [summary, setSummary] = useState<{ text: string; missing: boolean } | null>(null);
    const [sourceName, setSourceName] = useState('your package');
    const [rulesConfig, setRulesConfig] = useState<Record<string, RuleSeverity>>(DEFAULT_RULES);
    const { sections: catalogue, error: catalogueError } = useCatalogue();
    const [showAdvanced, setShowAdvanced] = useState(false);
    const setRule = useCallback((code: string, severity: RuleSeverity | null) => {
        setRulesConfig(prev => {
            const next = { ...prev };
            if (severity === null) delete next[code];
            else next[code] = severity;
            return next;
        });
    }, []);
    const rulesPristine =
        Object.keys(rulesConfig).length === Object.keys(DEFAULT_RULES).length &&
        Object.entries(DEFAULT_RULES).every(([k, v]) => rulesConfig[k] === v);
    const rulesConfigRef = useRef<Record<string, RuleSeverity>>({});
    rulesConfigRef.current = rulesConfig;
    const [showRules, setShowRules] = useState(false);
    const xmlMapRef = useRef<Record<string, string>>({});
    const [browserFiles, setBrowserFiles] = useState<BrowserFile[]>([]);
    const [focus, setFocus] = useState<FileFocus | null>(null);
    const [sample, setSample] = useState<SampleIndex | null>(null);
    const [loadingSample, setLoadingSample] = useState<string | null>(null);
    const [example, setExample] = useState<BuiltExample | null>(null);
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const [rawResult, setRawResult] = useState<any | null>(null);
    const inputRef = useRef<HTMLInputElement>(null);
    const folderInputRef = useRef<HTMLInputElement>(null);
    // A package with its MXF files: checked in a worker, reading parts of each file.
    // An example is small, so its hashes are always verified.
    const packageRef = useRef<{ selection: PackageSelection; xml: Record<string, string>; alwaysHash: boolean } | null>(null);
    const runRef = useRef<PackageRun | null>(null);
    const [verifyHashes, setVerifyHashes] = useState(false);
    const verifyHashesRef = useRef(false);
    verifyHashesRef.current = verifyHashes;
    const [progress, setProgress] = useState<FileProgress[] | null>(null);
    const [readSummary, setReadSummary] = useState<string | null>(null);

    // Follow the WASM module loaded by wasmLoader (started by the homepage).
    useEffect(() => {
        function check() {
            if (window.__imfWasm) {
                setWasmReady(true);
                setWasmError(null);
            } else if (window.__imfWasmError) {
                setWasmError(window.__imfWasmError);
            }
        }
        check();
        window.addEventListener('imf-wasm-ready', check);
        return () => window.removeEventListener('imf-wasm-ready', check);
    }, []);

    const retryWasm = useCallback(() => {
        setWasmError(null);
        loadWasm();
    }, []);

    // Check a package with its MXF files in a worker; a new run replaces a
    // running one.
    const runPackage = useCallback(async () => {
        const pkg = packageRef.current;
        if (!pkg) return;
        runRef.current?.cancel();
        const hashing = verifyHashesRef.current || pkg.alwaysHash;
        const sizes = new Map(pkg.selection.files.map((p) => [p.path, p.file.size]));
        const shown = pkg.selection.files
            .filter((p) => hashing || p.file.name.toLowerCase().endsWith('.mxf'))
            .map((p) => ({ path: p.path, size: p.file.size, read: 0 }));
        setProgress(shown);
        setReadSummary(null);
        const run = validatePackageInWorker(
            pkg.selection,
            pkg.xml,
            { rules: packageRules(rulesConfigRef.current), skipHashes: !hashing },
            validatorUrls(),
            (p) => setProgress((prev) => prev?.map((x) => (x.path === p.path ? { ...x, read: p.read } : x)) ?? null),
        );
        runRef.current = run;
        try {
            const { result, read } = await run.result;
            if (runRef.current !== run) return;
            setRawResult(result);
            setPackageData(mapValidateResult(result));
            setParseError(null);
            // The MXF files next to the XML in the file browser, each with
            // the outline of what the checks read of it.
            const outlines: Record<string, MxfOutline> = result?.mxf ?? {};
            const mxfFiles: BrowserFile[] = pkg.selection.files
                .filter((p) => p.file.name.toLowerCase().endsWith('.mxf') && !p.path.split('/').some((s) => s.startsWith('.')))
                .map((p) => ({ name: p.file.name, path: p.path, size: p.file.size, outline: outlines[p.path] ?? null }));
            setBrowserFiles((prev) => [...prev.filter((f) => f.text != null), ...mxfFiles]);
            // What the checks read of the MXF files, and what hashing read.
            let mxfRead = 0;
            let mxfTotal = 0;
            let hashed = 0;
            let scanned = 0;
            const reads: Record<string, { bytes: number; hashed: number }> = result?.reads ?? {};
            for (const [path, r] of Object.entries(reads)) {
                hashed += r.hashed;
                if (!path.toLowerCase().endsWith('.mxf')) continue;
                mxfRead += r.bytes;
                const size = sizes.get(path) ?? 0;
                mxfTotal += size;
                if (size <= ESSENCE_SCAN_MAX) scanned += 1;
            }
            const mxfLine =
                pkg.selection.mxf === 0
                    ? 'No MXF files in the folder.'
                    : `Read ${formatBytes(mxfRead)} of ${formatBytes(mxfTotal)} of MXF for the checks: the partitions, header metadata and index tables` +
                      (scanned > 0
                          ? `, and the essence item by item of the ${scanned === 1 ? 'MXF file' : `${scanned} MXF files`} of at most 64 MiB.`
                          : '.');
            const line = mxfLine + (hashing ? ` Hashes: read every file whole (${formatBytes(hashed)}).` : ' Hashes not verified.');
            setReadSummary(line);
            console.info('[imf] bytes read per file:', read);
        } catch (e) {
            if (runRef.current !== run) return;
            if (String(e).includes('cancelled')) setParseError('Check cancelled.');
            else setParseError(String(e));
        } finally {
            if (runRef.current === run) {
                runRef.current = null;
                setProgress(null);
            }
        }
    }, []);

    const cancelRun = useCallback(() => {
        const run = runRef.current;
        runRef.current = null;
        run?.cancel();
        setProgress(null);
        setParseError('Check cancelled.');
    }, []);

    // Re-check a package with MXF files when "Verify hashes" changes.
    useEffect(() => {
        if (packageRef.current && !packageRef.current.alwaysHash) runPackage();
    }, [verifyHashes, runPackage]);

    // Re-validate whenever rules change (if files have already been parsed).
    useEffect(() => {
        if (packageRef.current) {
            runPackage();
            return;
        }
        const mod = getWasmModule();
        if (!mod || Object.keys(xmlMapRef.current).length === 0) return;
        try {
            const result = mod.validatePackage(xmlMapRef.current, null, { rules: rulesConfig });
            setRawResult(result);
            setPackageData(mapValidateResult(result));
            setParseError(null);
        } catch (e) {
            console.error('[imf] re-validate error:', e);
        }
    }, [rulesConfig]);

    // A new sample, example or upload replaces everything from the last one.
    const clearResults = useCallback(() => {
        xmlMapRef.current = {};
        packageRef.current = null;
        runRef.current?.cancel();
        runRef.current = null;
        setProgress(null);
        setReadSummary(null);
        setFiles([]);
        setBrowserFiles([]);
        setPackageData(null);
        setRawResult(null);
        setParseError(null);
        setLeftOut(null);
        setSummary(null);
        setFocus(null);
    }, []);

    // `xmlOnly`: check only the XML, also with an Asset Map (the bundled
    // samples come without their MXF files). `alwaysHash`: verify the
    // hashes whatever "Verify hashes" says (an example package).
    const processFiles = useCallback(async (picked: PickedFile[], xmlOnly = false, alwaysHash = false) => {
        clearResults();
        // A package folder (one with an Asset Map): checked like the command
        // line tool checks a folder, reading only parts of the MXF files.
        const selection = xmlOnly ? null : await selectPackage(picked);
        if (selection) {
            setLeftOut(null);
            const xml: Record<string, string> = {};
            for (const p of selection.xml) xml[p.path] = await p.file.text();
            const byName: Record<string, string> = {};
            for (const p of selection.xml) byName[p.file.name] = xml[p.path];
            xmlMapRef.current = byName;
            setFiles(selection.xml.map((p) => ({ uid: makeUid(), name: p.file.name, size: p.file.size, kind: detectKind(p.file.name) })));
            const texts = await Promise.all(selection.text.map(async (p) => ({ name: p.file.name, text: await p.file.text(), plain: true })));
            setBrowserFiles([...Object.entries(byName).map(([name, text]) => ({ name, text })), ...texts]);
            const s = selectionSummary(byName);
            const mxf = selection.mxf === 0 ? 'no MXF files' : `${selection.mxf} MXF file${selection.mxf === 1 ? '' : 's'}`;
            setSummary({ ...s, text: `${s.text} · ${mxf}` });
            packageRef.current = { selection, xml, alwaysHash };
            await runPackage();
            return;
        }
        const { xml, ...rest } = selectPackageFiles(picked, MAX_BYTES);
        setLeftOut({ ...rest, empty: xml.length === 0 && picked.length > 0 });
        const list = xml.map((p) => p.file);
        if (list.length === 0) return;

        setFiles(list.map((f) => ({ uid: makeUid(), name: f.name, size: f.size, kind: detectKind(f.name) })));

        // Read all XML files
        const xmlMap: Record<string, string> = {};
        for (const f of list) {
            if (detectKind(f.name) !== 'unknown') xmlMap[f.name] = await f.text();
        }
        xmlMapRef.current = xmlMap;
        setBrowserFiles(Object.entries(xmlMap).map(([name, text]) => ({ name, text })));
        setSummary(selectionSummary(xmlMap));

        // Build report from all files at once
        const mod = getWasmModule();
        if (mod && Object.keys(xmlMap).length > 0) {
            try {
                const result = mod.validatePackage(xmlMap, null, { rules: rulesConfigRef.current });
                setRawResult(result);
                setPackageData(mapValidateResult(result));
            } catch (e) {
                console.error('[imf] validate error:', e);
                setParseError(String(e));
            }
        }
    }, [clearResults, runPackage]);

    // The name of a dropped or picked folder (or "your package").
    const nameFrom = (picked: PickedFile[]) => {
        const top = picked[0]?.path.split('/');
        return top && top.length > 1 ? top[0] : 'your package';
    };

    const onDrop = useCallback((e: React.DragEvent) => {
        e.preventDefault();
        setDragging(false);
        if (!wasmReady) return;
        setSample(null);
        setExample(null);
        // Entries must be taken now, before the drop event ends.
        filesFromDataTransfer(e.dataTransfer)
            .then((picked) => {
                setSourceName(nameFrom(picked));
                return processFiles(picked);
            })
            .catch((err) => setParseError(`Could not read the dropped files: ${err}`));
    }, [processFiles, wasmReady]);

    // Fetch a bundled sample package and run it through the same path as
    // dropped files.
    const loadSample = useCallback(async (id: string) => {
        setLoadingSample(id);
        clearResults();
        setSample(null);
        setExample(null);
        try {
            const dir = `${base}samples/${id}/`;
            const indexRes = await fetch(`${dir}index.json`);
            if (!indexRes.ok) throw new Error(`index.json: HTTP ${indexRes.status}`);
            const index: SampleIndex = await indexRes.json();
            const fetched = await Promise.all(
                index.files.map(async (name) => {
                    const res = await fetch(dir + name);
                    if (!res.ok) throw new Error(`${name}: HTTP ${res.status}`);
                    return new File([await res.text()], name, { type: 'application/xml' });
                }),
            );
            setSample(index);
            setSourceName(index.title);
            await processFiles(filesFromList(fetched), true);
        } catch (e) {
            setParseError(`Could not load sample package: ${e}`);
        } finally {
            setLoadingSample(null);
        }
    }, [processFiles, clearResults]);

    // An example package built in the browser: checked like a dropped
    // folder, with its MXF files and, as it is small, its hashes.
    const loadExample = useCallback(async (built: BuiltExample) => {
        setSample(null);
        setExample(built);
        setSourceName(built.example.name);
        const picked = built.files.map((f) => ({
            file: new File([f.data as BlobPart], f.name),
            path: `${built.example.name}/${f.name}`,
        }));
        await processFiles(picked, false, true);
    }, [processFiles]);

    const onDragOver = useCallback((e: React.DragEvent) => {
        e.preventDefault();
        setDragging(true);
    }, []);

    const onDragLeave = useCallback(() => setDragging(false), []);

    const onInputChange = useCallback((e: React.ChangeEvent<HTMLInputElement>) => {
        setSample(null);
        setExample(null);
        if (e.target.files && e.target.files.length > 0) {
            const picked = filesFromList(e.target.files);
            setSourceName(nameFrom(picked));
            processFiles(picked);
        }
        e.target.value = '';
    }, [processFiles]);

    const chooseFolder = () => wasmReady && folderInputRef.current?.click();
    const chooseFiles = () => wasmReady && inputRef.current?.click();

    const issues = packageData?.validation?.issues ?? [];
    const fileNames = new Set(browserFiles.map((f) => f.name));
    const busy = !wasmReady || loadingSample !== null;
    // Whether the hashes of the package shown are verified.
    const hashing = verifyHashes || example !== null;

    return (
        <section className="not-content" style={{ paddingBottom: 0 }}>
            {wasmError && (
                <div role="alert" className="mb-4 px-4 py-3 rounded-lg border border-red-500/30 bg-red-500/10 text-sm text-red-700 dark:text-red-400">
                    <div className="flex items-center gap-3 flex-wrap">
                        <span>The checker could not be loaded in this browser.</span>
                        <button type="button" onClick={retryWasm} className={secondaryButton}>
                            Retry
                        </button>
                    </div>
                    <details className="mt-1 text-[11px]">
                        <summary className="cursor-pointer">Details</summary>
                        <code className="break-all">{wasmError}</code>
                    </details>
                </div>
            )}
            {!wasmReady && !wasmError && (
                <p className="m-0 mb-3 text-xs text-zinc-500 dark:text-zinc-400" role="status">
                    Loading the checker…
                </p>
            )}

            <div className="grid grid-cols-1 md:grid-cols-2 gap-4 mb-4">
                {/* Samples first: the quickest way to see what a check looks like. */}
                <div className={card}>
                    <h2 className={cardTitle}>Try a sample package</h2>
                    <p className="m-0 mb-3 text-xs text-zinc-500 dark:text-zinc-400">See what a check looks like, with nothing to upload.</p>
                    <div className="flex flex-col gap-2">
                        {SAMPLES.map(({ id, label, year, tags }) => {
                            const isLoading = loadingSample === id;
                            const isLoaded = sample?.id === id && !isLoading;
                            return (
                                <button
                                    key={id}
                                    type="button"
                                    disabled={busy}
                                    onClick={() => loadSample(id)}
                                    className={`group flex items-center gap-3 px-3 py-2.5 text-left rounded-lg border bg-white dark:bg-zinc-900 transition-all cursor-pointer disabled:cursor-default disabled:opacity-60 ${
                                        isLoaded
                                            ? 'border-amber-600/60 ring-1 ring-amber-600/20'
                                            : 'border-zinc-200 dark:border-zinc-700 hover:border-amber-600/60'
                                    }`}
                                >
                                    <span className="flex-1 min-w-0">
                                        <span className="flex items-baseline gap-1.5">
                                            <span className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">{label}</span>
                                            <span className="text-[11px] text-zinc-400 dark:text-zinc-500">{year}</span>
                                        </span>
                                        <span className="block mt-0.5 text-[11px] text-zinc-500 dark:text-zinc-400">{tags.join(' · ')}</span>
                                    </span>
                                    <span className={`flex-shrink-0 text-xs font-medium ${isLoaded ? 'text-amber-600' : 'text-zinc-500 dark:text-zinc-400 group-hover:text-amber-600'}`}>
                                        {isLoading ? 'Loading…' : isLoaded ? 'Checked' : 'Check →'}
                                    </span>
                                </button>
                            );
                        })}
                    </div>
                    <p className="mt-2 mb-3 text-[11px] text-zinc-400 dark:text-zinc-500">
                        XML manifests only (no MXF essence). © Netflix, CC BY 4.0, via{' '}
                        <a href="https://opencontent.netflix.com/" target="_blank" rel="noreferrer" className="underline decoration-zinc-300 dark:decoration-zinc-600 hover:text-amber-600">Netflix Open Content</a>.
                    </p>
                    <details className="mt-1 text-xs text-zinc-500 dark:text-zinc-400">
                        <summary className="cursor-pointer select-none hover:text-amber-600">More examples: valid packages, and packages with one known fault</summary>
                        <div className="mt-2">
                            <ExamplePicker disabled={busy} current={example} result={rawResult} onBuilt={loadExample} />
                        </div>
                    </details>
                </div>

                <div className={card} onDrop={onDrop} onDragOver={onDragOver} onDragLeave={onDragLeave}>
                    <h2 className={cardTitle}>Check your own package</h2>
                    <p className="m-0 mb-3 text-xs text-zinc-500 dark:text-zinc-400">
                        Checks the package in your browser; nothing is uploaded. Of each MXF file it reads only the parts the
                        checks need (partitions, header metadata, index tables, Random Index Pack, JPEG 2000 frame headers), at
                        most 64 MiB per file, in at most 10 000 reads. For an MXF file larger than 64 MiB the item-by-item essence
                        scans are left out. These are read limits of the browser, not a limit on file size: checks past them are left to
                        the <a href={`${base}reference/cli`} className="underline underline-offset-2 hover:text-amber-600">command line tool</a>; the report says when.
                    </p>
                    <input
                        ref={inputRef}
                        type="file"
                        accept=".xml,.mxf"
                        multiple
                        onChange={onInputChange}
                        className="hidden"
                        disabled={!wasmReady}
                    />
                    <input
                        ref={folderInputRef}
                        type="file"
                        // Folder picker; not in React's typings, rendered as plain attributes.
                        {...({ webkitdirectory: '', directory: '' } as Record<string, string>)}
                        onChange={onInputChange}
                        className="hidden"
                        disabled={!wasmReady}
                    />
                    <div
                        role="button"
                        tabIndex={wasmReady ? 0 : -1}
                        aria-disabled={!wasmReady}
                        aria-label="Choose package folder, or drop it here"
                        onClick={chooseFolder}
                        onKeyDown={(e) => {
                            if (e.key === 'Enter' || e.key === ' ') {
                                e.preventDefault();
                                chooseFolder();
                            }
                        }}
                        className={`flex flex-col items-center gap-2 px-4 py-6 rounded-lg border-2 border-dashed text-center select-none transition-colors outline-none focus-visible:ring-2 focus-visible:ring-amber-600 focus-visible:ring-offset-2 dark:focus-visible:ring-offset-zinc-900 ${
                            dragging
                                ? 'border-amber-600 bg-amber-600/5'
                                : 'border-zinc-300 dark:border-zinc-600 hover:border-amber-600/60'
                        } ${wasmReady ? 'cursor-pointer' : 'cursor-default opacity-60'}`}
                    >
                        <span className="inline-block px-4 py-2 rounded-lg bg-amber-600 text-white text-sm font-semibold">
                            Choose package folder
                        </span>
                        <span className="text-xs text-zinc-500 dark:text-zinc-400">or drop the folder here</span>
                    </div>
                    <div className="mt-3 flex items-center gap-2 flex-wrap">
                        <button type="button" onClick={chooseFiles} disabled={!wasmReady} className={secondaryButton}>
                            Choose files
                        </button>
                        <span className="text-[11px] text-zinc-400 dark:text-zinc-500">if your device cannot pick a folder</span>
                    </div>
                    <label
                        className={`mt-3 flex items-center gap-2 text-xs text-zinc-700 dark:text-zinc-300 select-none ${example ? 'cursor-default' : 'cursor-pointer'}`}
                    >
                        <input
                            type="checkbox"
                            checked={verifyHashes || example !== null}
                            disabled={example !== null}
                            onChange={(e) => setVerifyHashes(e.target.checked)}
                        />
                        Verify hashes
                        <span className="text-[11px] text-zinc-400 dark:text-zinc-500">
                            {example
                                ? 'always verified for examples'
                                : 'reads every file whole; can take a while for a large package'}
                        </span>
                    </label>
                    <p className="mt-3 mb-0 text-[11px] text-zinc-400 dark:text-zinc-500">
                        Needs ASSETMAP.xml, the Packing List and the CPLs, with their original names; for several volumes, the
                        folder that holds the volume folders. MXF files can be any size. Without an Asset Map only the XML is
                        checked, each file up to 2 MiB.
                    </p>
                </div>
            </div>

            {progress && <RunProgress progress={progress} hashing={hashing} onCancel={cancelRun} />}

            {(summary || leftOut) && (
                <div className="mb-3">
                    {summary && (
                        <p className={`m-0 mb-1 text-sm ${summary.missing ? 'text-amber-700 dark:text-amber-500' : 'text-zinc-700 dark:text-zinc-300'}`} role="status">
                            {summary.text}
                        </p>
                    )}
                    {readSummary && <p className="m-0 mb-1 text-xs text-zinc-500 dark:text-zinc-400">{readSummary}</p>}
                    {leftOut && <LeftOutNotice {...leftOut} />}
                </div>
            )}

            {/* Rules: the profile picker, with the per-rule settings folded away */}
            {wasmReady && (
                <div className="mb-4">
                    <RuleProfiles
                        rules={rulesConfig}
                        setRules={setRulesConfig}
                        defaults={DEFAULT_RULES}
                        customizing={showRules}
                        onToggleCustomize={() => setShowRules(s => !s)}
                    />
                    {showRules && (
                        <div className="mt-2 border border-zinc-200 dark:border-zinc-700 rounded-xl bg-white dark:bg-zinc-900 divide-y divide-zinc-100 dark:divide-zinc-800">
                            <p className="m-0 px-4 py-2.5 text-[11px] text-zinc-500 dark:text-zinc-400">
                                Strict follows the standards as written. Here, a missing asset file is info, since a package may be checked from its XML files alone.
                            </p>
                            {QUICK_RULES.map(quick => {
                                const editions = catalogue ? rulesNamed(catalogue, quick.name) : [];
                                return (
                                    <div key={quick.name} className="px-4 py-3">
                                        <span className="block text-xs font-medium text-zinc-700 dark:text-zinc-300">{quick.name}</span>
                                        <span className="block text-[11px] text-zinc-400 dark:text-zinc-500 mt-0.5">{quick.hint}</span>
                                        {!catalogue && (
                                            <span className="block text-[11px] text-zinc-400 dark:text-zinc-500 mt-2">{catalogueError ? `Could not load rules: ${catalogueError}` : 'Loading…'}</span>
                                        )}
                                        {editions.map(rule => (
                                            <div key={rule.code} className="flex items-center gap-3 flex-wrap mt-2">
                                                <code className="flex-1 min-w-0 basis-48 text-[11px] font-mono text-zinc-600 dark:text-zinc-400 break-all">{rule.code}</code>
                                                <SeverityControl
                                                    label={`Severity for ${rule.code}`}
                                                    value={rulesConfig[rule.code] ?? rulesConfig[quick.name] ?? rule.defaultSeverity}
                                                    onChange={v => setRule(rule.code, v)}
                                                />
                                            </div>
                                        ))}
                                    </div>
                                );
                            })}
                            <div>
                                <button
                                    type="button"
                                    onClick={() => setShowAdvanced(s => !s)}
                                    aria-expanded={showAdvanced}
                                    className="w-full flex items-center gap-2 px-4 py-2.5 text-left text-xs font-medium text-zinc-500 dark:text-zinc-400 hover:text-amber-600 hover:bg-zinc-50 dark:hover:bg-zinc-800/50 transition-colors cursor-pointer"
                                >
                                    <span className={`flex transition-transform duration-200 ${showAdvanced ? '' : '-rotate-90'} ${showAdvanced ? 'text-amber-600' : ''}`}>
                                        <svg width={12} height={12} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" strokeLinejoin="round"><path d="m6 9 6 6 6-6" /></svg>
                                    </span>
                                    Advanced
                                    <span className="font-normal text-zinc-400 dark:text-zinc-500">every rule, per spec</span>
                                </button>
                                {showAdvanced && (
                                    <div className="border-t border-zinc-100 dark:border-zinc-800">
                                        <AdvancedRules
                                            config={rulesConfig}
                                            setRule={setRule}
                                            resetAll={() => setRulesConfig(DEFAULT_RULES)}
                                            isPristine={rulesPristine}
                                        />
                                    </div>
                                )}
                            </div>
                        </div>
                    )}
                </div>
            )}

            {parseError && (
                <div role="alert" className="mb-4 px-4 py-3 rounded-lg border border-red-500/30 bg-red-500/10 text-xs text-red-700 dark:text-red-400 font-mono whitespace-pre-wrap break-all">
                    {parseError}
                </div>
            )}

            {files.length > 0 && packageData && (
                <>
                    {example?.example.description && (
                        <p className="mb-3 text-sm text-zinc-700 dark:text-zinc-200 break-words">{example.example.description}</p>
                    )}
                    <Findings
                        title={sourceName}
                        scope={
                            !readSummary
                                ? undefined
                                : packageRef.current?.selection.mxf === 0
                                  ? hashing
                                      ? 'The XML and the package files were checked: presence, size and hashes. The folder has no MXF files.'
                                      : 'The XML and the presence and size of the package files were checked; the hashes were not verified. The folder has no MXF files.'
                                  : hashing
                                    ? 'The XML and the MXF files were checked: the MXF header metadata, partitions and index tables, and the hashes.'
                                    : 'The XML and the MXF header metadata, partitions and index tables were checked; the hashes were not verified.'
                        }
                        issues={issues}
                        canOpen={(f) => fileNames.has(f)}
                        onOpen={(file, line, offset) => setFocus((prev) => ({ file, line, offset, seq: (prev?.seq ?? 0) + 1 }))}
                    />
                    <div style={{ marginBottom: '20px' }}>
                        <IMFPackageViewer data={packageData}>
                            {/* Raw manifests, as a section of the package card */}
                            <PackageFileBrowser files={browserFiles} focus={focus} />
                        </IMFPackageViewer>
                    </div>
                </>
            )}
        </section>
    );
}
