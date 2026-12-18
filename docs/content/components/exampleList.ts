// The list of the example picker: the examples of
// corpus/recipes/examples.json, grouped and named for a <select>.

export interface Example {
    /** The case name: the path of its recipe under corpus/recipes, e.g. `presets/app2e2020-base`. */
    name: string;
    title: string;
    kind: 'preset' | 'mutation';
    standard: string;
    /** What the package is and, for a fault, what was changed. */
    description?: string;
    /** A fault: the catalogue text of the rule it breaks (the option's tooltip). */
    rule?: string;
    /** A fault: the case name of the package it changes one thing of. */
    base?: string;
    /** The finding the example adds, and the codes that come with it by necessity. */
    expected: { code: string; severity: string; also?: string[] } | null;
}

/** `ST 2067-2:2020` → [2067, 2, 2020]: the order of the groups. */
function numbers(text: string): number[] {
    return (text.match(/\d+/g) ?? []).map(Number);
}

function byNumber(a: string, b: string): number {
    const x = numbers(a);
    const y = numbers(b);
    for (let i = 0; i < Math.max(x.length, y.length); i++) {
        const d = (x[i] ?? -1) - (y[i] ?? -1);
        if (d !== 0) return d;
    }
    return a < b ? -1 : a > b ? 1 : 0;
}

/** `ST2067-2:2020:6.3.1/MainImageEditRateMismatch` → `6.3.1/MainImageEditRateMismatch`. */
export function clauseOf(code: string): string {
    return code.split(':').slice(2).join(':');
}

/** Clauses in document order: `5.1.1` < `5.1.5` < `5.2.5` < `10.1`; an annex (`C`) after the numbered clauses. */
export function byClause(a: string, b: string): number {
    const x = a.split('/')[0].split('.');
    const y = b.split('/')[0].split('.');
    for (let i = 0; i < Math.max(x.length, y.length); i++) {
        if (x[i] === undefined) return -1;
        if (y[i] === undefined) return 1;
        const m = /^\d+$/.test(x[i]);
        const n = /^\d+$/.test(y[i]);
        const d = m && n ? Number(x[i]) - Number(y[i]) : m !== n ? (m ? -1 : 1) : x[i].localeCompare(y[i]);
        if (d !== 0) return d;
    }
    return 0;
}

/** `App #2E 2020` → [`App #2E`, `2020`]: the application and its edition. */
function application(standard: string): [string, string] {
    const m = /^(.*?)\s*(\d{4}\b.*)$/.exec(standard);
    return m ? [m[1], m[2]] : [standard, ''];
}

/** Valid packages by application, then edition. */
export function byApplication(a: Example, b: Example): number {
    const [x, ex] = application(a.standard);
    const [y, ey] = application(b.standard);
    return x.localeCompare(y, 'en', { numeric: true }) || ex.localeCompare(ey, 'en', { numeric: true });
}

/**
 * The groups of the list: the valid packages, then the packages with one
 * fault, one group per standard and edition of the rule, in number order.
 * The valid packages are in order of application and edition; the faults
 * of a group in order of the clause of their rule.
 */
export function groupExamples(examples: Example[]): Array<{ label: string; items: Example[] }> {
    const faults = new Map<string, Example[]>();
    for (const e of examples) {
        if (e.kind !== 'mutation') continue;
        if (!faults.has(e.standard)) faults.set(e.standard, []);
        faults.get(e.standard)!.push(e);
    }
    return [
        { label: 'Valid packages', items: examples.filter((e) => e.kind === 'preset').sort(byApplication) },
        ...[...faults.keys()].sort(byNumber).map((standard) => ({
            label: `One fault · ${standard}`,
            items: faults
                .get(standard)!
                .sort((a, b) => byClause(clauseOf(a.expected!.code), clauseOf(b.expected!.code))),
        })),
    ];
}

/** The text of an example in the list; a fault names its rule's clause and code. */
export function optionText(e: Example): string {
    if (!e.expected) return `${e.standard}: ${e.title}`;
    return `${e.title} (${clauseOf(e.expected.code)})`;
}
