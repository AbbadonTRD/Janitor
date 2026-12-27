import { SvelteSet } from 'svelte/reactivity';
import { bridge } from '../bridge/index.ts';
import type { Update } from '../bridge/types.ts';

/** With pip, programs share their parts. A new one can break another program, so somebody has to want it. */
const shared = (u: Update) => u.source === 'pip';
/** Never chosen by itself. */
export const careful = (u: Update): boolean => u.unknownVersion || shared(u);

/** What winget and the other package managers know about newer versions. Asking takes seconds and never holds anything up. */
export class Updates {
  /** Of winget. Null until the first answer. */
  #own = $state.raw<Update[] | null>(null);
  #others: { readonly updates: Update[] };
  checking = $state(false);
  /** winget gave no answer. */
  failed = $state(false);
  /** When the last answer came. */
  checkedAt = $state<number | null>(null);
  /** Chosen although nobody knows whether they are needed, or whether they disturb something. */
  extra = new SvelteSet<string>();

  list = $derived(this.#all());
  known = $derived((this.list ?? []).filter((u) => !careful(u)));
  shared = $derived((this.list ?? []).filter((u) => shared(u) && !u.unknownVersion));
  unknown = $derived((this.list ?? []).filter((u) => u.unknownVersion));
  #again = false;

  constructor(others: { readonly updates: Update[] } = { updates: [] }) {
    this.#others = others;
  }

  #all(): Update[] | null {
    const { updates } = this.#others;
    return this.#own || updates.length ? [...(this.#own ?? []), ...updates] : null;
  }

  async check(): Promise<void> {
    // Something has changed while winget was still thinking: its answer is old already.
    if (this.checking) return void (this.#again = true);
    this.checking = true;
    try {
      const found = await bridge.updates();
      this.#own = [...new Map(found.map((u) => [u.id, u])).values()];
      this.checkedAt = Date.now();
      this.failed = false;
      for (const id of this.extra) if (!this.list?.some((u) => u.id === id && careful(u))) this.extra.delete(id);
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
}
