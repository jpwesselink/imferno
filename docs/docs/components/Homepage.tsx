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
        <p className="hero-subtitle">IMF validation, edition&nbsp;by&nbsp;edition.</p>
        <p className="hero-desc">
          Parse, validate, and inspect IMF packages against{' '}
          <a href="https://www.smpte.org/standards/st2067" className="hero-link">SMPTE&nbsp;ST&nbsp;2067</a>.
          <br />
          Runs locally in your browser.
          <span className="hint" tabIndex={0} role="note" aria-label="Your files never leave your device: the package is read and checked in your browser, nothing is uploaded.">
            ?
            <span className="hint-text" aria-hidden="true">Your files never leave your device: the package is read and checked in your browser, nothing is uploaded.</span>
          </span>
        </p>
        <p className="hero-forms">Rust · CLI · Node.js · WebAssembly</p>
        <p className="hero-actions">
          <a className="hero-button primary" href="#playground">Validate an IMF package →</a>
          <a className="hero-button" href="#integrate">Integrate imferno →</a>
        </p>
      </section>

      {/* Check a package */}
      <section id="playground" className="section">
        <ImfPlayground />
      </section>

      {/* Integrate */}
      <section id="integrate" className="section">
        <h2 className="section-title">Integrate imferno</h2>
        <p className="section-subtitle">Bring IMF validation into your pipeline, application, or tooling. Choose how you want to use it.</p>
        <div className="card-grid three">
          <div className="route-card">
            <h3>CLI</h3>
            <p>Validate IMF packages in scripts, CI and media workflows. Hashes are verified by default; JSON output is the full report for your automation.</p>
            <pre className="route-code"><code>npx imferno@latest validate ./my-package --format json</code></pre>
            <a href={`${base}reference/cli`}>CLI documentation →</a>
          </div>
          <div className="route-card">
            <h3>Rust</h3>
            <p>Use the parsing and validation directly in your Rust application.</p>
            <pre className="route-code"><code>{`cargo add imferno-core

let result = validate(read_dir("./my-package")?,
                      &ValidationOptions::default());`}</code></pre>
            <a href={`${base}reference/rust`}>Rust API documentation →</a>
          </div>
          <div className="route-card">
            <h3>JavaScript / TypeScript</h3>
            <p>Use it from Node.js tooling, or in the browser with the WebAssembly package.</p>
            <pre className="route-code"><code>{`npm install @imferno/node

const result = validatePath('./my-package');`}</code></pre>
            <a href={`${base}reference/node`}>Node.js documentation →</a>{' · '}
            <a href={`${base}reference/wasm`}>WebAssembly →</a>
          </div>
        </div>
        <p className="route-more">
          Every rule can be set per edition to off, info, warn, error or critical, and saved as a profile.{' '}
          <a href={`${base}guide/config`}>Configure validation →</a>
        </p>
      </section>

      {/* Standards coverage */}
      <section className="section">
        <h2 className="section-title">What it checks</h2>
        <p className="section-subtitle">
          Requirements covered per standard and edition. The{' '}
          <a href={`${base}reference/standards`}>standards pages</a> list what is and is not checked.
        </p>
        <p className="std-legend">
          Per edition: shall and should requirements covered, of those that can be checked from
          the files. A line starting with + is a standard that edition makes apply, with its own
          score; the edition counts it as one requirement.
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
