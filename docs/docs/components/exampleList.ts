// The list of the example picker: the examples of
// corpus/recipes/examples.json, grouped and named for a <select>.

export interface Example {
    id: string;
    title: string;
    kind: 'preset' | 'mutation';
    standard: string;
    description?: string;
    expected: { code: string; severity: string } | null;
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

/**
 * The groups of the list: the valid packages, then the packages with one
 * fault, one group per standard and edition of the rule, in number order.
 */
export function groupExamples(examples: Example[]): Array<{ label: string; items: Example[] }> {
    const faults = new Map<string, Example[]>();
    for (const e of examples) {
        if (e.kind !== 'mutation') continue;
        if (!faults.has(e.standard)) faults.set(e.standard, []);
        faults.get(e.standard)!.push(e);
    }
    return [
        { label: 'Valid packages', items: examples.filter((e) => e.kind === 'preset') },
        ...[...faults.keys()].sort(byNumber).map((standard) => ({
            label: `One fault · ${standard}`,
            items: faults.get(standard)!,
        })),
    ];
}

/** The text of an example in the list; a fault names its rule's clause and code. */
export function optionText(e: Example): string {
    if (!e.expected) return `${e.standard}: ${e.title}`;
    return `${e.title} (${clauseOf(e.expected.code)})`;
}
