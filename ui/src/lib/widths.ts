import type { Panes } from '../bridge/types.ts';

/** Name, version, size, installed, removal. */
export const MIN = [150, 66, 70, 80, 114];
export const GAP = 20;
/** Below this the name counts as too short, and a column has to go. */
const NAME = 190;
/** The version goes first, then the date. */
const DISPENSABLE = [1, 3];

export const START = { panes: { left: 196, right: 320 } as Panes, columns: [96, 72, 82, 136] };
export const LIMITS = { left: [168, 340], right: [260, 620] } as const;
/** The list never gets narrower than this between the two areas. */
const MIDDLE = 480;
const NARROW = 960;

const clamp = (v: number, low: number, high: number) => Math.min(Math.max(v, low), Math.max(low, high));
const sum = (list: number[]) => list.reduce((a, b) => a + b, 0);

export interface Columns {
  /** All five columns. Hidden ones keep a number that is not used. */
  widths: number[];
  hidden: Set<number>;
  /** What the person set, without the name. */
  wanted: number[];
}

/** `space` is the inner width of a row, gaps included. The name takes what is left. */
export function columnWidths(space: number, wanted: number[]): Columns {
  const hidden = new Set<number>();
  const widths = [0, ...wanted].map((w, i) => (i ? Math.max(MIN[i]!, w) : w));
  const shown = (list: number[]) => list.filter((_, i) => i > 0 && !hidden.has(i));
  const room = () => space - GAP * (widths.length - 1 - hidden.size);
  for (const i of DISPENSABLE) {
    if (room() - sum(shown(MIN)) >= NAME) break;
    hidden.add(i);
  }
  const over = sum(shown(widths)) + MIN[0]! - room();
  const slack = sum(shown(widths)) - sum(shown(MIN));
  if (over > 0 && slack > 0)
    widths.forEach((w, i) => {
      if (i) widths[i] = Math.max(MIN[i]!, Math.floor(w - (over * (w - MIN[i]!)) / slack));
    });
  widths[0] = room() - sum(shown(widths));
  return { widths, hidden, wanted };
}

const visible = ({ widths, hidden }: Columns) => widths.map((_, i) => i).filter((i) => !hidden.has(i));

/** Takes `amount` from the given columns, one after the other, down to their minimum. Returns what it got. */
function take(widths: number[], from: number[], amount: number): number {
  let rest = amount;
  for (const i of from) {
    const part = Math.min(rest, Math.max(0, widths[i]! - MIN[i]!));
    widths[i]! -= part;
    rest -= part;
  }
  return amount - rest;
}

/** Hidden columns keep the width they had. */
const toWanted = (columns: Columns, widths: number[]) =>
  columns.wanted.map((w, i) => (columns.hidden.has(i + 1) ? w : Math.round(widths[i + 1]!)));

/** The line right of column `i` follows the pointer: one side gets wider, the other one narrower. */
export function dragColumn(columns: Columns, i: number, dx: number): number[] {
  const widths = [...columns.widths];
  const all = visible(columns);
  const at = all.indexOf(i);
  const got = take(widths, dx > 0 ? all.slice(at + 1) : all.slice(0, at + 1).reverse(), Math.abs(dx));
  widths[dx > 0 ? i : all[at + 1]!]! += got;
  return toWanted(columns, widths);
}

/** Makes column `i` as wide as its content. The name pays first, then the others. */
export function fitColumn(columns: Columns, i: number, content: number): number[] {
  const widths = [...columns.widths];
  const missing = Math.max(MIN[i]!, content) - widths[i]!;
  if (i > 0 && missing < 0) {
    widths[i]! += missing;
    widths[0]! -= missing;
  } else widths[i]! += take(widths, visible(columns).filter((j) => j !== i), missing);
  return toWanted(columns, widths);
}

/** Widths of the areas left and right of the list. */
export function paneWidths(window: number, wanted: Panes): Panes & { narrow: boolean } {
  const left = clamp(wanted.left, LIMITS.left[0], Math.min(LIMITS.left[1], window - LIMITS.right[0] - MIDDLE));
  const right = clamp(wanted.right, LIMITS.right[0], Math.min(LIMITS.right[1], window - left - MIDDLE));
  return { left, right, narrow: window <= NARROW };
}
