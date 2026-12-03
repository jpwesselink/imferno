import { useEffect, useState } from 'react';
import ImfPlayground from './ImfPlayground';
import { loadWasm } from './wasmLoader';
import { base } from './base';
import { CoverageLegend, StandardsTable } from './StandardsTable';
import './Homepage.css';

const SNIPPETS: { id: string; label: string; code: string }[] = [
    {
        id: 'cli',
        label: 'CLI',
        code: `npx imferno@latest validate ./my-package`,
    },
    {
        id: 'node',
        label: 'Node.js',
        code: `npm install @imferno/node

import { validatePath } from '@imferno/node';

const result = validatePath('./my-package');
console.log(result.validation.is_compliant);`,
    },
    {
        id: 'wasm',
        label: 'WASM',
        code: `npm install @imferno/wasm

import { validate } from '@imferno/wasm';

// file name -> XML text
const result = await validate({ 'ASSETMAP.xml': assetMap, 'PKL.xml': pkl, 'CPL.xml': cpl });
console.log(result.validation.is_compliant);`,
    },
    {
        id: 'rust',
        label: 'Rust',
        code: `cargo add imferno-core

use imferno_core::package::{read_dir, validate, ValidationOptions};

let result = validate(read_dir("./my-package")?, &ValidationOptions::default());
println!("{}", result.validation.is_compliant);`,
    },
];

function CodeTabs() {
    const [active, setActive] = useState(SNIPPETS[0].id);
    const current = SNIPPETS.find((s) => s.id === active) ?? SNIPPETS[0];
    return (
        <div className="code-tabs">
            <div className="code-tabs-bar" role="tablist" aria-label="Ways to use imferno">
                {SNIPPETS.map((s) => (
                    <button
                        key={s.id}
                        type="button"
                        role="tab"
                        aria-selected={s.id === active}
                        className={s.id === active ? 'code-tab active' : 'code-tab'}
                        onClick={() => setActive(s.id)}
                    >
                        {s.label}
                    </button>
                ))}
            </div>
            <pre className="code-tabs-body" role="tabpanel"><code>{current.code}</code></pre>
        </div>
    );
}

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
        <p className="hero-subtitle">
          <strong>
            IMF package validation against{' '}
            <a href="https://www.smpte.org/standards/st2067" className="hero-link">SMPTE ST 2067</a> — edition by edition.
          </strong>
        </p>
        <p className="hero-links">
          <a href={`${base}reference/standards`}>Explore the standards →</a>
          <span aria-hidden="true"> · </span>
          <a href={`${base}guide/config#profiles-in-the-playground`}>Configure validation →</a>
        </p>
        <p className="hero-desc">Runs locally in your browser. <strong>Your files never leave your device.</strong></p>
        <p className="hero-try">
          Try it instantly: <code className="icode">npx imferno</code>
        </p>
        <p className="hero-desc">
          Also available as a <a href={`${base}reference/cli`}>CLI</a>, <a href={`${base}reference/rust`}>Rust crate</a>, and{' '}
          <a href={`${base}reference/node`}>Node.js</a>/<a href={`${base}reference/wasm`}>WASM package</a>.
        </p>
      </section>

      {/* Check a package */}
      <section id="playground" className="section">
        <ImfPlayground />
        <p className="eng-line">
          <code className="icode">npx imferno@latest validate ./my-package</code>
          <span className="eng-links">
            <a href={`${base}reference/rust`}>Rust</a> · <a href={`${base}reference/node`}>Node</a> ·{' '}
            <a href={`${base}reference/wasm`}>WASM</a> · <a href={`${base}reference/cli`}>CLI</a>
          </span>
        </p>
      </section>

      {/* Use it in your pipeline */}
      <section className="section">
        <h2 className="section-title">Use it in your pipeline</h2>
        <CodeTabs />
        <ul className="facts">
          <li>Each finding names the rule, the spec edition and the clause, for example <code className="icode">ST2067-3:2016:7.2/SegmentDuration</code>. See <a href={`${base}guide/validation`}>validation</a>.</li>
          <li>Strict by default. Every rule can be set per edition to off, info, warn, error or critical. See <a href={`${base}guide/config`}>rule settings</a>.</li>
          <li>Typed output for Rust and TypeScript, plus JSON Schema and SARIF.</li>
          <li>The site has no analytics, cookies or trackers. See <a href={`${base}guide/privacy`}>privacy</a>.</li>
        </ul>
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
