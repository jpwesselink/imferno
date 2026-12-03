// "Try an example": pick a case and the browser builds the IMF package
// itself, with imferno-builder compiled to WebAssembly (a module of its own,
// loaded on the first pick), then validates it like a dropped package.
//
// The list is corpus/recipes/examples.json (cargo xtask build-case
// --write-recipes): each case's recipe and the outcome the corpus tests
// assert for it.

import { useMemo, useState } from 'react';
import index from '../../../corpus/recipes/examples.json';
import { base } from './base';
import { zip } from './zip';

export interface Example {
    id: string;
    title: string;
    kind: 'preset' | 'mutation';
    standard: string;
    expected: { code: string; severity: string } | null;
}

export interface BuiltFile {
    name: string;
    data: Uint8Array;
}

export interface BuiltExample {
    example: Example;
    files: BuiltFile[];
}

const EXAMPLES = (index as { examples: Example[] }).examples;

// eslint-disable-next-line @typescript-eslint/no-explicit-any
let modulePromise: Promise<any> | null = null;

/** The examples module, loaded once (outside the bundler, like imferno-wasm). */
function examplesModule() {
    if (!modulePromise) {
        const dir = new URL(`${base}wasm-examples/`, window.location.href).href;
        modulePromise = import(/* webpackIgnore: true */ `${dir}imferno_examples_wasm.js`).then(async (m) => {
            await m.default(`${dir}imferno_examples_wasm_bg.wasm`);
            return m;
        });
        modulePromise.catch(() => {
            modulePromise = null;
        });
    }
    return modulePromise;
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
    const archive = zip(built.files.map((f) => ({ name: `${built.example.id}/${f.name}`, data: f.data })));
    const url = URL.createObjectURL(new Blob([archive], { type: 'application/zip' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = `${built.example.id}.zip`;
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
    const [building, setBuilding] = useState(false);
    const [error, setError] = useState<string | null>(null);

    const groups = useMemo(() => {
        const out: Array<{ label: string; items: Example[] }> = [
            { label: 'Valid packages', items: EXAMPLES.filter((e) => e.kind === 'preset') },
        ];
        for (const e of EXAMPLES.filter((e) => e.kind === 'mutation')) {
            const label = `One fault per rule · ${e.standard}`;
            let g = out.find((g) => g.label === label);
            if (!g) out.push((g = { label, items: [] }));
            g.items.push(e);
        }
        return out;
    }, []);

    async function pick(id: string) {
        const example = EXAMPLES.find((e) => e.id === id);
        if (!example) return;
        setBuilding(true);
        setError(null);
        try {
            const mod = await examplesModule();
            const files: BuiltFile[] = mod.buildExample(id);
            onBuilt({ example, files });
        } catch (e) {
            setError(`Could not build ${id}: ${e}`);
        } finally {
            setBuilding(false);
        }
    }

    const got = current ? outcome(current.example, result) : null;

    return (
        <div className="mb-4">
            <div className="text-[10px] font-semibold uppercase tracking-wider text-zinc-400 dark:text-zinc-500 mb-2">
                Or try an example, built in your browser
            </div>
            <div className="flex flex-wrap items-center gap-2">
                <select
                    aria-label="Example package"
                    disabled={disabled || building}
                    value={current?.example.id ?? ''}
                    onChange={(e) => e.target.value && pick(e.target.value)}
                    className="flex-1 min-w-0 w-full sm:w-auto px-3 py-2 text-sm rounded-xl border border-zinc-200 dark:border-zinc-700 bg-white dark:bg-zinc-900 text-zinc-900 dark:text-zinc-100 cursor-pointer disabled:cursor-default"
                >
                    <option value="">{building ? 'Building…' : `Choose one of ${EXAMPLES.length} examples…`}</option>
                    {groups.map((g) => (
                        <optgroup key={g.label} label={g.label}>
                            {g.items.map((e) => (
                                <option key={e.id} value={e.id}>
                                    {e.kind === 'preset' ? `${e.standard}: ${e.title}` : e.title}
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
            {error && <p className="mt-2 mb-0 text-[11px] text-red-500">{error}</p>}
            {current && (
                <p className="mt-2 mb-0 text-xs text-zinc-600 dark:text-zinc-300 break-words">
                    <span className="text-zinc-400 dark:text-zinc-500">Expected: </span>
                    {current.example.expected ? (
                        <>
                            <code className="text-[11px]">{current.example.expected.code}</code> ({current.example.expected.severity})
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
                Small test packages (MXF included), written in WebAssembly from a recipe; nothing is downloaded. One fault per rule: a valid
                package with one change that breaks one rule. Only faults the XML shows are listed, since the playground does not read MXF.
            </p>
        </div>
    );
}
