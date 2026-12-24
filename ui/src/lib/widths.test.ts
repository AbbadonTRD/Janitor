import { expect, test } from 'vitest';
import { columnWidths, dragColumn, fitColumn, GAP, MIN, paneWidths, START, type Columns } from './widths.ts';

const total = ({ widths, hidden }: Columns) => {
  const shown = widths.filter((_, i) => !hidden.has(i));
  return shown.reduce((sum, w) => sum + w, 0) + GAP * (shown.length - 1);
};
const readable = (c: Columns) => c.widths.forEach((w, i) => c.hidden.has(i) || expect(w, `column ${i}`).toBeGreaterThanOrEqual(MIN[i]!));

test('no column ever gets too narrow', () => {
  for (let space = 420; space <= 2400; space += 20)
    for (const dx of [-900, -50, 0, 50, 900])
      for (let i = 0; i < 4; i++) {
        const before = columnWidths(space, START.columns);
        if (before.hidden.has(i)) continue;
        const after = columnWidths(space, dragColumn(before, i, dx));
        readable(after);
        expect(total(after)).toBeLessThanOrEqual(space);
      }
});

test('the version goes first, then the date', () => {
  expect([...columnWidths(560, START.columns).hidden]).toEqual([1]);
  expect([...columnWidths(440, START.columns).hidden]).toEqual([1, 3]);
  expect([...columnWidths(1000, START.columns).hidden]).toEqual([]);
});

test('the line follows the pointer', () => {
  const before = columnWidths(700, START.columns);
  const after = columnWidths(700, dragColumn(before, 1, 20));
  expect(after.widths[1]).toBe(before.widths[1]! + 20);
  // The columns on the right pay, the name keeps its width.
  expect(after.widths[0]).toBe(before.widths[0]);
  const back = columnWidths(700, dragColumn(before, 1, -20));
  expect(back.widths[1]).toBe(before.widths[1]! - 20);
  expect(back.widths[2]).toBe(before.widths[2]! + 20);
});

test('a column fits its content, the name pays first', () => {
  const before = columnWidths(700, START.columns);
  const after = columnWidths(700, fitColumn(before, 1, 140));
  expect(after.widths[1]).toBe(140);
  expect(after.widths[0]).toBe(before.widths[0]! - (140 - before.widths[1]!));
  expect(columnWidths(700, fitColumn(before, 1, 10)).widths[1]).toBe(MIN[1]);
  readable(columnWidths(700, fitColumn(before, 1, 5000)));
});

test('hidden columns keep the width they had', () => {
  const narrow = columnWidths(440, [150, 90, 95, 130]);
  expect(dragColumn(narrow, 2, 5)[0]).toBe(150);
  expect(dragColumn(narrow, 2, 5)[2]).toBe(95);
});

test('the areas stay within their limits', () => {
  expect(paneWidths(1240, { left: 999, right: 999 })).toEqual({ left: 340, right: 420, narrow: false });
  expect(paneWidths(1240, { left: 10, right: 10 })).toEqual({ left: 168, right: 260, narrow: false });
  expect(paneWidths(1240, START.panes)).toEqual({ ...START.panes, narrow: false });
  expect(paneWidths(2560, { left: 999, right: 999 })).toEqual({ left: 340, right: 620, narrow: false });
  expect(paneWidths(900, START.panes).narrow).toBe(true);
  expect(paneWidths(961, START.panes)).toMatchObject({ narrow: false });
});
