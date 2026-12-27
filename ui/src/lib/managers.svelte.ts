import { SvelteSet } from 'svelte/reactivity';
import { bridge } from '../bridge/index.ts';
import type { ManagerPackage, PackageManager, Update } from '../bridge/types.ts';
import { managerOf } from './managers.ts';

interface Known {
  packages: ManagerPackage[];
  updates: Update[];
}

/** So many are asked at the same time. Each starts a program of its own. */
const AT_ONCE = 3;

/** The package managers next to winget, and what those have that are switched on. */
export class Managers {
  /** Null until the first look. */
  rows = $state.raw<PackageManager[] | null>(null);
  failed = $state(false);
  checking = $state(false);
  /** By the key of the row, like the troubles. */
  known = $state.raw<Record<string, Known>>({});
  /** Codes of those that gave no answer. */
  troubles = $state.raw<Record<string, string>>({});
  /** Those that are thinking right now. */
  reading = $state.raw<string[]>([]);
  /** The row the right column is about. */
  shown = $state<string | null>(null);
  /** The row that needs a yes before it goes on. */
  asks = $state<string | null>(null);

  /** The packages somebody ticked, and whose packages the page shows. */
  picked = new SvelteSet<string>();
  source = $state('all');

  /** A manager does not remove itself, so it is no package of its own. */
  packages = $derived(this.#of((k) => k.packages.filter((p) => p.canGo)));
  updates = $derived(this.#of((k) => k.updates));
  /** Those that are still there. */
  chosen = $derived(this.packages.filter((p) => this.picked.has(p.id)));

  #again = false;
  #asked: Record<string, number> = {};

  #of<T>(part: (known: Known) => T[]): T[] {
    return (this.rows ?? []).flatMap(({ key }) => (this.known[key] ? part(this.known[key]) : []));
  }

  pick(ids: string[], on: boolean): void {
    for (const id of ids) on ? this.picked.add(id) : this.picked.delete(id);
  }

  row(key: string): PackageManager | null {
    return this.rows?.find((r) => r.key === key) ?? null;
  }

  /** All it needs is on its way. */
  comes({ gets }: PackageManager, taken: ReadonlySet<string>): boolean {
    return gets.length > 0 && gets.every((id) => taken.has(id));
  }

  /** After the start and after every run. */
  async check(): Promise<void> {
    if (this.checking) return void (this.#again = true);
    this.checking = true;
    try {
      this.rows = await bridge.managers();
      this.failed = false;
      const on = this.rows.filter((r) => r.on).map((r) => r.key);
      const left = <T>(all: Record<string, T>) => Object.fromEntries(Object.entries(all).filter(([key]) => on.includes(key)));
      this.known = left(this.known);
      this.troubles = left(this.troubles);
      const work = async () => {
        for (let key = on.shift(); key; key = on.shift()) await this.read(key);
      };
      await Promise.all(Array.from({ length: AT_ONCE }, work));
    } catch (e) {
      console.error(e);
      this.failed = true;
    } finally {
      this.checking = false;
    }
    if (!this.#again) return;
    this.#again = false;
    await this.check();
  }

  /** What this one has, and then what is newer. The packages do not wait for the registry. */
  async read(key: string): Promise<void> {
    // The apps of the Store stand among the programs.
    if (key === 'store') return;
    const asked = (this.#asked[key] = (this.#asked[key] ?? 0) + 1);
    /** Nobody switched it off in the meantime, and nobody asked again. */
    const counts = () => asked === this.#asked[key] && this.row(key)?.on === true;
    if (!this.reading.includes(key)) this.reading = [...this.reading, key];
    try {
      const packages = await bridge.managerPackages(key);
      if (!counts()) return;
      this.known = { ...this.known, [key]: { packages, updates: this.known[key]?.updates ?? [] } };
      // Whatever is gone must not be chosen for removal again when it comes back.
      const here = new Set(packages.map((p) => p.id));
      for (const id of this.picked) if (managerOf(id) === key && !here.has(id)) this.picked.delete(id);
      const updates = await bridge.managerUpdates(key);
      if (!counts()) return;
      this.known = { ...this.known, [key]: { packages, updates } };
      const { [key]: _, ...others } = this.troubles;
      this.troubles = others;
    } catch (e) {
      console.error(e);
      if (counts()) this.troubles = { ...this.troubles, [key]: String(e) };
    } finally {
      if (asked === this.#asked[key]) this.reading = this.reading.filter((k) => k !== key);
    }
  }

  /** Only what this page shows. The setting itself is saved elsewhere. */
  async turn(key: string, on: boolean): Promise<void> {
    this.rows = (this.rows ?? []).map((r) => (r.key === key ? { ...r, on: on && r.there } : r));
    if (this.row(key)?.on) return this.read(key);
    const { [key]: _known, ...known } = this.known;
    const { [key]: _trouble, ...troubles } = this.troubles;
    this.known = known;
    this.troubles = troubles;
  }
}
