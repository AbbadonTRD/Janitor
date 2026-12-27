import type { CatalogApp, Hit, ManagerPackage, PackageManager } from '../bridge/types.ts';
import { ROWS } from './managers.ts';

/** Something to install, from winget or from another package manager. */
export interface Offer extends CatalogApp {
  /** What its registry says about it. Not there for winget. */
  hit?: Hit;
  /** The same thing from somewhere else. */
  others?: Offer[];
}

/** Where a search looks. */
export interface Place {
  /** The row that is asked. */
  key: string;
  /** Whoever can install what it finds, as in the ids. The first one is what Janitor suggests. */
  parts: string[];
}

/** They take their packages from the same registry. With uv every tool has its own parts, with pip they share them. */
const FAMILIES = [['npm', 'pnpm', 'bun'], ['uv', 'pip']];

/** Only those that are on. One registry is asked once. */
export function places(rows: PackageManager[]): Place[] {
  const on = new Map(rows.filter((r) => r.on).map((r) => [r.key, r]));
  return ROWS.flatMap(({ key }) => {
    const family = (FAMILIES.find((f) => f.includes(key)) ?? [key]).filter((k) => on.has(k));
    // The first of the family in the order of the page stands for all.
    if (!on.has(key) || ROWS.find((r) => family.includes(r.key))!.key !== key) return [];
    // The new PowerShell before the one of Windows.
    const parts = key === 'powershell' ? on.get(key)!.parts.toSorted().reverse() : family;
    return [{ key: family[0]!, parts: parts.length ? parts : [key] }];
  });
}

const nameIn = (id: string) => id.slice(id.indexOf(':') + 1);
/** To some of them `a_b`, `a.b` and `A-B` are the same. */
const plain = (id: string) => (/^(pip|uv|cargo):/.test(id) ? id.toLowerCase().replace(/[-_.]+/g, '-') : id.toLowerCase());

/** The package as this PC knows it, also if its registry spells it in another way. */
export function packageHere(packages: ManagerPackage[]): (id: string) => ManagerPackage | undefined {
  const all = new Map(packages.map((p) => [plain(p.id), p]));
  return (id) => all.get(plain(id));
}

/** One offer for each hit, together with the other places it can come from. */
export function offers({ parts }: Place, hits: Hit[], here: (id: string) => ManagerPackage | undefined): Offer[] {
  return hits.map((hit) => {
    const all = parts.map((part): Offer => {
      const id = `${part}:${nameIn(hit.id)}`;
      const own = here(id);
      return { id: own?.id ?? id, name: hit.name, group: null, publisher: hit.maker, version: hit.version || null, installed: own?.version ?? null, scope: 'user', asksOnce: hit.asksOnce, extra: null, program: null, hit };
    });
    const there = all.find((o) => o.installed !== null);
    if (there) return there;
    return all.length > 1 ? { ...all[0]!, others: all.slice(1) } : all[0]!;
  });
}

/** Volunteers fill these two with the same apps winget has. In the open registries, the same name means nothing. */
const OF_APPS = ['scoop', 'choco'];

/** An app of winget together with the same app from a collection. */
export function withOthers(app: Offer, found: Record<string, Offer[]>): Offer {
  if (app.installed !== null || app.extra) return app;
  const alike = (o: Offer) => nameIn(o.id).toLowerCase() === app.name.toLowerCase() && o.installed === null;
  const others = OF_APPS.flatMap((key) => (found[key] ?? []).filter(alike).map(({ others: _, ...o }) => o));
  return others.length ? { ...app, others } : app;
}

/** One of them is another place for the other. Two apps that only share a third place are not the same. */
export const same = (a: Offer, b: Offer): boolean => a.id === b.id || !!a.others?.some((o) => o.id === b.id) || !!b.others?.some((o) => o.id === a.id);

/** The same thing, but from there. */
export function join(from: Offer, to: Offer): Offer {
  const { others = [], ...own } = from;
  return { ...to, others: [own, ...others.filter((o) => o.id !== to.id)] };
}
