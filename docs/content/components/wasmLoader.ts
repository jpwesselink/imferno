import { base } from './base';

// Loads the validator (imferno-wasm) once, outside the bundler, into
// window.__imfWasm; on failure the error goes to window.__imfWasmError.
// Either way 'imf-wasm-ready' is dispatched. Call again to retry.

declare global {
    interface Window {
        // eslint-disable-next-line @typescript-eslint/no-explicit-any
        __imfWasm?: any;
        __imfWasmError?: string;
    }
}

let loading = false;

export function loadWasm() {
    if (typeof window === 'undefined' || window.__imfWasm || loading) return;
    loading = true;
    window.__imfWasmError = undefined;
    const dir = new URL(`${base}wasm/`, window.location.href).href;
    const v = Date.now();
    import(/* webpackIgnore: true */ `${dir}imferno_wasm.js?v=${v}`)
        .then(async (mod) => {
            await mod.default(`${dir}imferno_wasm_bg.wasm?v=${v}`);
            window.__imfWasm = mod;
        })
        .catch((e) => {
            window.__imfWasmError = String(e);
        })
        .finally(() => {
            loading = false;
            window.dispatchEvent(new CustomEvent('imf-wasm-ready'));
        });
}
