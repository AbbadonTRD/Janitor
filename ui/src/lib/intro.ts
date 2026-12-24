import type { Key } from '../texts/index.svelte.ts';

export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

interface Stop {
  title: Key;
  text: Key;
  page?: 'programs' | 'updates' | 'install' | 'space';
  /** The place it is about. The first one that is there counts, `rows` of them together. */
  at?: string[];
  rows?: number;
}

/** The entry of the page that is open. */
export const HERE = '#sections [aria-pressed="true"]';
export const STOPS: Stop[] = [
  { title: 'introWelcome', text: 'introWelcomeText' },
  { page: 'programs', at: ['#middle .rows .line', '#middle'], rows: 3, title: 'introList', text: 'introListText' },
  { page: 'programs', at: ['#right'], title: 'introRight', text: 'introRightText' },
  { page: 'updates', at: [HERE], title: 'updates', text: 'introUpdatesText' },
  { page: 'install', at: [HERE], title: 'install', text: 'introInstallText' },
  { page: 'space', at: [HERE], title: 'space', text: 'introSpaceText' },
];

/** Between the ring and the card, and from both to the edge of the window. */
const GAP = 16;
const EDGE = 12;
/** The line of the ring lies on the edge of the place, never over what is next to it. */
const RING = 2;
/** The buttons of the window stay free. */
const TOP = 40 + EDGE;

export const around = (boxes: Box[]): Box => ({
  left: Math.min(...boxes.map((b) => b.left)),
  top: Math.min(...boxes.map((b) => b.top)),
  right: Math.max(...boxes.map((b) => b.right)),
  bottom: Math.max(...boxes.map((b) => b.bottom)),
});

/** Inside the place and inside the window. */
export const ringAt = (b: Box, width: number, height: number): Box => ({
  left: Math.max(0, b.left) + RING,
  top: Math.max(0, b.top) + RING,
  right: Math.min(width, b.right) - RING,
  bottom: Math.min(height, b.bottom) - RING,
});

const between = (value: number, from: number, to: number) => Math.max(from, Math.min(value, to));

/** Beside the ring where there is room, otherwise in the half that is more free. */
export function cardAt(ring: Box | null, card: { width: number; height: number }, width: number, height: number): { x: number; y: number } {
  const middle = { x: (width - card.width) / 2, y: (height - card.height) / 2 };
  if (!ring) return middle;
  const x = between((ring.left + ring.right - card.width) / 2, EDGE, width - card.width - EDGE);
  const level = (ring.top + ring.bottom - card.height) / 2;
  const y = between(level, TOP, height - card.height - EDGE);
  const below = { x, y: ring.bottom + GAP };
  const fits = below.y + card.height <= height - EDGE;
  // Beside something at the very top it would cover what is next to it.
  if (level < TOP && fits) return below;
  if (ring.right + GAP + card.width <= width - EDGE) return { x: ring.right + GAP, y };
  if (ring.left - GAP - card.width >= EDGE) return { x: ring.left - GAP - card.width, y };
  if (fits) return below;
  if (ring.top - GAP - card.height >= TOP) return { x, y: ring.top - GAP - card.height };
  return { x: middle.x, y: ring.top + ring.bottom > height ? TOP : height - card.height - EDGE };
}
