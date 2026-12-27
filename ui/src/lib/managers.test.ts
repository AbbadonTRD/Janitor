import { expect, test } from 'vitest';
import { MANAGERS } from '../texts/managers.ts';
import { managerOf, nameOf, ROWS } from './managers.ts';

test('an id says which row it belongs to, and winget has none', () => {
  expect(['npm:@angular/cli', 'ps5:Pester', 'ps7:Pester', 'store:9NBLGGH4NNS1', 'wsl:Ubuntu'].map(managerOf)).toEqual(['npm', 'powershell', 'powershell', 'store', 'wsl']);
  // What Janitor gets from GitHub or from a maker has a colon as well.
  for (const id of ['Git.Git', 'github:Davidonchik/rustify', 'web:paper.design', 'skill:impeccable', 'winget:x', 'powershell:x', 'constructor:x', ':x', '']) expect(managerOf(id), id).toBeNull();
});

test('every row is described in every language', () => {
  expect(Object.keys(MANAGERS)).toEqual(ROWS.map((r) => r.key));
  for (const [key, { line, more }] of Object.entries(MANAGERS)) {
    expect([line.length, more.length], key).toEqual([4, 4]);
    for (const text of [...line, ...more]) expect(text, key).toMatch(/^[^ß–—"]+$/);
    // One line in the list.
    for (const text of line) expect(text.length, text).toBeLessThan(60);
  }
  expect([nameOf('choco'), nameOf('abc')]).toEqual(['Chocolatey', 'abc']);
});
