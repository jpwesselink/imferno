// Run: cd docs && npm test   (node --test, TypeScript via type stripping)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { byClause, groupExamples, optionText, type Example } from './exampleList.ts';

const examples: Example[] = JSON.parse(
    readFileSync(new URL('../../../corpus/recipes/examples.json', import.meta.url), 'utf-8'),
).examples;

test('every example is in exactly one group, valid packages first', () => {
    const groups = groupExamples(examples);
    assert.equal(groups[0].label, 'Valid packages');
    assert.ok(groups[0].items.every((e) => e.expected === null));
    const names = groups.flatMap((g) => g.items.map((e) => e.name)).sort();
    assert.deepEqual(names, examples.map((e) => e.name).sort());
});

test('the groups of faults follow the numbers of the standard and edition', () => {
    const labels = groupExamples([
        { name: 'a', title: 'A', kind: 'mutation', standard: 'ST 2067-21:2020', expected: { code: 'ST2067-21:2020:1/A', severity: 'Error' } },
        { name: 'b', title: 'B', kind: 'mutation', standard: 'ST 377-1:2011', expected: { code: 'ST377-1:2011:1/B', severity: 'Error' } },
        { name: 'c', title: 'C', kind: 'mutation', standard: 'ST 2067-2:2020', expected: { code: 'ST2067-2:2020:1/C', severity: 'Error' } },
        { name: 'd', title: 'D', kind: 'mutation', standard: 'ST 2067-2:2016', expected: { code: 'ST2067-2:2016:1/D', severity: 'Error' } },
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
        name: 'x',
        title: 'Main image edit rate mismatch',
        kind: 'mutation',
        standard: 'ST 2067-2:2020',
        expected: { code: 'ST2067-2:2020:6.3.1/MainImageEditRateMismatch', severity: 'Error' },
    };
    assert.equal(optionText(e), 'Main image edit rate mismatch (6.3.1/MainImageEditRateMismatch)');
    assert.equal(optionText({ ...e, kind: 'preset', standard: 'App #2E 2020', title: 'Two audio Virtual Tracks', expected: null }), 'App #2E 2020: Two audio Virtual Tracks');
});

test('clauses compare by their numbers, annexes last', () => {
    const clauses = ['10.1', 'C', '5.2.5', '5.1.5', 'B.27', '5.1.1', 'B.8', '5.10'];
    assert.deepEqual(clauses.sort(byClause), ['5.1.1', '5.1.5', '5.2.5', '5.10', '10.1', 'B.8', 'B.27', 'C']);
});

test('the faults of a group follow their clauses', () => {
    const fault = (name: string, clause: string): Example => ({
        name,
        title: name,
        kind: 'mutation',
        standard: 'ST 2067-5:2020',
        expected: { code: `ST2067-5:2020:${clause}/X`, severity: 'Error' },
    });
    const [, group] = groupExamples([fault('a', '10.1'), fault('b', '5.2.5'), fault('c', '5.1.5'), fault('d', '5.1.1')]);
    assert.deepEqual(group.items.map((e) => e.name), ['d', 'c', 'b', 'a']);
});

test('the valid packages follow their application, then edition', () => {
    const [valid] = groupExamples(examples);
    const standards = [...new Set(valid.items.map((e) => e.standard))];
    assert.deepEqual(standards, [
        'App #2 2013',
        'App #2 2016',
        'App #2E 2014',
        'App #2E 2016',
        'App #2E 2020',
        'App #2E 2023',
        'App #2E 2023 and 2026',
        'App #2E 2026',
        'App #5 2018',
    ]);
});

test('no two faults of a group read the same', () => {
    for (const g of groupExamples(examples).slice(1)) {
        const texts = g.items.map(optionText);
        assert.equal(new Set(texts).size, texts.length, g.label);
    }
});
