import type { Memory, Program, Traits } from '../bridge/types.ts';
import type { Key } from '../texts/index.svelte.ts';

export const FILTERS = ['running', 'autostart', 'browsers', 'store', 'entryOnly'] as const;
export type Filter = (typeof FILTERS)[number];

export const FILTER_TEXT: Record<Filter, Key> = {
  running: 'filterRunning',
  autostart: 'filterAutostart',
  browsers: 'filterBrowsers',
  store: 'filterStore',
  entryOnly: 'filterEntryOnly',
};

/** What the filters have to know beside the programs. */
export interface Known {
  memory: Memory;
  traits: Traits;
}

const tests = ({ memory, traits }: Known): Record<Filter, (p: Program) => boolean> => {
  const [autostart, browsers] = [new Set(traits.autostart), new Set(traits.browsers)];
  return {
    running: (p) => Object.hasOwn(memory, p.id),
    autostart: (p) => autostart.has(p.id),
    browsers: (p) => browsers.has(p.id),
    store: (p) => p.kind === 'store',
    entryOnly: (p) => p.removal === 'entryOnly',
  };
};

/** Programs that pass every filter that is on. */
export function filtered(programs: Program[], on: readonly Filter[], known: Known): Program[] {
  const test = tests(known);
  return on.length ? programs.filter((p) => on.every((f) => test[f](p))) : programs;
}

/** How many programs each filter fits. */
export function counts(programs: Program[], known: Known): Record<Filter, number> {
  const test = tests(known);
  return Object.fromEntries(FILTERS.map((f) => [f, programs.filter(test[f]).length])) as Record<Filter, number>;
}
