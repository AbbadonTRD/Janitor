import type { Group, Program, Removal, Sort } from '../bridge/types.ts';

export interface View {
  query: string;
  group: Group | 'all';
  sort: Sort;
}

/** From most to least work for the person. A missing drive comes last, there is nothing to do yet. */
const WORK: Record<Removal, number | null> = { steam: 0, ownWindow: 1, silent: 2, noUninstaller: 3, entryOnly: 4, driveMissing: null };

const VALUE: Record<Sort['field'], (p: Program) => string | number | null> = {
  name: (p) => p.name,
  version: (p) => p.version,
  size: (p) => p.sizeKb,
  installed: (p) => p.installed,
  removal: (p) => WORK[p.removal],
};

const collators = new Map<string, Intl.Collator>();
function collator(language: string): Intl.Collator {
  let found = collators.get(language);
  if (!found) collators.set(language, (found = new Intl.Collator(language, { numeric: true, sensitivity: 'base' })));
  return found;
}

const clean = (query: string) => query.trim().toLowerCase();
const found = (p: Program, query: string) => query === '' || `${p.name}\n${p.publisher ?? ''}`.toLowerCase().includes(query);

/** How many programs match in all groups together. */
export function matches(programs: Program[], query: string): number {
  const q = clean(query);
  return programs.reduce((n, p) => n + Number(found(p, q)), 0);
}

/** What the list shows, in order. Missing values always come last. */
export function view(programs: Program[], { query, group, sort }: View, language: string): Program[] {
  const { compare } = collator(language);
  const value = VALUE[sort.field];
  const direction = sort.ascending ? 1 : -1;
  const q = clean(query);
  return programs
    .filter((p) => (group === 'all' || p.group === group) && found(p, q))
    .sort((a, b) => {
      const [x, y] = [value(a), value(b)];
      const missing = Number(x === null) - Number(y === null);
      if (missing) return missing;
      const main = typeof x === 'number' && typeof y === 'number' ? x - y : compare(String(x), String(y));
      return direction * main || (b.sizeKb ?? 0) - (a.sizeKb ?? 0) || compare(a.name, b.name) || compare(a.id, b.id);
    });
}

/** Where the program lives: a drive letter or a network computer. */
export function drive({ location, command }: Program): string {
  const path = (location ?? command ?? '').replace(/^["\s]+/, '');
  return (/^[a-z]:/i.exec(path)?.[0].toUpperCase() ?? /^\\\\[^\\]+/.exec(path)?.[0]) || '';
}
