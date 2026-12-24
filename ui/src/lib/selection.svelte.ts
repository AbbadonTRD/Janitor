import { SvelteSet } from 'svelte/reactivity';
import type { Program } from '../bridge/types.ts';

/** Selected programs by id, so they stay selected when the list changes around them. */
export class Selection {
  #ids = new SvelteSet<string>();
  #before = $state.raw<string[]>([]);
  #free = new Set<string>();

  get list(): string[] {
    return [...this.#ids];
  }
  /** How many came out with the last clear and can come back. */
  get cleared(): number {
    return this.#before.length;
  }

  has(id: string): boolean {
    return this.#ids.has(id);
  }

  toggle(id: string): void {
    this.set([id], !this.#ids.has(id));
  }

  set(ids: string[], on: boolean): void {
    this.#before = [];
    for (const id of ids) {
      if (!on) this.#ids.delete(id);
      else if (this.#free.has(id)) this.#ids.add(id);
    }
  }

  /** This one and nothing else. */
  only(id: string): void {
    this.#ids.clear();
    this.set([id], true);
  }

  clear(): void {
    const before = this.list;
    this.#ids.clear();
    this.#before = before;
  }

  undo(): void {
    this.set(this.#before, true);
  }

  /** The list has changed: what is gone or cannot be reached is no longer selected. */
  follow(programs: Program[]): void {
    this.#free = new Set(programs.filter((p) => p.removal !== 'driveMissing').map((p) => p.id));
    for (const id of this.list) if (!this.#free.has(id)) this.#ids.delete(id);
    this.#before = this.#before.filter((id) => this.#free.has(id));
  }
}
