// Run: cd docs && npm test   (node --test, TypeScript via type stripping)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { groupExamples, optionText, type Example } from './exampleList.ts';

const examples: Example[] = JSON.parse(
    readFileSync(new URL('../../../corpus/recipes/examples.json', import.meta.url), 'utf-8'),
).examples;

test('every example is in exactly one group, valid packages first', () => {
    const groups = groupExamples(examples);
    assert.equal(groups[0].label, 'Valid packages');
    assert.ok(groups[0].items.every((e) => e.expected === null));
    const ids = groups.flatMap((g) => g.items.map((e) => e.id)).sort();
    assert.deepEqual(ids, examples.map((e) => e.id).sort());
});

test('the groups of faults follow the numbers of the standard and edition', () => {
    const labels = groupExamples([
        { id: 'a', title: 'A', kind: 'mutation', standard: 'ST 2067-21:2020', expected: { code: 'ST2067-21:2020:1/A', severity: 'Error' } },
        { id: 'b', title: 'B', kind: 'mutation', standard: 'ST 377-1:2011', expected: { code: 'ST377-1:2011:1/B', severity: 'Error' } },
        { id: 'c', title: 'C', kind: 'mutation', standard: 'ST 2067-2:2020', expected: { code: 'ST2067-2:2020:1/C', severity: 'Error' } },
        { id: 'd', title: 'D', kind: 'mutation', standard: 'ST 2067-2:2016', expected: { code: 'ST2067-2:2016:1/D', severity: 'Error' } },
    ]).map((g) => g.label);
    assert.deepEqual(labels, [
        'Valid packages',
        'One fault · ST 377-1:2011',
        'One fault · ST 2067-2:2016',
        'One fault · ST 2067-2:2020',
        'One fault · ST 2067-21:2020',
    ]);
});

test('a fault names the clause and code of its rule', () => {
    const e: Example = {
        id: 'x',
        title: 'Main image edit rate mismatch',
        kind: 'mutation',
        standard: 'ST 2067-2:2020',
        expected: { code: 'ST2067-2:2020:6.3.1/MainImageEditRateMismatch', severity: 'Error' },
    };
    assert.equal(optionText(e), 'Main image edit rate mismatch (6.3.1/MainImageEditRateMismatch)');
    assert.equal(optionText({ ...e, kind: 'preset', standard: 'App #2E 2020', title: 'Two audio Virtual Tracks', expected: null }), 'App #2E 2020: Two audio Virtual Tracks');
});
