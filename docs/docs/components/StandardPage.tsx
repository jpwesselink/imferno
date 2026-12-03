// Tables of the standards' pages and the Rule Codes page, from the data
// `cargo xtask generate-docs` writes (components/standard-pages/*.json,
// components/codes.json). The text around them is in the MDX pages and in
// docs/templates/.
import type { ReactNode } from 'react';
import { base } from './base';
import codes from './codes.json';

/** Generated HTML of a table cell, with site links under the site base. */
export function Html({ html, as: Tag = 'span' }: { html: string; as?: 'span' | 'p' }) {
  const fixed = html
    .replace(/<a href="\//g, `<a class="rp-link" href="${base}`)
    .replace(/<a href="/g, '<a class="rp-link" href="');
  return <Tag dangerouslySetInnerHTML={{ __html: fixed }} />;
}

/** Its children when `cond` holds: lets MDX text depend on the data. */
export function When({ cond, children }: { cond: unknown; children?: ReactNode }) {
  return cond ? <>{children}</> : null;
}

/** A heading as Rspress renders one from Markdown, with its anchor link. */
export function Heading({ level, id, children }: { level: 2 | 3; id: string; children: ReactNode }) {
  const Tag = level === 2 ? 'h2' : 'h3';
  return (
    <Tag id={id} className="rp-toc-include">
      <a href={`#${id}`} className="rp-header-anchor rp-link" aria-hidden="true" tabIndex={-1}>
        #
      </a>
      {children}
    </Tag>
  );
}

/** A link to a page of the site. */
function Link({ to, children }: { to: string; children: ReactNode }) {
  const href = to.startsWith('/') ? `${base}${to.slice(1)}` : to;
  return (
    <a className="rp-link" href={href}>
      {children}
    </a>
  );
}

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

type Incorporated = { doc: string; clause: string; covered: number; checkable: number };
type EditionScore = {
  edition: string;
  covered: number;
  checkable: number;
  nmc: number;
  incorporated: Incorporated[];
};

/** The top of a standard's page: the coverage of each edition. */
export function EditionList({ coverage }: { coverage: EditionScore[] }) {
  return (
    <ul>
      {coverage.map((c) => (
        <li key={c.edition}>
          <a className="rp-link" href={`#${c.edition}`}>
            {c.edition}
          </a>
          : {c.covered} of {c.checkable} checkable covered
          {c.nmc > 0 && <> · {c.nmc} not machine-checkable</>}
          {c.incorporated.map((i) => (
            <span key={i.doc}>
              {' '}
              (+ {i.doc} via §{i.clause}: {i.covered} of {i.checkable})
            </span>
          ))}
        </li>
      ))}
    </ul>
  );
}

type ReqRow = {
  anchor: string;
  clause: string;
  n: number;
  strength: string;
  summary: string;
  status: string;
  detail: string;
  tests: string;
};

/** The requirements of one edition. */
export function RequirementTable({ rows }: { rows: ReqRow[] }) {
  return (
    <Table head={['Clause', 'Requirement', 'Status', 'Rules or reason']}>
      {rows.map((r) => (
        <tr key={r.anchor}>
          <td>
            <span id={r.anchor} className="req-clause">
              {r.clause}&nbsp;#{r.n}
            </span>
            <br />
            <span className="req-strength">{r.strength}</span>
          </td>
          <td>
            <Html html={r.summary} />
          </td>
          <td>{r.status}</td>
          <td>
            <Html html={r.detail} />
            {r.tests && (
              <>
                <br />
                <span className="req-tests-count">
                  Tests:{' '}
                  <a className="rp-link" href="#tests-per-rule">
                    {r.tests}
                  </a>
                </span>
              </>
            )}
          </td>
        </tr>
      ))}
    </Table>
  );
}

/** The document of an edition on pub.smpte.org, when there is a link. */
export function Document({ document }: { document?: { label: string; url: string } | null }) {
  if (!document) return null;
  return (
    <>
      {' '}
      The document:{' '}
      <a className="rp-link" href={document.url}>
        {document.label} on pub.smpte.org
      </a>
      .
    </>
  );
}

/** Rules that check something no requirement of an edition names. */
export function UncountedTable({ rows }: { rows: { id: string; why: string }[] }) {
  return (
    <Table head={['Rule', 'Why']}>
      {rows.map((r) => (
        <tr key={r.id}>
          <td>
            <a className="rp-link" href={`#${r.id}`}>
              <code>{r.id}</code>
            </a>
          </td>
          <td>
            <Html html={r.why} />
          </td>
        </tr>
      ))}
    </Table>
  );
}

type RuleRow = {
  code: string;
  id: string | null;
  mark: string;
  severity: string;
  reports: string;
  interpretation: string | null;
  requirements: string;
  package: { id: string; url: string } | null;
  noPackage: string | null;
};
type Rules = {
  withPackage: number;
  codes: number;
  editions: { edition: string; anchor: string | null; rows: RuleRow[] }[];
};

/** Every rule of a standard, per edition, newest first. */
export function RulesTables({ rules }: { rules: Rules }) {
  if (rules.editions.length === 0) return null;
  const { withPackage, codes } = rules;
  return (
    <>
      <p>
        Test packages: {withPackage} of {codes} {codes === 1 ? 'rule' : 'rules'}{' '}
        {withPackage === 1 ? 'has' : 'have'} a test package (counted per edition).
      </p>
      {rules.editions.map((e) => (
        <div key={e.edition || 'all'}>
          {e.anchor && (
            <Heading level={3} id={e.anchor}>
              {e.edition} rules
            </Heading>
          )}
          <Table head={['Rule', 'Severity', 'Reports', 'Requirements', 'Test package']}>
            {e.rows.map((r) => (
              <tr key={r.code}>
                <td>
                  <span id={r.code} />
                  {r.id && <span id={r.id} />}
                  <code>{r.code}</code>
                  {r.mark && <>&nbsp;{r.mark}</>}
                </td>
                <td>{r.severity}</td>
                <td>
                  <Html html={r.reports} />
                  {r.interpretation && (
                    <>
                      <br />
                      <span className="rule-note">
                        Interpretation: <Html html={r.interpretation} />
                      </span>
                    </>
                  )}
                </td>
                <td>
                  <Html html={r.requirements} />
                </td>
                <td>
                  {r.package ? (
                    <a className="rp-link" href={r.package.url}>
                      <code>{r.package.id}</code>
                    </a>
                  ) : (
                    <>
                      —
                      {r.noPackage && (
                        <>
                          <br />
                          <span className="rule-note">
                            <Html html={r.noPackage} />
                          </span>
                        </>
                      )}
                    </>
                  )}
                </td>
              </tr>
            ))}
          </Table>
        </div>
      ))}
    </>
  );
}

/** The tests of each rule the requirement rows name. */
export function TestsPerRule({ rows }: { rows: { id: string; own: boolean; tests: string[] }[] }) {
  return (
    <div className="req-tests">
      {rows.map((r) => {
        const name = r.own ? (
          <a className="rp-link" href={`#${r.id}`}>
            <code>{r.id}</code>
          </a>
        ) : (
          <code>{r.id}</code>
        );
        if (r.tests.length === 0) {
          return <p key={r.id}>{name}: no test</p>;
        }
        return (
          <details key={r.id}>
            <summary>
              {name}: {r.tests.length} {r.tests.length === 1 ? 'test' : 'tests'}
            </summary>
            {r.tests.map((t, i) => (
              <span key={t}>
                {i > 0 && <br />}
                <code>{t}</code>
              </span>
            ))}
          </details>
        );
      })}
    </div>
  );
}

/** The anchor Rspress gives a heading. */
function slug(s: string) {
  return s
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s-]/gu, '')
    .trim()
    .replace(/\s/g, '-');
}

type CodeSection = {
  title: string;
  rows: { code: string; link: string; severity: string; reports: string }[];
};

/** The Rule Codes page: every code of every standard. */
export function RuleCodes() {
  return (
    <>
      {(codes as CodeSection[]).map((s) => (
        <div key={s.title}>
          <Heading level={2} id={slug(s.title)}>
            {s.title}
          </Heading>
          <Table head={['Code', 'Severity', 'Reports']}>
            {s.rows.map((r) => (
              <tr key={r.code}>
                <td>
                  <Link to={r.link}>
                    <code>{r.code}</code>
                  </Link>
                </td>
                <td>{r.severity}</td>
                <td>
                  <Html html={r.reports} />
                </td>
              </tr>
            ))}
          </Table>
        </div>
      ))}
    </>
  );
}
