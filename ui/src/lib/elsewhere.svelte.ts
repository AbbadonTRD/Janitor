import { bridge } from '../bridge/index.ts';
import type { Hit } from '../bridge/types.ts';
import { offers, packageHere, places, type Offer } from './places.ts';
import { app } from './state.svelte.ts';

/** Registries on the internet are not asked for every letter. */
const PAUSE = 400;

/** What the package managers next to winget find. Each answers when it can. */
class Elsewhere {
  /** By place, in the order they answered: what comes later stands below and moves nothing. */
  #hits = $state.raw<Record<string, Hit[]>>({});
  #thinking = $state.raw<string[]>([]);
  #quiet = $state.raw<string[]>([]);
  /** The place somebody wants to see alone. */
  only = $state('all');
  places = $derived(places(app.managers.rows ?? []));
  // Any of them may be switched off in the meantime.
  searching = $derived(this.#thinking.filter((key) => this.#isOn(key)));
  silent = $derived(this.#quiet.filter((key) => this.#isOn(key)));
  found = $derived.by((): Record<string, Offer[]> => {
    const here = packageHere(app.managers.packages);
    return Object.fromEntries(Object.entries(this.#hits).flatMap(([key, hits]) => {
      const place = this.places.find((p) => p.key === key);
      return place ? [[key, offers(place, hits, here)]] : [];
    }));
  });

  #isOn(key: string): boolean {
    return this.places.some((p) => p.key === key);
  }

  /** What was typed. Empty if that is too short to ask for. */
  #text = '';
  /** Those that were asked for it. */
  #went: string[] = [];
  #timer = 0;
  #asked = 0;

  search(text: string): void {
    clearTimeout(this.#timer);
    this.#timer = 0;
    this.#asked++;
    this.#hits = {};
    this.#quiet = [];
    this.#thinking = [];
    this.#went = [];
    this.#text = text.length < 2 ? '' : text;
    if (!this.#text) return void (this.only = 'all');
    this.#thinking = this.places.map((p) => p.key);
    this.#timer = window.setTimeout(() => {
      this.#timer = 0;
      this.catchUp();
    }, PAUSE);
  }

  /** Asks those that were not asked yet, also one that became known or was switched on after the typing. */
  catchUp(): void {
    if (!this.#text || this.#timer) return;
    const fresh = this.places.map((p) => p.key).filter((key) => !this.#went.includes(key));
    this.#thinking = [...this.#thinking.filter((key) => this.#went.includes(key)), ...fresh];
    this.#went = [...this.#went, ...fresh];
    for (const key of fresh) void this.#find(key, this.#text, this.#asked);
  }

  /** Once more, those that gave no answer. */
  again(): void {
    this.#went = this.#went.filter((key) => !this.#quiet.includes(key));
    this.#quiet = [];
    this.catchUp();
  }

  async #find(key: string, text: string, asked: number): Promise<void> {
    const now = () => asked === this.#asked;
    try {
      const hits = await bridge.managerSearch(key, text);
      if (now()) this.#hits = { ...this.#hits, [key]: hits };
    } catch (e) {
      console.error(e);
      if (now()) this.#quiet = [...this.#quiet, key];
    } finally {
      if (now()) this.#thinking = this.#thinking.filter((k) => k !== key);
    }
  }
}

export const elsewhere = new Elsewhere();
