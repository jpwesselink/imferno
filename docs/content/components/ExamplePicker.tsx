// "Try an example": pick a case and the browser builds the IMF package
// itself, with imferno-builder compiled to WebAssembly (a module of its own,
// loaded in a worker on the first pick), then validates it like a dropped
// package.
//
// The list is corpus/recipes/examples.json (cargo xtask build-case
// --write-recipes): every committed recipe, with the outcome the corpus
// tests assert for it.

import { useMemo, useState } from 'react';
import index from '../../../corpus/recipes/examples.json';
import { base } from './base';
import { zip } from './zip';
import { groupExamples, optionText, type Example } from './exampleList';

export type { Example };

export interface BuiltFile {
    name: string;
    data: Uint8Array;
}

export interface BuiltExample {
    example: Example;
    files: BuiltFile[];
}

const EXAMPLES = (index as { examples: Example[] }).examples;

// The worker that builds the packages: a signed package takes up to a second
// or so to make its RSA keys, which must not hold up the page. It loads the
// examples module once (outside the bundler, like imferno-wasm) and posts
// back each package's files.
const WORKER = `
let mod = null;
self.onmessage = async (e) => {
    const { dir, name, seq } = e.data;
    try {
        if (!mod) {
            mod = await import(dir + 'imferno_examples_wasm.js');
            await mod.default(dir + 'imferno_examples_wasm_bg.wasm');
        }
        const files = mod.buildExample(name);
        self.postMessage({ seq, files }, files.map((f) => f.data.buffer));
    } catch (err) {
        mod = null;
        self.postMessage({ seq, error: String(err && err.message ? err.message : err) });
    }
};
`;

/** How long a build may take before it is given up. */
const BUILD_TIMEOUT_MS = 30_000;

let worker: Worker | null = null;
let workerUrl: string | null = null;
let seq = 0;
const waiting = new Map<number, { resolve: (f: BuiltFile[]) => void; reject: (e: Error) => void }>();

/** The worker's script URL is no longer needed once the worker has started (or failed). */
function releaseUrl() {
    if (workerUrl) URL.revokeObjectURL(workerUrl);
    workerUrl = null;
}

// The builder aborts on a panic, which leaves its WebAssembly instance
// broken (and a new init in the same worker returns that instance): after
// any failure the worker is ended, and the next pick starts a new one.
function failAll(error: Error) {
    for (const w of waiting.values()) w.reject(error);
    waiting.clear();
    worker?.terminate();
    worker = null;
    releaseUrl();
}

/** Build the package of example `name` (a case name) in the worker. */
function buildInWorker(name: string): Promise<BuiltFile[]> {
    if (!worker) {
        workerUrl = URL.createObjectURL(new Blob([WORKER], { type: 'text/javascript' }));
        worker = new Worker(workerUrl, { type: 'module' });
        worker.onmessage = (e) => {
            releaseUrl();
            const w = waiting.get(e.data.seq);
            if (!w) return;
            waiting.delete(e.data.seq);
            if (e.data.error) {
                w.reject(new Error(e.data.error));
                failAll(new Error('the example worker failed'));
            } else w.resolve(e.data.files);
        };
        worker.onerror = (e) => failAll(new Error(e.message || 'the example worker failed'));
        worker.onmessageerror = () => failAll(new Error('the example worker sent a message that could not be read'));
    }
    const dir = new URL(`${base}wasm-examples/`, window.location.href).href;
    const n = ++seq;
    return new Promise((resolve, reject) => {
        const timer = setTimeout(
            () => failAll(new Error(`the build took longer than ${BUILD_TIMEOUT_MS / 1000} s`)),
            BUILD_TIMEOUT_MS,
        );
        waiting.set(n, {
            resolve: (f) => {
                clearTimeout(timer);
                resolve(f);
            },
            reject: (e) => {
                clearTimeout(timer);
                reject(e);
            },
        });
        worker!.postMessage({ dir, name, seq: n });
    });
}

// eslint-disable-next-line @typescript-eslint/no-explicit-any
function outcome(example: Example, result: any): { ok: boolean; text: string } | null {
    const v = result?.validation;
    if (!v) return null;
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const all: any[] = [...(v.critical ?? []), ...(v.errors ?? []), ...(v.warnings ?? []), ...(v.info ?? [])];
    if (!example.expected) {
        const errors = (v.critical?.length ?? 0) + (v.errors?.length ?? 0);
        return { ok: errors === 0, text: errors === 0 ? 'no errors' : `${errors} error${errors === 1 ? '' : 's'}` };
    }
    const hits = all.filter((i) => i.code === example.expected!.code);
    if (hits.length === 0) return { ok: false, text: 'not reported' };
    const severities = [...new Set(hits.map((i) => String(i.severity)))];
    return { ok: severities.length === 1 && severities[0] === example.expected.severity, text: `reported (${severities.join(', ')})` };
}

function download(built: BuiltExample) {
    // `mutations/st2067-2-2020/x` → `mutations_st2067-2-2020_x`: a file
    // name has no folders, and the last part alone is not unique.
    const folder = built.example.name.replaceAll('/', '_') || 'package';
    const archive = zip(built.files.map((f) => ({ name: `${folder}/${f.name}`, data: f.data })));
    const url = URL.createObjectURL(new Blob([archive], { type: 'application/zip' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = `${folder}.zip`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export default function ExamplePicker({
    disabled,
    current,
    result,
    onBuilt,
}: {
    disabled: boolean;
    current: BuiltExample | null;
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    result: any;
    onBuilt: (built: BuiltExample) => void;
}) {
    const [building, setBuilding] = useState<Example | null>(null);
    const [error, setError] = useState<string | null>(null);

    const groups = useMemo(() => groupExamples(EXAMPLES), []);

    async function pick(name: string) {
        const example = EXAMPLES.find((e) => e.name === name);
        if (!example) return;
        setBuilding(example);
        setError(null);
        try {
            const files = await buildInWorker(name);
            onBuilt({ example, files });
        } catch (e) {
            setError(`Could not build ${name}: ${e instanceof Error ? e.message : e}`);
        } finally {
            setBuilding(null);
        }
    }

    const got = current ? outcome(current.example, result) : null;

    return (
        <div className="mb-4">
            <div className="flex flex-wrap items-center gap-2">
                <select
                    aria-label="Example package"
                    disabled={disabled || building !== null}
                    value={building?.name ?? current?.example.name ?? ''}
                    onChange={(e) => e.target.value && pick(e.target.value)}
                    className="flex-1 min-w-0 w-full sm:w-auto px-3 py-2 text-sm rounded-xl border border-zinc-200 dark:border-zinc-700 bg-white dark:bg-zinc-900 text-zinc-900 dark:text-zinc-100 cursor-pointer disabled:cursor-default"
                >
                    <option value="">{`Choose one of ${EXAMPLES.length} examples…`}</option>
                    {groups.map((g) => (
                        <optgroup key={g.label} label={g.label}>
                            {g.items.map((e) => (
                                <option key={e.name} value={e.name} title={e.rule}>
                                    {optionText(e)}
                                </option>
                            ))}
                        </optgroup>
                    ))}
                </select>
                {current && (
                    <button
                        type="button"
                        onClick={() => download(current)}
                        className="px-3 py-2 text-xs font-medium rounded-xl border border-zinc-200 dark:border-zinc-700 bg-white dark:bg-zinc-900 text-zinc-600 dark:text-zinc-300 hover:border-amber-600/60 hover:text-amber-600 transition-colors cursor-pointer"
                    >
                        Download package (.zip)
                    </button>
                )}
            </div>
            <p role="status" aria-live="polite" className={`${building || error ? 'mt-2' : ''} mb-0 text-[11px] ${error && !building ? 'text-red-500' : 'text-zinc-500 dark:text-zinc-400'}`}>
                {building ? `Building ${building.name}…` : error}
            </p>
            {current && (
                <p className="mt-2 mb-0 text-xs text-zinc-600 dark:text-zinc-300 break-words">
                    <span className="text-zinc-400 dark:text-zinc-500">Expected: </span>
                    {current.example.expected ? (
                        <>
                            <code className="text-[11px]">{current.example.expected.code}</code> ({current.example.expected.severity})
                            {current.example.expected.also?.map((c) => (
                                <span key={c}>
                                    , with <code className="text-[11px]">{c}</code>
                                </span>
                            ))}
                        </>
                    ) : (
                        'no errors'
                    )}
                    {got && (
                        <>
                            <span className="text-zinc-400 dark:text-zinc-500"> · Result: </span>
                            <span className={got.ok ? 'text-emerald-600' : 'text-red-500'}>{got.text}</span>
                        </>
                    )}
                </p>
            )}
            <p className="mt-2 mb-0 text-[11px] text-zinc-400 dark:text-zinc-500">
                Built in your browser from a recipe: valid packages, and packages with one fault each, grouped by the
                standard of the rule. Checked with their MXF files and hashes, as the command line tool checks a
                package folder.
            </p>
        </div>
    );
}
