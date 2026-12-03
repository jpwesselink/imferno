// The standards table of the standards page and the homepage, and the
// counting table, from components/standards.json (written by
// `cargo xtask generate-docs`).
import { Fragment } from 'react';
import { base } from './base';
import standards from './standards.json';
import './StandardsTable.css';

/** Shall or should requirements of one edition. */
type Counts = {
  covered: number;
  checkable: number;
  byRules: number;
  bySchema: number;
  notCovered: number;
  nmc: number;
  /** Covered, not covered and not machine-checkable. */
  listed: number;
  notApplicable: number;
};

type EditionCoverage = {
  edition: string;
  /** The edition's section of the standard's page, relative to the site base. */
  link: string;
  shall: Counts;
  should: Counts;
  /**
   * Standards this edition makes apply ("ST 2067-20:2013" via §4.1): the
   * requirements they bring in, which the edition's own count holds once.
   */
  incorporated: { doc: string; clause: string; covered: number; checkable: number }[];
};

type StandardRow = {
  doc: string;
  /** Title on the cover of the document. */
  title: string;
  /** Number and short name, as the standard's page is titled. */
  pageTitle: string;
  editions: string;
  status: string;
  /** The standard's page, relative to the site base. */
  link: string;
  /** Position in the counting table, for a standard with a requirement list. */
  counting?: number;
  coverage?: EditionCoverage[];
};

const rows = standards as StandardRow[];

const pct = (n: number, of: number) => `${of ? (100 * n) / of : 0}%`;

/** Covered and not covered of the checkable requirements: a bar and the numbers. */
function Score({ c, what, edition }: { c: Counts; what: string; edition: string }) {
  if (c.checkable === 0) {
    return <span className="stdt-num stdt-muted">—</span>;
  }
  const label =
    `${edition} edition, ${what}: ${c.covered} of ${c.checkable} checkable requirements covered, ` +
    `${c.notCovered} not covered`;
  return (
    <span className="stdt-score" title={label}>
      <span className="stdt-bar" role="img" aria-label={label}>
        <span className="stdt-checked" style={{ width: pct(c.covered, c.checkable) }} />
        <span className="stdt-open" style={{ width: pct(c.notCovered, c.checkable) }} />
      </span>
      <span className="stdt-num" aria-hidden="true">
        {c.covered} / {c.checkable}
      </span>
    </span>
  );
}

/** Not machine-checkable shall and should requirements, of all listed ones. */
function NotCheckable({ e }: { e: EditionCoverage }) {
  const n = e.shall.nmc + e.should.nmc;
  const listed = e.shall.listed + e.should.listed;
  const label =
    `${e.edition} edition: ${n} of ${listed} requirements not machine-checkable ` +
    `(${e.shall.nmc} shall, ${e.should.nmc} should)`;
  return (
    <span className="stdt-score" title={label}>
      <span className="stdt-bar" role="img" aria-label={label}>
        <span className="stdt-nmc" style={{ width: pct(n, listed) }} />
      </span>
      <span className="stdt-num" aria-hidden="true">
        {n}
      </span>
    </span>
  );
}

function Status({ status, home }: { status: string; home: boolean }) {
  const kind = status === 'Complete' ? 'done' : status === 'Not checked' ? 'none' : 'partial';
  return <span className={`${home ? 'badge' : 'stdt-badge'} ${kind}`}>{status}</span>;
}

/** What the colors of the bars mean. */
export function CoverageLegend() {
  return (
    <ul className="stdt-legend">
      <li>
        <span className="stdt-swatch stdt-checked" /> Covered
      </li>
      <li>
        <span className="stdt-swatch stdt-open" /> Not covered
      </li>
      <li>
        <span className="stdt-swatch stdt-nmc" /> Not machine-checkable (n/m*)
      </li>
    </ul>
  );
}

/**
 * Every standard imferno checks, with one line per edition: the shall and
 * should requirements covered of the checkable ones, and how many cannot be
 * checked by software. `home` adds the title and uses the homepage's style.
 */
export function StandardsTable({ variant = 'page' }: { variant?: 'page' | 'home' }) {
  const home = variant === 'home';
  const table = (
    <table className={home ? 'std-table stdt' : 'stdt'}>
      <thead>
        <tr>
          <th>Standard</th>
          {home && <th className="col-title">Title</th>}
          <th>Editions</th>
          <th>Shall (covered / checkable)</th>
          <th>Should (covered / checkable)</th>
          <th>
            Not checkable (<abbr title="not machine-checkable">n/m</abbr>*)
          </th>
        </tr>
      </thead>
      <tbody>
        {rows.map((s) => {
          const name = (
            <a className={home ? 'std-doc' : 'rp-link'} href={`${base}${s.link}`}>
              {home ? s.doc : s.pageTitle}
            </a>
          );
          const title = s.title.replace(/^Interoperable Master Format — /, '');
          const editions = s.coverage ?? [];
          if (editions.length === 0) {
            return (
              <tr key={s.doc}>
                <td className="nowrap">{name}</td>
                {home && <td className="col-title">{title}</td>}
                <td>{s.editions || '—'}</td>
                <td colSpan={3}>
                  <Status status={s.status} home={home} />
                </td>
              </tr>
            );
          }
          return (
            <Fragment key={s.doc}>
              {editions.map((e, i) => (
                <tr key={e.edition} className={i > 0 ? 'stdt-more' : undefined}>
                  {i === 0 && (
                    <>
                      <td className="nowrap" rowSpan={editions.length}>
                        {name}
                      </td>
                      {home && (
                        <td className="col-title" rowSpan={editions.length}>
                          {title}
                        </td>
                      )}
                    </>
                  )}
                  <td className="nowrap">
                    <a className={home ? 'std-doc' : 'rp-link'} href={`${base}${e.link}`}>
                      {e.edition}
                    </a>
                  </td>
                  <td>
                    <Score c={e.shall} what="shall" edition={e.edition} />
                    {e.incorporated.map((inc) => (
                      <div
                        key={inc.doc}
                        className="stdt-inc"
                        title={`${e.edition} edition makes ${inc.doc} apply (§${inc.clause}): ${inc.covered} of its ${inc.checkable} checkable requirements covered`}
                      >
                        + {inc.doc} {inc.covered} / {inc.checkable}
                      </div>
                    ))}
                  </td>
                  <td>
                    <Score c={e.should} what="should" edition={e.edition} />
                  </td>
                  <td>
                    <NotCheckable e={e} />
                  </td>
                </tr>
              ))}
            </Fragment>
          );
        })}
      </tbody>
    </table>
  );
  return home ? (
    <div className="table-wrap">{table}</div>
  ) : (
    <div className="rp-table-scroll-container rp-scrollbar">{table}</div>
  );
}

const counted = rows
  .filter((s) => s.counting !== undefined)
  .sort((a, b) => (a.counting ?? 0) - (b.counting ?? 0));

/** The standards with a requirement list: "ST 2067-2, ST 2067-3 and ST 2067-5". */
export function CoveredStandards() {
  const docs = counted.map((s) => s.doc);
  const last = docs.pop();
  return <>{docs.length ? `${docs.join(', ')} and ${last}` : last}</>;
}

/** Per standard and edition, how its requirements are counted. */
export function CountingTable() {
  const head = [
    'Standard',
    'Edition',
    'Shall',
    'Covered',
    'Covered (schema)',
    'Not covered',
    'Not machine-checkable (n/m*)',
    'Covered of checkable',
    'Should: covered of checkable',
  ];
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
        <tbody>
          {counted.flatMap((s) =>
            (s.coverage ?? []).map((e) => (
              <tr key={`${s.doc} ${e.edition}`}>
                <td>
                  <a className="rp-link" href={`${base}${s.link}`}>
                    {s.doc}
                  </a>
                </td>
                <td>{e.edition}</td>
                <td>{e.shall.listed}</td>
                <td>{e.shall.byRules}</td>
                <td>{e.shall.bySchema}</td>
                <td>{e.shall.notCovered}</td>
                <td>{e.shall.nmc}</td>
                <td>
                  {e.shall.covered} of {e.shall.checkable}
                </td>
                <td>
                  {e.should.covered} of {e.should.checkable}
                </td>
              </tr>
            )),
          )}
        </tbody>
      </table>
    </div>
  );
}
