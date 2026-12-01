import { useEffect } from 'react';
import ImfPlayground from './ImfPlayground';
import { base } from './base';
import standards from './standards.json';
import './Homepage.css';

declare global {
  interface Window {
    __imfWasm?: any;
    __imfWasmError?: string;
  }
}


export default function Homepage() {
  // Load WASM module on mount (browser only — skip during SSR)
  useEffect(() => {
    if (typeof window === 'undefined' || typeof document === 'undefined') return;
    if (window.__imfWasm) return;
    const script = document.createElement('script');
    script.type = 'module';
    script.textContent = `
      try {
        const mod = await import('${base}wasm/imferno_wasm.js?v=${Date.now()}');
        await mod.default('${base}wasm/imferno_wasm_bg.wasm?v=${Date.now()}');
        window.__imfWasm = mod;
      } catch (e) {
        window.__imfWasmError = String(e);
      }
      window.dispatchEvent(new CustomEvent('imf-wasm-ready'));
    `;
    document.head.appendChild(script);
  }, []);

  // Rspress's nav uses client-side routing — navigating to `/#playground`
  // changes the URL but doesn't trigger the browser's default
  // scroll-to-fragment. Handle it manually: on mount and on every
  // hashchange, if a fragment is present scroll to the matching id.
  // We give layout a tick to settle (lazy-loaded WASM playground card)
  // before scrolling.
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const scrollToHash = () => {
      const hash = window.location.hash;
      if (!hash || hash.length < 2) return;
      const el = document.getElementById(hash.slice(1));
      if (el) {
        requestAnimationFrame(() => {
          el.scrollIntoView({ behavior: 'smooth', block: 'start' });
        });
      }
    };
    scrollToHash();
    window.addEventListener('hashchange', scrollToHash);
    return () => window.removeEventListener('hashchange', scrollToHash);
  }, []);

  return (
    <div className="homepage">
      {/* Hero */}
      <section className="hero-section">
        <h1 className="hero-title">imferno</h1>
        <p className="hero-subtitle"><a href="https://www.smpte.org/standards/st2067" className="hero-link">SMPTE ST 2067</a><br />for Rust and JavaScript.</p>
        <p className="hero-desc">
          Parse and validate IMF packages.
          CLI, Rust, Node.js, and WebAssembly for the browser.
        </p>
      </section>

      {/* Feature cards */}
      <section className="section">
        <div className="card-grid four">
          <a className="feat-card" href={`${base}reference/wasm`}>
            <h3>Validates locally</h3>
            <p>The WebAssembly build validates entirely in the browser. Nothing is uploaded: there is no server and no log of anyone's titles.</p>
          </a>
          <a className="feat-card" href={`${base}guide/config`}>
            <h3>Strict, and yours to tune</h3>
            <p>Strict to the SMPTE text by default. Requirements differ per company, so every rule can be set per spec edition to <code className="icode">off</code>, <code className="icode">info</code>, <code className="icode">warn</code>, <code className="icode">error</code> or <code className="icode">critical</code>.</p>
          </a>
          <a className="feat-card" href={`${base}reference/node`}>
            <h3>Typed output</h3>
            <p>Every result is typed — Rust, TypeScript, JSON Schema and SARIF. Build your own checks on top of the output without depending on imferno.</p>
          </a>
          <a className="feat-card" href={`${base}guide/validation`}>
            <h3>Findings you can act on</h3>
            <p>Each finding names the rule, the spec edition and the clause it was checked against — <code className="icode">ST2067-3:2016:7.2/SegmentDuration</code> — so you know exactly what to fix.</p>
          </a>
        </div>
      </section>

      {/* Get started */}
      <section className="section">
        <div className="card-grid two">
          <a className="get-started-card" href={`${base}reference/cli`}>
            <div className="gs-header"><span className="gs-icon">$</span><span className="gs-label">npx</span></div>
            <p className="gs-desc">No global install needed. Run the latest version directly.</p>
            <div className="codeblock">
              <code>npx imferno@latest validate ./my-package</code>
            </div>
          </a>
          <a className="get-started-card" href={`${base}reference/rust`}>
            <div className="gs-header"><span className="gs-icon">🦀</span><span className="gs-label">Rust</span></div>
            <p className="gs-desc">Install the native Rust binary. Offline, no runtime.</p>
            <div className="codeblock">
              <code>cargo install imferno</code>
              <code className="dim">imferno validate ./my-package</code>
            </div>
          </a>
          <a className="get-started-card" href={`${base}reference/node`}>
            <div className="gs-header"><span className="gs-icon">📦</span><span className="gs-label">Node.js</span></div>
            <p className="gs-desc">Native bindings for server-side pipelines and automation.</p>
            <div className="codeblock">
              <code>npm install @imferno/node</code>
            </div>
          </a>
          <a className="get-started-card" href={`${base}reference/wasm`}>
            <div className="gs-header"><span className="gs-icon">🌐</span><span className="gs-label">WASM</span></div>
            <p className="gs-desc">ESM module powered by WebAssembly. Use it in any browser or bundler.</p>
            <div className="codeblock">
              <code>npm install @imferno/wasm</code>
            </div>
          </a>
        </div>
      </section>

      {/* IMF Playground */}
      <section id="playground" className="section">
        <ImfPlayground />
      </section>

      {/* Standards coverage */}
      <section className="section">
        <h2 className="section-title">Standards coverage</h2>
        <p className="section-subtitle">
          What imferno checks, per standard. Most rows are partial: the{' '}
          <a href={`${base}reference/standards`}>full table</a> says what is and is not checked.
        </p>
        <div className="table-wrap">
          <table className="std-table">
            <thead>
              <tr><th>Standard</th><th className="col-title">Title</th><th>Editions</th><th>Status</th></tr>
            </thead>
            <tbody>
              {standards.map((s) => (
                <tr key={s.doc}>
                  <td className="nowrap">{s.doc}</td>
                  <td className="col-title">{s.title.replace(/^Interoperable Master Format — /, '')}</td>
                  <td>{s.editions || '—'}</td>
                  <td className="nowrap">
                    <span className={`badge ${s.status === 'Complete' ? 'done' : s.status === 'Not checked' ? 'none' : 'partial'}`}>
                      {s.status}
                    </span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      {/* Sponsor */}
      <section className="section" style={{ textAlign: 'center', paddingBottom: '4rem' }}>
        <p className="sponsor-text">
          If imferno is useful to your workflow, consider{' '}
          <a href="https://github.com/sponsors/jpwesselink" className="sponsor-link">sponsoring the project</a>.
        </p>
      </section>
    </div>
  );
}
