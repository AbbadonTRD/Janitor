import { SvelteMap } from 'svelte/reactivity';
import { bridge } from '../bridge/index.ts';
import type { Cleaned, Junk } from '../bridge/types.ts';

/** Files nobody misses, and what the person wants to do about them. */
export class Space {
  /** Null until the first answer. */
  list = $state.raw<Junk[] | null>(null);
  failed = $state(false);
  cleaning = $state(false);
  /** The result until the person closes it. */
  cleaned = $state.raw<Cleaned | null>(null);
  /** Code why it did not work. */
  error = $state<string | null>(null);
  /** What the person has switched on or off. */
  #own = new SvelteMap<string, boolean>();
  #loading = false;

  chosen = $derived((this.list ?? []).filter((j) => this.wants(j)));
  kb = $derived(this.chosen.reduce((sum, j) => sum + j.kb, 0));

  /** The recycle bin is only emptied when somebody asks for it. */
  wants(junk: Junk): boolean {
    return this.#own.get(junk.id) ?? (junk.usual && junk.id !== 'bin');
  }
  set(junk: Junk[], on: boolean): void {
    this.cleaned = this.error = null;
    for (const { id } of junk) this.#own.set(id, on);
  }

  async load(): Promise<void> {
    if (this.#loading || this.cleaning) return;
    this.#loading = true;
    this.failed = false;
    try {
      this.list = (await bridge.junk()).filter((j) => j.files > 0);
    } catch (e) {
      console.error(e);
      this.list = null;
      this.failed = true;
    } finally {
      this.#loading = false;
    }
  }

  async clean(): Promise<void> {
    if (this.cleaning || !this.chosen.length) return;
    this.cleaning = true;
    this.error = null;
    try {
      this.cleaned = await bridge.clean(this.chosen.map((j) => j.id));
      this.#own.clear();
    } catch (e) {
      console.error(e);
      this.error = String(e);
    } finally {
      this.cleaning = false;
    }
    await this.load();
  }
}
