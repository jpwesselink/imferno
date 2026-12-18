// Named rule profiles for the playground, kept in localStorage.
//
// A profile is a rules config: the JSON object of rule key to severity that
// `imferno validate --rules-config <file>` reads. Downloads and imports go
// through the WASM `formatRulesConfig` / `parseRulesConfig`, the CLI's own
// parser. Storage wraps the profiles with a format version.

export type Severity = 'off' | 'info' | 'warn' | 'error' | 'critical';
export type Rules = Record<string, Severity>;

/** The built-in profile: the playground defaults, read-only. */
export const DEFAULT_PROFILE = 'Default';
export const STORAGE_KEY = 'imferno.playground.profiles';
export const STORE_VERSION = 1;

export interface ProfileStore {
    version: typeof STORE_VERSION;
    /** The selected profile: a key of `profiles`, or `DEFAULT_PROFILE`. */
    current: string;
    profiles: Record<string, Rules>;
}

/** The part of the Web Storage API used here. */
export type StorageLike = Pick<Storage, 'getItem' | 'setItem'>;

export function emptyStore(): ProfileStore {
    return { version: STORE_VERSION, current: DEFAULT_PROFILE, profiles: {} };
}

/** `window.localStorage` when it can be read and written, else `null`. */
export function browserStorage(): StorageLike | null {
    try {
        const s = window.localStorage;
        const probe = `${STORAGE_KEY}.probe`;
        s.setItem(probe, '1');
        s.removeItem(probe);
        return s;
    } catch {
        return null;
    }
}

/**
 * The stored profiles. `persistent` is false when there is no storage, or
 * when it holds profiles of another format version (left untouched: saving
 * then stays in this session only).
 */
export function loadStore(storage: StorageLike | null): { store: ProfileStore; persistent: boolean } {
    if (!storage) return { store: emptyStore(), persistent: false };
    let raw: string | null;
    try {
        raw = storage.getItem(STORAGE_KEY);
    } catch {
        return { store: emptyStore(), persistent: false };
    }
    if (raw === null) return { store: emptyStore(), persistent: true };
    try {
        const parsed = JSON.parse(raw) as Partial<ProfileStore>;
        if (parsed.version !== STORE_VERSION || typeof parsed.profiles !== 'object' || parsed.profiles === null) {
            return { store: emptyStore(), persistent: false };
        }
        const profiles = parsed.profiles as Record<string, Rules>;
        const current =
            typeof parsed.current === 'string' && parsed.current in profiles ? parsed.current : DEFAULT_PROFILE;
        return { store: { version: STORE_VERSION, current, profiles }, persistent: true };
    } catch {
        return { store: emptyStore(), persistent: false };
    }
}

/** Write the profiles; false when the storage refuses (full, blocked). */
export function saveStore(storage: StorageLike | null, store: ProfileStore): boolean {
    if (!storage) return false;
    try {
        storage.setItem(STORAGE_KEY, JSON.stringify(store));
        return true;
    } catch {
        return false;
    }
}

/** Why `name` cannot name a new profile, or `null` when it can. */
export function nameProblem(name: string): string | null {
    const n = name.trim();
    if (!n) return 'A profile needs a name.';
    if (n.toLowerCase() === DEFAULT_PROFILE.toLowerCase()) return `“${DEFAULT_PROFILE}” is the built-in profile.`;
    if (n.length > 60) return 'Keep the name under 60 characters.';
    return null;
}

/** File name for a profile download: `<name>.imferno.json`. */
export function profileFileName(name: string): string {
    const slug = name
        .trim()
        .replace(/[^\p{L}\p{N}._-]+/gu, '-')
        .replace(/^-+|-+$/g, '');
    return `${slug || 'profile'}.imferno.json`;
}

/** A profile name from an imported file's name. */
export function nameFromFileName(file: string): string {
    return file.replace(/\.imferno\.json$|\.json$/i, '').trim();
}

export function sameRules(a: Rules, b: Rules): boolean {
    const ka = Object.keys(a);
    return ka.length === Object.keys(b).length && ka.every((k) => a[k] === b[k]);
}
