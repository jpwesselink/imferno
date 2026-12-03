import { useEffect, useRef, useState } from 'react';
import {
    DEFAULT_PROFILE,
    browserStorage,
    loadStore,
    nameFromFileName,
    nameProblem,
    profileFileName,
    sameRules,
    saveStore,
    type ProfileStore,
    type Rules,
    type StorageLike,
} from './profiles';

// Named rule profiles for the playground: pick, save, rename, delete,
// download as the CLI's rules config file and import one. Mounted always so
// the selected profile applies on load; the bar shows only when `visible`.

// The WASM module the playground loads (window.__imfWasm).
interface RulesConfigApi {
    parseRulesConfig(text: string): Rules;
    formatRulesConfig(rules: Rules): string;
}

function wasm(): RulesConfigApi | null {
    const mod = typeof window !== 'undefined' ? (window as { __imfWasm?: Partial<RulesConfigApi> }).__imfWasm : undefined;
    return mod?.parseRulesConfig && mod.formatRulesConfig ? (mod as RulesConfigApi) : null;
}

const button =
    'px-2.5 py-1 text-[11px] font-medium border border-zinc-200 dark:border-zinc-700 rounded-md bg-white dark:bg-zinc-900 text-zinc-500 dark:text-zinc-400 hover:bg-zinc-50 dark:hover:bg-zinc-800/50 hover:text-amber-600 cursor-pointer disabled:cursor-default disabled:opacity-50 disabled:hover:text-zinc-500 transition-colors';

export default function RuleProfiles({
    rules,
    setRules,
    defaults,
    customizing,
    onToggleCustomize,
}: {
    rules: Rules;
    setRules: (rules: Rules) => void;
    /** The rules of the built-in default profile. */
    defaults: Rules;
    /** Whether "Customize rules" is open: shows the save/import actions too. */
    customizing: boolean;
    onToggleCustomize: () => void;
}) {
    const storageRef = useRef<StorageLike | null>(null);
    const [store, setStore] = useState<ProfileStore | null>(null);
    const [persistent, setPersistent] = useState(true);
    const [message, setMessage] = useState<{ error: boolean; text: string } | null>(null);
    const fileRef = useRef<HTMLInputElement>(null);

    // Load once, in the browser; apply the selected profile.
    useEffect(() => {
        storageRef.current = browserStorage();
        const loaded = loadStore(storageRef.current);
        setStore(loaded.store);
        setPersistent(loaded.persistent);
        if (loaded.store.current !== DEFAULT_PROFILE) setRules(loaded.store.profiles[loaded.store.current]);
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, []);

    if (!store) return null;

    const isDefault = store.current === DEFAULT_PROFILE;
    const saved = isDefault ? defaults : store.profiles[store.current];
    const dirty = !sameRules(rules, saved);
    const names = Object.keys(store.profiles).sort((a, b) => a.localeCompare(b));
    const fileName = profileFileName(store.current);
    const changed = !sameRules(rules, defaults);

    const commit = (next: ProfileStore) => {
        setStore(next);
        if (persistent && !saveStore(storageRef.current, next)) {
            setPersistent(false);
            setMessage({ error: true, text: 'The browser refused to store the profiles; they are kept for this session only.' });
        }
    };
    const askName = (title: string, initial: string): string | null => {
        const name = window.prompt(title, initial)?.trim();
        if (!name) return null;
        const problem = nameProblem(name);
        if (problem) {
            setMessage({ error: true, text: problem });
            return null;
        }
        return name;
    };
    const confirmDiscard = () => !dirty || window.confirm(`Discard the unsaved changes to “${store.current}”?`);

    const select = (name: string) => {
        if (name === store.current || !confirmDiscard()) return;
        commit({ ...store, current: name });
        setRules(name === DEFAULT_PROFILE ? defaults : store.profiles[name]);
        setMessage(null);
    };
    const save = () => commit({ ...store, profiles: { ...store.profiles, [store.current]: rules } });
    const saveAs = () => {
        const name = askName('Save the current rules as profile:', isDefault ? '' : `${store.current} copy`);
        if (!name) return;
        if (name in store.profiles && !window.confirm(`Replace the profile “${name}”?`)) return;
        commit({ ...store, current: name, profiles: { ...store.profiles, [name]: rules } });
        setMessage({ error: false, text: `Saved as “${name}”.` });
    };
    const rename = () => {
        const name = askName(`Rename “${store.current}” to:`, store.current);
        if (!name || name === store.current) return;
        if (name in store.profiles && !window.confirm(`Replace the profile “${name}”?`)) return;
        const profiles = { ...store.profiles, [name]: store.profiles[store.current] };
        delete profiles[store.current];
        commit({ ...store, current: name, profiles });
    };
    const remove = () => {
        if (!window.confirm(`Delete the profile “${store.current}”?`)) return;
        const profiles = { ...store.profiles };
        delete profiles[store.current];
        commit({ ...store, current: DEFAULT_PROFILE, profiles });
        setRules(defaults);
    };
    const resetToDefaults = () => {
        if (!confirmDiscard()) return;
        commit({ ...store, current: DEFAULT_PROFILE });
        setRules(defaults);
        setMessage(null);
    };
    const download = () => {
        const api = wasm();
        if (!api) return;
        try {
            const blob = new Blob([api.formatRulesConfig(rules)], { type: 'application/json' });
            const url = URL.createObjectURL(blob);
            const a = document.createElement('a');
            a.href = url;
            a.download = fileName;
            a.click();
            URL.revokeObjectURL(url);
        } catch (e) {
            setMessage({ error: true, text: `Could not write the profile: ${String(e)}` });
        }
    };
    const importFile = async (file: File) => {
        const api = wasm();
        if (!api) return;
        let imported: Rules;
        try {
            imported = api.parseRulesConfig(await file.text());
        } catch (e) {
            setMessage({ error: true, text: `“${file.name}” is not a valid rules config:\n${String(e)}` });
            return;
        }
        const name = askName(`Name for the imported profile:`, nameFromFileName(file.name));
        if (!name || !confirmDiscard()) return;
        if (name in store.profiles && !window.confirm(`Replace the profile “${name}”?`)) return;
        commit({ ...store, current: name, profiles: { ...store.profiles, [name]: imported } });
        setRules(imported);
        setMessage({ error: false, text: `Imported “${name}”.` });
    };

    const ready = wasm() !== null;
    return (
        <div className="flex flex-col gap-2">
            <div className="flex items-center gap-2 flex-wrap">
                <label className="text-xs font-medium text-zinc-700 dark:text-zinc-300" htmlFor="imf-rule-profile">
                    Rules
                </label>
                <select
                    id="imf-rule-profile"
                    value={store.current}
                    onChange={(e) => select(e.target.value)}
                    className="px-2 py-1 text-xs rounded-md border border-zinc-200 dark:border-zinc-700 bg-white dark:bg-zinc-900 text-zinc-900 dark:text-zinc-100"
                >
                    <option value={DEFAULT_PROFILE}>Strict (default)</option>
                    {names.map((n) => (
                        <option key={n} value={n}>
                            {n}
                        </option>
                    ))}
                </select>
                {changed && (
                    <span className="px-1.5 rounded-md text-[10px] font-medium leading-[18px] bg-yellow-500/10 text-yellow-700 dark:text-yellow-500 border border-yellow-500/20">
                        {dirty ? 'changed, not saved' : 'differs from default'}
                    </span>
                )}
                {changed && (
                    <button type="button" className={button} onClick={resetToDefaults}>
                        Reset to defaults
                    </button>
                )}
                <button
                    type="button"
                    onClick={onToggleCustomize}
                    aria-expanded={customizing}
                    className="text-[11px] font-medium text-zinc-500 dark:text-zinc-400 hover:text-amber-600 underline underline-offset-2 cursor-pointer bg-transparent border-0 p-0"
                >
                    {customizing ? 'Hide rule settings' : 'Customize rules'}
                </button>
            </div>
            {customizing && (
                <div className="px-4 py-3 border border-zinc-200 dark:border-zinc-700 rounded-xl bg-white dark:bg-zinc-900 flex flex-col gap-2">
                    <div className="flex items-center gap-2 flex-wrap">
                        <span className="text-[11px] text-zinc-500 dark:text-zinc-400">Profile:</span>
                        {!isDefault && (
                            <button type="button" className={button} onClick={save} disabled={!dirty}>
                                Save
                            </button>
                        )}
                        <button type="button" className={button} onClick={saveAs}>
                            Save as…
                        </button>
                        <button type="button" className={button} onClick={rename} disabled={isDefault}>
                            Rename
                        </button>
                        <button type="button" className={button} onClick={remove} disabled={isDefault}>
                            Delete
                        </button>
                        <button type="button" className={button} onClick={download} disabled={!ready}>
                            Download
                        </button>
                        <button type="button" className={button} onClick={() => fileRef.current?.click()} disabled={!ready}>
                            Import
                        </button>
                        <input
                            ref={fileRef}
                            type="file"
                            accept=".json,application/json"
                            className="hidden"
                            onChange={(e) => {
                                const f = e.target.files?.[0];
                                e.target.value = '';
                                if (f) void importFile(f);
                            }}
                        />
                    </div>
                    <code className="text-[11px] font-mono text-zinc-500 dark:text-zinc-400 break-all">
                        imferno validate ./my-package --rules-config {fileName}
                    </code>
                    {!persistent && (
                        <p className="m-0 text-[11px] text-zinc-400 dark:text-zinc-500">
                            This browser does not let the page store data: profiles are kept for this session only.
                        </p>
                    )}
                </div>
            )}
            {message && (
                <p className={`m-0 text-[11px] whitespace-pre-wrap ${message.error ? 'text-red-600' : 'text-zinc-500 dark:text-zinc-400'}`}>
                    {message.text}
                </p>
            )}
        </div>
    );
}
