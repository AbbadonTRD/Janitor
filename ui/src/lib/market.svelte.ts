import { bridge } from '../bridge/index.ts';
import type { About, CatalogApp } from '../bridge/types.ts';
import { t } from '../texts/index.svelte.ts';
import type { APP_GROUPS } from './market.ts';
import { isGone } from './removal.ts';
import { app } from './state.svelte.ts';

/** So fast nobody types on. */
const PAUSE = 450;

/** Apps to install and what the person chose. Stays when the page is left. */
class Market {
  apps = $state.raw<CatalogApp[] | null>(null);
  failed = $state(false);
  group = $state<(typeof APP_GROUPS)[number] | 'all'>('all');
  query = $state('');
  /** From the whole catalog, without the picked ones. */
  found = $state.raw<CatalogApp[]>([]);
  searching = $state(false);
  searchFailed = $state(false);
  chosen = $state.raw<CatalogApp[]>([]);
  about = $state.raw<{ id: string; is: About | null } | null>(null);

  #timer = 0;
  #asked = 0;
  #loading = false;
  #again = false;

  /** Also after an installation, because something is there now. */
  async load(): Promise<void> {
    // Something has changed while winget was still thinking: its answer is old already.
    if (this.#loading) return void (this.#again = true);
    this.#loading = true;
    this.failed = false;
    try {
      if (!this.apps) {
        const now = await bridge.catalogAtOnce().catch((e) => (console.error(e), []));
        if (now.length) this.apps = now;
      }
      this.apps = await bridge.catalog();
      // The list only knows the picked apps, the run also what a search found.
      const fresh = app.run?.kind === 'install' ? app.run.items.filter(isGone).map((i) => i.id) : [];
      this.chosen = this.chosen.filter((c) => !fresh.includes(c.id) && !this.apps?.some((a) => a.id === c.id && a.installed !== null));
      // What a search found is as old as the list. It stays until the new answer is there.
      if (this.found.length) await this.#find(this.query.trim(), this.#asked);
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
      const found = await bridge.searchCatalog(text);
      if (asked === this.#asked) this.found = found.filter((f) => !this.apps?.some((a) => a.id === f.id));
    } catch (e) {
      console.error(e);
      if (asked === this.#asked) this.searchFailed = true;
    } finally {
      if (asked === this.#asked) this.searching = false;
    }
  }

  has(id: string): boolean {
    return this.chosen.some((c) => c.id === id);
  }

  /** What is installed already is left out. */
  set(apps: CatalogApp[], on: boolean): void {
    this.chosen = on
      ? [...this.chosen, ...apps.filter((a) => a.installed === null && !this.has(a.id))]
      : this.chosen.filter((c) => !apps.some((a) => a.id === c.id));
  }
  toggle(app: CatalogApp): void {
    this.set([app], !this.has(app.id));
  }

  async ask(id: string): Promise<void> {
    if (this.about?.id === id) return;
    this.about = null;
    const is = await bridge.about(id).catch((e) => (console.error(e), null));
    if (this.chosen.length === 1 && this.chosen[0]?.id === id) this.about = { id, is };
  }

  async install(): Promise<void> {
    const ids = this.chosen.map((c) => c.id);
    const waits = app.running;
    await app.launch('install', ids, this.begin);
    // Those that wait are told at the bottom, so the column is free for the next choice.
    if (waits) this.chosen = [];
  }

  /** The window speaks the language of the app. */
  begin = (ids: string[]): Promise<void> => bridge.startInstall(ids, { title: t('windowTitle'), intro: t('windowIntro'), done: t('windowDone'), failed: t('windowFailed') });
}

export const market = new Market();
