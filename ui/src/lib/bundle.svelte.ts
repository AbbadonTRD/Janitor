import { SvelteSet } from 'svelte/reactivity';
import { bridge } from '../bridge/index.ts';
import type { OpenedList, SavedList } from '../bridge/types.ts';
import { plan } from './bundle.ts';
import { market } from './market.svelte.ts';
import { app } from './state.svelte.ts';

/** As in `packages/src/list.rs`. A larger file is not even read. */
const MOST = 5 * 1024 * 1024;

/** A list of apps in a file, to take them to another PC. */
class Bundle {
  opened = $state.raw<(OpenedList & { file: string }) | null>(null);
  /** Ids somebody left out. */
  off = new SvelteSet<string>();
  plan = $derived(plan(this.opened?.apps ?? [], this.off, app.managers.rows ?? [], app.changing));

  /** What was on this PC when the list was compared with it. */
  #seen = $state.raw<unknown[]>([]);
  #now = $derived([app.programs, app.managers.packages]);
  stale = $derived(!app.running && !app.managers.checking && this.#now.some((all, i) => all !== this.#seen[i]));

  /** A file is being read. */
  opening = $state(false);
  saving = $state(false);
  saved = $state.raw<SavedList | null>(null);
  /** What went wrong, and with what. */
  trouble = $state.raw<{ what: 'save' | 'open'; note: string } | null>(null);
  /** There is something to say about a file. */
  speaks = $derived(this.opening || this.saving || this.saved !== null || this.trouble !== null);

  /** Its packages may do anything, so a list alone does not switch it on. */
  risky = $derived(this.plan.turns.includes('choco'));
  /** The list came or went, and with it the button that had the focus. */
  moved = false;

  #text = '';
  #asked = 0;
  /** Without somebody holding it, the browser may drop it while the window of Windows is open. */
  #input: HTMLInputElement | null = null;

  /** Whoever goes on with something else gets no list thrown at them. */
  hush(): void {
    this.#asked++;
    this.opening = false;
    this.saved = null;
    this.trouble = null;
  }

  /** Opens the window of Windows for a file. */
  choose(): void {
    this.#input?.remove();
    const input = (this.#input = document.createElement('input'));
    input.type = 'file';
    input.accept = '.ubundle,.json';
    input.onchange = () => {
      const file = input.files?.[0];
      this.#input = null;
      if (file) void this.open(file);
    };
    input.click();
  }

  async open(file: File): Promise<void> {
    this.hush();
    const asked = this.#asked;
    this.opening = true;
    try {
      if (file.size > MOST) throw 'tooBig';
      const text = await file.text();
      // Opened right after the start: without them nobody knows what is missing.
      app.managers.rows ??= await bridge.managers().catch((e) => (console.error(e), null));
      const opened = await bridge.openList(text);
      if (asked !== this.#asked) return;
      this.off.clear();
      this.#text = text;
      this.#seen = this.#now;
      this.moved = this.opened === null;
      this.opened = { ...opened, file: file.name };
    } catch (e) {
      console.error(e);
      if (asked === this.#asked) this.trouble = { what: 'open', note: String(e) };
    } finally {
      if (asked === this.#asked) this.opening = false;
    }
  }

  /** Something was installed or removed since. */
  async refresh(): Promise<void> {
    const was = this.opened;
    if (!was) return;
    this.#seen = this.#now;
    const now = await bridge.openList(this.#text).catch((e) => (console.error(e), null));
    if (now && this.opened === was) this.opened = { ...now, file: was.file };
  }

  close(): void {
    this.hush();
    this.moved = true;
    this.opened = null;
  }

  leave(id: string, out: boolean): void {
    if (out) this.off.add(id);
    else this.off.delete(id);
  }

  async install(): Promise<void> {
    const { ids, turns } = this.plan;
    if (turns.length) app.set('managers', { ...app.settings.managers, ...Object.fromEntries(turns.map((key) => [key, true])) });
    for (const key of turns) if (app.managers.row(key)?.there) void app.managers.turn(key, true);
    await app.launch('install', ids, market.begin);
  }

  /** Without ids everything that is on this PC. */
  async save(ids: string[], name: string): Promise<void> {
    if (this.saving) return;
    this.hush();
    this.saving = true;
    try {
      this.saved = await bridge.saveList(ids, name);
    } catch (e) {
      console.error(e);
      this.trouble = { what: 'save', note: String(e) };
    } finally {
      this.saving = false;
    }
  }
}

export const bundle = new Bundle();
