import { base } from './base';
import './Ecosystem.css';

// How the packages relate: one Rust engine, three ways to run it, and one
// schema for what they all emit. Boxes are HTML so the text stays readable
// at any width, and only the package name is a link, so the page's Markdown
// copy reads as separate lines. The link's ::after covers the whole box.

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
      <div className="eco-box eco-core">
        <p className="eco-kind">Rust crate · the engine</p>
        <p className="eco-name">
          <a href={`${base}reference/rust`}>imferno-core</a>
        </p>
        <p className="eco-what">
          Parses, validates and reports. Rust code calls it directly.
        </p>
        <p className="eco-install">
          <code>cargo add imferno-core</code>
        </p>
      </div>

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
          <div key={t.name} className="eco-box">
            <p className="eco-kind">{t.kind}</p>
            <p className="eco-name">
              <a href={`${base}${t.href}`}>{t.name}</a>
            </p>
            <p className="eco-what">{t.what}</p>
            <p className="eco-install">
              <code>{t.install}</code>
            </p>
          </div>
        ))}
      </div>

      <div className="eco-schema">
        <p className="eco-name">@imferno/schema</p>
        <p className="eco-what">
          JSON Schema for the reports all of them emit, so you can check
          imferno&apos;s output without depending on any of them.
        </p>
      </div>
    </figure>
  );
}

export default Ecosystem;
