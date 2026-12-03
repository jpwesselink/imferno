// Run: cd docs && npm test   (node --test, TypeScript via type stripping)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
    DEFAULT_PROFILE,
    STORAGE_KEY,
    loadStore,
    nameFromFileName,
    nameProblem,
    profileFileName,
    sameRules,
    saveStore,
    type StorageLike,
} from './profiles.ts';

function memoryStorage(): StorageLike & { data: Map<string, string> } {
    const data = new Map<string, string>();
    return {
        data,
        getItem: (k) => data.get(k) ?? null,
        setItem: (k, v) => void data.set(k, v),
    };
}

test('profiles persist across loads, with a format version', () => {
    const storage = memoryStorage();
    const first = loadStore(storage);
    assert.equal(first.persistent, true);
    assert.equal(first.store.current, DEFAULT_PROFILE);

    const store = { ...first.store, current: 'Strict', profiles: { Strict: { FileNotFound: 'error' as const } } };
    assert.equal(saveStore(storage, store), true);
    assert.equal(JSON.parse(storage.data.get(STORAGE_KEY)!).version, 1);

    const again = loadStore(storage);
    assert.equal(again.persistent, true);
    assert.equal(again.store.current, 'Strict');
    assert.deepEqual(again.store.profiles, { Strict: { FileNotFound: 'error' } });
});

test('without storage, profiles live for the session only', () => {
    const { store, persistent } = loadStore(null);
    assert.equal(persistent, false);
    assert.equal(saveStore(null, store), false);

    const throwing: StorageLike = {
        getItem: () => {
            throw new Error('blocked');
        },
        setItem: () => {
            throw new Error('quota');
        },
    };
    assert.equal(loadStore(throwing).persistent, false);
    assert.equal(saveStore(throwing, store), false);
});

test('unreadable or other-version storage is left alone', () => {
    for (const raw of ['not json', '{"version":2,"current":"x","profiles":{}}', '{"version":1}']) {
        const storage = memoryStorage();
        storage.setItem(STORAGE_KEY, raw);
        const { store, persistent } = loadStore(storage);
        assert.equal(persistent, false, raw);
        assert.deepEqual(store.profiles, {}, raw);
    }
});

test('a selected profile that is gone falls back to Default', () => {
    const storage = memoryStorage();
    storage.setItem(STORAGE_KEY, JSON.stringify({ version: 1, current: 'Gone', profiles: {} }));
    assert.equal(loadStore(storage).store.current, DEFAULT_PROFILE);
});

test('names and file names', () => {
    assert.equal(nameProblem('  '), 'A profile needs a name.');
    assert.match(nameProblem('default')!, /built-in/);
    assert.equal(nameProblem('Strict delivery'), null);
    assert.equal(profileFileName('Strict delivery'), 'Strict-delivery.imferno.json');
    assert.equal(profileFileName('///'), 'profile.imferno.json');
    assert.equal(nameFromFileName('Strict-delivery.imferno.json'), 'Strict-delivery');
    assert.equal(nameFromFileName('rules.json'), 'rules');
    assert.equal(sameRules({ a: 'off' }, { a: 'off' }), true);
    assert.equal(sameRules({ a: 'off' }, { a: 'warn' }), false);
    assert.equal(sameRules({ a: 'off' }, {}), false);
});
