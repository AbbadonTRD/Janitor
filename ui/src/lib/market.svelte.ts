import { bridge } from '../bridge/index.ts';
import type { About, AppGroup, CatalogApp, Found } from '../bridge/types.ts';
import { elsewhere } from './elsewhere.svelte.ts';
import { free } from './market.ts';
import { join, same, withOthers, type Offer } from './places.ts';
import { app } from './state.svelte.ts';

/** The search itself takes a few milliseconds, but not every letter needs its own list. */
const PAUSE = 120;

/** Apps to install and what the person chose. Stays when the page is left. */
class Market {
  apps = $state.raw<CatalogApp[] | null>(null);
  failed = $state(false);
  /** How many apps the whole catalog has, 0 as long as nobody knows. */
  size = $state(0);
  group = $state<AppGroup | 'all' | 'choice' | 'whole'>('all');
  query = $state('');
  /** From the whole catalog, without the picked ones. */
  found = $state.raw<CatalogApp[]>([]);
  /** How many the whole catalog has for it, also those that are not in `found`. */
  hits = $state(0);
  searching = $state(false);
  searchFailed = $state(false);
  /** The whole catalog as far as the person has scrolled. */
  whole = $state.raw<Found | null>(null);
  wholeFailed = $state(false);
  /** Everything the person clicked and that is not installed yet. */
  wanted = $state.raw<Offer[]>([]);
  /** Without what is there by now or on its way. winget can lag behind, so its answer only hides a click and never loses it. */
  chosen = $derived(this.wanted.filter((c) => !app.changing.has(c.id) && !this.apps?.some((a) => a.id === c.id && a.installed !== null)).map((c) => {
    const now = { ...c, ...this.details[c.id] };
    // Another place for it may have been found after the click.
    return now.others || now.hit ? now : withOthers(now, elsewhere.found);
  }));
  /** What only winget itself knows, and only for what was chosen: each needs the network. */
  details = $state.raw<Record<string, Pick<CatalogApp, 'scope' | 'asksOnce'>>>({});
  about = $state.raw<{ id: string; is: About | null } | null>(null);
  /** Packages that turned out to be only a part for developers. */
  parts = $state.raw<string[]>([]);
  /** What is left to install. */
  usable = $derived(this.chosen.filter((c) => !this.parts.includes(c.id)));

  #timer = 0;
  #asked = 0;
  #loading = false;
  #again = false;
  #more = false;

  /** Also after an installation, because something is there now. */
  async load(): Promise<void> {
    // Something has changed while winget was still thinking: its answer is old already.
    if (this.#loading) return void (this.#again = true);
    this.#loading = true;
    this.failed = false;
    // Before the first use of winget there is no list yet, so it is asked once more after that.
    const count = () => bridge.catalogSize().then((n) => (this.size = n), console.error);
    try {
      if (!this.apps) {
        void count();
        const now = await bridge.catalogAtOnce().catch((e) => (console.error(e), []));
        if (now.length) this.apps = now;
      }
      this.apps = await bridge.catalog();
      void count();
      // What a search found is as old as the list. It stays until the new answer is there.
      if (this.found.length) await this.#find(this.query.trim(), this.#asked);
      if (this.whole) await this.#readAgain(this.whole.apps.length);
    } catch (e) {
      console.error(e);
      this.failed = true;
    } finally {
      this.#loading = false;
    }
    if (!this.#again) return;
    this.#again = false;
    await this.load();
  }

  search(query: string): void {
    this.query = query;
    elsewhere.search(query.trim());
    this.found = [];
    this.searchFailed = false;
    clearTimeout(this.#timer);
    const asked = ++this.#asked;
    const text = query.trim();
    this.searching = text.length > 1;
    if (this.searching) this.#timer = window.setTimeout(() => void this.#find(text, asked), PAUSE);
  }

  async #find(text: string, asked: number): Promise<void> {
    try {
      const { apps, total } = await bridge.searchCatalog(text);
      if (asked !== this.#asked) return;
      this.found = apps.filter((f) => !this.apps?.some((a) => a.id === f.id));
      this.hits = total;
    } catch (e) {
      console.error(e);
      if (asked === this.#asked) this.searchFailed = true;
    } finally {
      if (asked === this.#asked) this.searching = false;
    }
  }

  /** The next part of the whole catalog. */
  async more(): Promise<void> {
    const start = this.whole?.apps.length ?? 0;
    if (this.#more || (this.whole && start >= this.whole.total)) return;
    this.#more = true;
    this.wholeFailed = false;
    try {
      const { apps, total } = await bridge.browseCatalog(start);
      this.whole = { apps: [...(this.whole?.apps ?? []), ...apps], total };
    } catch (e) {
      console.error(e);
      this.wholeFailed = true;
    } finally {
      this.#more = false;
    }
  }

  /** Something was installed or removed. What the person sees must not jump. */
  async #readAgain(length: number): Promise<void> {
    if (this.#more) return;
    this.#more = true;
    try {
      let next: Found = { apps: [], total: 1 };
      while (next.apps.length < length && next.apps.length < next.total) {
        const { apps, total } = await bridge.browseCatalog(next.apps.length);
        if (!apps.length) break;
        next = { apps: [...next.apps, ...apps], total };
      }
      this.whole = next;
    } finally {
      this.#more = false;
    }
  }

  async #ask(ids: string[]): Promise<void> {
    if (!ids.length) return;
    // Without an answer Janitor says that Windows may ask, and that is true in any case.
    const said = await bridge.catalogDetails(ids).catch((e) => (console.error(e), []));
    this.details = { ...this.details, ...Object.fromEntries(said.map(({ id, scope, asksOnce }) => [id, { scope, asksOnce }])) };
  }

  /** It, or the same thing from another place. */
  takes(offer: Offer): boolean {
    return this.chosen.some((c) => same(c, offer));
  }

  /** What is installed already is left out. */
  set(apps: Offer[], on: boolean): void {
    if (!on) return void (this.wanted = this.wanted.filter((c) => !apps.some((a) => same(a, c))));
    const added = apps.filter((a) => free(a) && !this.takes(a) && !this.wanted.some((c) => c.id === a.id));
    this.wanted = [...this.wanted, ...added];
    void this.#ask(added.filter((a) => a.scope === null && !(a.id in this.details)).map((a) => a.id));
  }
  toggle(app: Offer): void {
    this.set([app], !this.takes(app));
  }
  /** The same, but from there. */
  from(chosen: Offer, id: string): void {
    const to = chosen.others?.find((o) => o.id === id);
    if (to) this.wanted = this.wanted.map((c) => (c.id === chosen.id ? join(chosen, to) : c));
  }

  /** They got what they wanted. winget may need another half a minute to know it. */
  arrived(ids: string[]): void {
    if (this.wanted.some((c) => ids.includes(c.id))) this.wanted = this.wanted.filter((c) => !ids.includes(c.id));
  }

  async ask(id: string): Promise<void> {
    if (this.about?.id === id) return;
    this.about = null;
    const is = await bridge.about(id).catch((e) => (console.error(e), null));
    if (this.chosen.length === 1 && this.chosen[0]?.id === id) this.about = { id, is };
  }

  #looked = new Set<string>();
  #looks = Promise.resolve();
  /** Only Cargo says whether there is a program in it, and only for one at a time. */
  look(offers: Offer[]): void {
    for (const { id, version } of offers) {
      if (!id.startsWith('cargo:') || !version || this.#looked.has(id)) continue;
      this.#looked.add(id);
      this.#looks = this.#looks.then(async () => {
        const program = await bridge.packageHasProgram(id, version).catch((e) => (console.error(e), null));
        if (program === false) this.parts = [...this.parts, id];
        // Without an answer it is asked again the next time.
        if (program === null) this.#looked.delete(id);
      });
    }
  }

  async install(): Promise<void> {
    const ids = this.usable.map((c) => c.id);
    const waits = app.running;
    await app.launch('install', ids, this.begin);
    // Those that wait are told at the bottom, so the column is free for the next choice.
    if (waits) this.wanted = [];
  }

  begin = (ids: string[]): Promise<void> => bridge.startInstall(ids);
}

export const market = new Market();
