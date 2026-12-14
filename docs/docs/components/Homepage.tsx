import { useEffect } from 'react';
import ImfPlayground from './ImfPlayground';
import { loadWasm } from './wasmLoader';
import { base } from './base';
import { CoverageLegend, StandardsTable } from './StandardsTable';
import './Homepage.css';

export default function Homepage() {
  // Load the validator on mount (browser only, skipped during SSR).
  useEffect(() => {
    loadWasm();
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
        <p className="hero-subtitle"><a href="https://www.smpte.org/standards/st2067" className="hero-link">SMPTE ST-2067</a><br />for Rust and JavaScript.</p>
        <p className="hero-desc">
          Parse, validate, and inspect IMF packages with native Node.js bindings
          and a WebAssembly target for the browser.
        </p>
      </section>

      {/* Feature cards */}
      <section className="section">
        <div className="card-grid five">
          <a className="feat-card" href={`${base}reference/standards`}>
            <h3>Broad standards coverage</h3>
            <p>Checks Asset Maps, Packing Lists, CPLs and MXF Track Files against SMPTE ST 2067 and the standards it cites, edition by edition. The table below shows what is checked.</p>
          </a>
          <a className="feat-card" href={`${base}guide/quick-start`}>
            <h3>Built for integration</h3>
            <p>One Rust engine, used as a Rust crate, a command-line tool, a Node.js module or a WebAssembly module.</p>
          </a>
          <a className="feat-card" href={`${base}reference/cli`}>
            <h3>Instantly accessible</h3>
            <p><code className="icode">npx imferno validate ./my-package</code> runs it without installing anything.</p>
          </a>
          <a className="feat-card" href={`${base}guide/testing`}>
            <h3>Verifiable correctness</h3>
            <p>Each rule names the edition and clause it checks. Tests build packages with one known fault each and confirm the rule reports it, and the same recipe always gives the same package.</p>
          </a>
          <a className="feat-card" href={`${base}guide/privacy`}>
            <h3>Privacy by design</h3>
            <p>Validation runs on your own machine. In the browser, the package is read locally and nothing is uploaded.</p>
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
            <p className="gs-desc">ESM module powered by WebAssembly, for the browser or a bundler. No filesystem access: you pass the package files in.</p>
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
          Requirements covered per standard and edition. The{' '}
          <a href={`${base}reference/standards`}>standards pages</a> list what is and is not checked.
          These numbers say how much of a standard imferno checks; they do not certify that a
          package complies with it.
        </p>
        <p className="std-legend">
          Per edition: shall and should requirements covered, of those that can be checked from
          the files. Partly means some of a requirement is checked; those are not counted as
          covered. A line starting with + is a standard that edition makes apply, with its own
          score; in the edition's own score, each requirement that makes it apply counts as one.
        </p>
        <CoverageLegend />
        <p className="std-legend cov-footnote">
          * n/m = not machine-checkable: requirements no software can check from the delivered
          files, such as what free text means or who the audience is. They are shown but not
          counted in the checkable total.
        </p>
        <StandardsTable variant="home" />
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
