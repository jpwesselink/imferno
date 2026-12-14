import { base } from './base';
import './Ecosystem.css';

// How the packages relate: one Rust engine, three ways to run it, and one
// schema for what they all emit. Boxes are HTML so the text stays readable
// at any width; the connector is an SVG that stretches with the row.

interface Target {
  name: string;
  kind: string;
  what: string;
  install: string;
  href: string;
}

const targets: Target[] = [
  {
    name: 'imferno',
    kind: 'CLI',
    what: 'Prebuilt binaries for Linux, macOS and Windows.',
    install: 'npx imferno validate ./pkg',
    href: 'reference/cli',
  },
  {
    name: '@imferno/node',
    kind: 'Node.js',
    what: 'Native bindings (NAPI), in-process, with filesystem and S3.',
    install: 'npm install @imferno/node',
    href: 'reference/node',
  },
  {
    name: '@imferno/wasm',
    kind: 'WebAssembly',
    what: 'Browser, edge and bundlers. You pass the files in.',
    install: 'npm install @imferno/wasm',
    href: 'reference/wasm',
  },
];

export function Ecosystem() {
  return (
    <figure className="eco" aria-label="How the imferno packages relate">
      <a className="eco-box eco-core" href={`${base}reference/rust`}>
        <span className="eco-kind">Rust crate · the engine</span>
        <span className="eco-name">imferno-core</span>
        <span className="eco-what">
          Parses, validates and reports. Rust code calls it directly.
        </span>
        <code className="eco-install">cargo add imferno-core</code>
      </a>

      <div className="eco-stem" aria-hidden="true">
        <span>built from the same code</span>
      </div>
      <svg
        className="eco-links"
        viewBox="0 0 600 24"
        preserveAspectRatio="none"
        aria-hidden="true"
      >
        <path d="M300 0 V8 M100 8 H500 M100 8 V24 M300 8 V24 M500 8 V24" />
      </svg>

      <div className="eco-row">
        {targets.map((t) => (
          <a key={t.name} className="eco-box" href={`${base}${t.href}`}>
            <span className="eco-kind">{t.kind}</span>
            <span className="eco-name">{t.name}</span>
            <span className="eco-what">{t.what}</span>
            <code className="eco-install">{t.install}</code>
          </a>
        ))}
      </div>

      <div className="eco-schema">
        <span className="eco-name">@imferno/schema</span>
        <span className="eco-what">
          JSON Schema for the reports all of them emit, so you can check
          imferno&apos;s output without depending on any of them.
        </span>
      </div>
    </figure>
  );
}

export default Ecosystem;
