import type { CatalogApp, PackageManager } from '../bridge/types.ts';
import { managerOf, nameOf } from './managers.ts';
import { free } from './market.ts';

/** An app in a list from a file, and what happens with it. */
export interface Entry {
  app: CatalogApp;
  state: 'here' | 'taken' | 'comes' | 'out' | 'needs' | 'page';
  /** What this PC lacks for it, and what Janitor cannot get in the same run. */
  needs: string | null;
}

export interface Plan {
  entries: Entry[];
  /** What to install, in this order. */
  ids: string[];
  /** What is missing and comes first. */
  along: Along[];
  /** Rows of the package managers that have to be on, or nobody would see what they installed. */
  turns: string[];
}

export interface Along {
  name: string;
  /** Windows may ask for it. */
  asks: boolean;
}

/** What comes along and is no package manager of its own. */
const BRINGS: Record<string, string> = { 'Anthropic.ClaudeCode': 'Claude Code', 'Git.Git': 'Git', 'OpenJS.NodeJS.LTS': 'Node.js' };

/** One of them is enough for the package manager that is part of it. Two of the same kind would fight. */
const KINDS = [/^OpenJS\.NodeJS/i, /^Python\.Python\.3/i, /^Rustlang\.Rust/i, /^Microsoft\.DotNet\.SDK/i];
const serves = (id: string, wanted: string) => id === wanted || KINDS.some((k) => k.test(id) && k.test(wanted));

/** `off` are the ids somebody left out, `changing` those Janitor is working on already. */
export function plan(apps: CatalogApp[], off: ReadonlySet<string>, rows: PackageManager[], changing: ReadonlySet<string> = new Set()): Plan {
  const rowOf = ({ id }: CatalogApp) => rows.find((r) => r.key === managerOf(id));
  const needs = (app: CatalogApp): string | null => {
    const row = rowOf(app);
    if (!row || row.there) return null;
    // Linux needs a restart of its own first, and some can only be set up by hand.
    return row.needs === 'linux' ? 'Linux' : row.gets.length ? null : nameOf(row.key);
  };
  const entries = apps.map((app): Entry => {
    if (app.installed !== null) return { app, state: 'here', needs: null };
    if (changing.has(app.id)) return { app, state: 'taken', needs: null };
    // A skill can come as soon as there is what it needs, and Janitor gets that as well.
    if (!free(app) && !app.extra?.needs.length) return { app, state: 'page', needs: null };
    const lack = needs(app);
    return { app, state: lack ? 'needs' : off.has(app.id) ? 'out' : 'comes', needs: lack };
  });
  const coming = entries.filter((e) => e.state === 'comes').map((e) => e.app);
  const used = [...new Set(coming.flatMap((app) => rowOf(app) ?? []))];
  const missing = used.filter((r) => !r.there);
  const wanted = [...new Set([...missing.flatMap((r) => r.gets), ...coming.flatMap((app) => app.extra?.needs ?? [])])];
  // What is in the list anyway is not installed twice. It only has to come earlier.
  const own = coming.filter((app) => wanted.some((w) => serves(app.id, w))).map((app) => app.id);
  const extra = wanted.filter((w) => !own.some((id) => serves(id, w)) && !changing.has(w));
  const bringing = missing.filter((r) => r.gets.some((w) => extra.includes(w)));
  // Whoever gets npm knows that it is part of Node.js.
  const parts = extra.filter((w) => w in BRINGS && !bringing.some((r) => r.gets.length === 1 && r.gets[0] === w));
  const along = [
    ...parts.map((w) => ({ name: BRINGS[w]!, asks: true })),
    ...bringing.map((r) => ({ name: nameOf(r.key), asks: r.gets.some((id) => !managerOf(id)) })),
  ];
  const turns = rows.filter((r) => used.includes(r) && !r.on).map((r) => r.key);
  return { entries, ids: [...new Set([...own, ...extra, ...coming.map((app) => app.id)])], along, turns };
}
