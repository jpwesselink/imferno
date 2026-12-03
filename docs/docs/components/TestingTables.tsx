// The tables of the testing guide, from components/testing.json (written
// by `cargo xtask generate-docs`). The text is in guide/testing.mdx.
import { Fragment, type ReactNode } from 'react';
import { base } from './base';
import { Html } from './StandardPage';
import t from './testing.json';

function Table({ head, children }: { head: string[]; children: ReactNode }) {
  return (
    <div className="rp-table-scroll-container rp-scrollbar">
      <table>
        <thead>
          <tr>
            {head.map((h) => (
              <th key={h}>{h}</th>
            ))}
          </tr>
        </thead>
        <tbody>{children}</tbody>
      </table>
    </div>
  );
}

/** Names as code, separated by commas. */
export function CodeList({ names }: { names: string[] }) {
  return (
    <>
      {names.map((n, i) => (
        <Fragment key={n}>
          {i > 0 && ', '}
          <code>{n}</code>
        </Fragment>
      ))}
    </>
  );
}

export function Presets() {
  return (
    <Table head={['Preset', 'Package', 'Expected']}>
      {t.presets.map((p) => (
        <tr key={p.name}>
          <td>
            <code>{p.name}</code>
          </td>
          <td>
            <Html html={p.package} />
          </td>
          <td>{p.expected}</td>
        </tr>
      ))}
    </Table>
  );
}

export function Packages() {
  return (
    <Table head={['Standard', 'Rules (per edition)', 'With a test package']}>
      {t.packages.map((p) => (
        <tr key={p.standard}>
          <td>
            <a className="rp-link" href={`${base}${p.link.replace(/^\//, '')}`}>
              {p.standard}
            </a>
          </td>
          <td>{p.codes}</td>
          <td>{p.withPackage}</td>
        </tr>
      ))}
    </Table>
  );
}

export function Hostile() {
  return (
    <Table head={['Case', 'What is hostile', 'Runs']}>
      {t.hostile.map((h) => (
        <tr key={h.name}>
          <td>
            <code>{h.name}</code>
          </td>
          <td>
            <Html html={h.what} />
          </td>
          <td>
            <Html html={h.runs} />
          </td>
        </tr>
      ))}
    </Table>
  );
}
