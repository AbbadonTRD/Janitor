import { SvelteSet } from 'svelte/reactivity';
import { bridge } from '../bridge/index.ts';
import type { Update } from '../bridge/types.ts';

/** What winget knows about newer versions. Asking takes seconds and never holds anything up. */
export class Updates {
  /** Null until the first answer. */
  list = $state.raw<Update[] | null>(null);
  checking = $state(false);
  failed = $state(false);
  /** When the last answer came. */
  checkedAt = $state<number | null>(null);
  /** Chosen although nobody knows whether they are needed. */
  extra = new SvelteSet<string>();

  known = $derived((this.list ?? []).filter((u) => !u.unknownVersion));
  unknown = $derived((this.list ?? []).filter((u) => u.unknownVersion));
  #again = false;

  async check(): Promise<void> {
    // Something has changed while winget was still thinking: its answer is old already.
    if (this.checking) return void (this.#again = true);
    this.checking = true;
    try {
      const found = await bridge.updates();
      this.list = [...new Map(found.map((u) => [u.id, u])).values()];
      this.checkedAt = Date.now();
      this.failed = false;
      for (const id of this.extra) if (!this.unknown.some((u) => u.id === id)) this.extra.delete(id);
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
