import { MediaQuery, SvelteMap } from 'svelte/reactivity';
import { bridge } from '../bridge/index.ts';
import { LANGUAGES, type Answer, type Change, type ColorName, type Group, type IconMessage, type Language, type Memory, type Origin, type Outside, type Plate, type Program, type Root, type Run, type RunKind, type Settings, type Traits, type Update } from '../bridge/types.ts';
import { setLanguage } from '../texts/index.svelte.ts';
import { Devices } from './devices.svelte.ts';
import type { Filter } from './filters.ts';
import { setRegion } from './format.ts';
import { History } from './history.svelte.ts';
import { Leftovers } from './leftovers.svelte.ts';
import { Managers } from './managers.svelte.ts';
import type { MenuItem } from './menu.ts';
import { Progress } from './reading.svelte.ts';
import { isGone, isOver, needsRemoval, stillOpen, tries } from './removal.ts';
import { Report } from './report.svelte.ts';
import { Selection } from './selection.svelte.ts';
import { Space } from './space.svelte.ts';
import { careful, Updates } from './updates.svelte.ts';
import { START } from './widths.ts';

/** The language of Windows if the app speaks it, otherwise English. */
const spoken = (display: string): Language => LANGUAGES.find((l) => l === display.split('-')[0]?.toLowerCase()) ?? 'en';

/** Nobody restarts the app just to see new updates. */
const CHECK_EVERY = 6 * 60 * 60 * 1000;

/** The menu of a row. */
export interface OpenMenu {
  label: string;
  /** Read again whenever something changes. Nothing left: the menu closes. */
  items: () => MenuItem[];
  x: number;
  y: number;
  /** `x` is where it ends and not where it begins. */
  ends?: boolean;
  /** Gets the focus back. */
  from: () => HTMLElement | null;
  /** Opened with the keyboard. */
  keys: boolean;
}

/** Something the person started while a run was going on. */
export interface Queued {
  kind: 'remove' | 'update' | 'install' | 'uninstall';
  ids: string[];
  /** Where it was clicked. If it cannot begin, the reason stands there. */
  page: Section;
  start(): Promise<void>;
}

export type Section = 'programs' | 'packages' | 'install' | 'managers' | 'updates' | 'space' | 'devices' | 'history' | 'report' | 'settings';
const PAGE: Record<Queued['kind'], Section> = { remove: 'programs', update: 'updates', install: 'install', uninstall: 'packages' };

class App {
  /** Everything from Rust has arrived. */
  ready = $state(false);
  /** The data from Rust is missing or unusable. */
  failed = $state(false);
  /** Before the start only what the empty window needs. */
  settings = $state.raw({ brightness: 'auto', color: 'night', panes: START.panes } as Settings);
  programs = $state.raw<Program[]>([]);
  icons = new SvelteMap<string, { plate: Plate; revision: number }>();
  origin = $state<Origin>('existing');
  unreadable = $state.raw<Root[]>([]);
  section = $state<Section>('programs');
  group = $state<Group | 'all'>('all');
  query = $state('');
  /** Quick filters that are on. */
  filters = $state.raw<Filter[]>([]);
  /** KB of the programs that run. */
  memory = $state.raw<Memory>({});
  traits = $state.raw<Traits>({ autostart: [], browsers: [] });
  reading = new Progress();
  managers = new Managers();
  updates = new Updates(this.managers);
  space = new Space();
  devices = new Devices();
  history = new History();
  left = new Leftovers();
  report = new Report();
  selection = new Selection();
  /** Program the list should scroll to and light up. */
  wanted = $state<string | null>(null);
  /** What is being removed right now, also its result until the person closes it. */
  run = $state.raw<Run | null>(null);
  outside = $state.raw<Outside>({ asks: null, others: false });
  /** The right column shows the run. Otherwise a line at the bottom does, and the column is free. */
  watching = $state(true);
  /** The run the right column shows. */
  shown = $derived(this.watching ? this.run : null);
  /** The person clicked the X in the middle of a run. */
  closing = $state(false);
  /** Begins by itself, one after the other. */
  queue = $state.raw<Queued[]>([]);
  /** The start was clicked, the run has not arrived yet. */
  starting = $state(false);
  /** What that start is about. */
  #begins = $state.raw<string[]>([]);
  /** Code why a run did not start. */
  startError = $state<string | null>(null);
  /** An answer is on its way. */
  answering = $state(false);
  /** The answer that did not get through. */
  answerFailed = $state<Answer | null>(null);
  /** A folder could not be opened. */
  folderFailed = $state(false);
  menu = $state.raw<OpenMenu | null>(null);
  /** The introduction lies over everything. */
  intro = $state(false);
  /** The main button on the right should get the focus. */
  toMain = $state(false);
  running = $derived((this.run !== null && !isOver(this.run)) || this.starting);
  /** Programs and packages that are being changed or wait for it. Everything else stays free. */
  changing = $derived(this.#both([...(this.run && !isOver(this.run) ? this.run.items : []).map((i) => i.id), ...this.queue.flatMap((q) => q.ids)]));
  /** From the click on, also before the run is there. What was chosen stays in view until then. */
  taken = $derived(this.#both([...this.changing, ...this.#begins]));
  /** Color the pointer rests on. It shows but is not chosen yet. */
  preview = $state.raw<{ color: ColorName; customColor?: string } | null>(null);

  #system = new MediaQuery('(prefers-color-scheme: dark)');
  dark = $derived(this.settings.brightness === 'auto' ? this.#system.current : this.settings.brightness === 'dark');

  #display = $state(navigator.language);
  /** The label of the button in the question of Windows, which speaks its own language. */
  yes = $derived({ de: 'Ja', en: 'Yes', fr: 'Oui', it: 'Sì' }[spoken(this.#display)]);

  /** An update and its program are the same thing. */
  #both(some: string[]): Set<string> {
    const ids = new Set(some);
    for (const { id, program } of this.updates.list ?? [])
      if (program && (ids.has(id) || ids.has(program))) ids.add(id).add(program);
    return ids;
  }

  async start(): Promise<void> {
    try {
      await this.#load();
      this.ready = true;
    } catch (e) {
      console.error(e);
      this.#speak();
      this.failed = true;
    }
  }

  #ask(): Promise<Run | null> {
    return bridge.run().catch((e) => (console.error(e), null));
  }

  async #load(): Promise<void> {
    let heard = false;
    let looked = false;
    await bridge.listen({
      change: (change) => this.change(change),
      icons: (icons) => this.#addIcons(icons),
      unreadable: (roots) => (this.unreadable = roots),
      run: (run) => {
        heard = true;
        this.#hear(run);
      },
      outside: (outside) => {
        this.outside = outside;
        if (!outside.asks && this.answerFailed === 'showQuestion') this.answerFailed = null;
      },
      closing: () => {
        this.closing = this.running;
        this.watching = true;
      },
      reading: (reading) => {
        this.reading.hear(reading);
        // After the start and after every run, once each. The programs are known before their folders are measured,
        // and that can take minutes on a full disk.
        if (reading.stage !== 'sizes' && reading.stage !== 'done') looked = false;
        else if (!looked) {
          looked = true;
          this.lookAround();
        }
      },
      traits: (traits) => (this.traits = traits),
      memory: (memory) => (this.memory = memory),
    });
    const [data, run] = await Promise.all([bridge.start(), this.#ask()]);
    // An event that came in the meantime is newer.
    if (!heard) this.run = run;
    this.#display = data.displayLanguage;
    this.settings = data.settings;
    this.programs = data.programs;
    this.selection.follow(data.programs);
    this.origin = data.origin;
    this.#addIcons(data.icons);
    setRegion(data.region);
    setInterval(() => this.running || this.lookAround(), CHECK_EVERY);
    this.#speak();
  }

  /** winget and all other package managers, each on its own. */
  lookAround(): void {
    void this.updates.check();
    void this.managers.check();
  }

  /** If it is not there, Janitor gets it, and then it is on. */
  switchManager(key: string, on: boolean): void {
    this.managers.asks = null;
    this.set('managers', { ...this.settings.managers, [key]: on });
    const row = this.managers.row(key);
    if (row && on && !row.there) return void this.launch('install', row.gets, (ids) => bridge.startInstall(ids), 'managers');
    void this.managers.turn(key, on);
  }

  set<K extends keyof Settings>(key: K, value: Settings[K]): void {
    this.settings = { ...this.settings, [key]: value };
    if (key === 'language') this.#speak();
    // When nothing can be saved, the note on the right says so since the start.
    bridge.set(key, value).catch(() => {});
  }

  /** On the first start, or until somebody ended it once. Without a place to remember that, it would come every time. */
  greet(): void {
    this.intro = !this.settings.introSeen && (this.origin === 'new' || this.origin === 'existing') && !this.running;
  }
  endIntro(): void {
    this.intro = false;
    if (!this.settings.introSeen) this.set('introSeen', true);
  }

  toggleFilter(filter: Filter): void {
    this.filters = this.filters.includes(filter) ? this.filters.filter((f) => f !== filter) : [...this.filters, filter];
  }

  /** Another page. What went wrong on the last one is over. */
  open(section: typeof this.section): void {
    const other = this.section !== section;
    if (other) this.left.hide();
    if (other) this.startError = null;
    if (section === 'report') this.report.aiming = false;
    if (other && section === 'report') this.report.from = this.section;
    if (!this.running && !this.left.clearing) this.#leaveResult();
    else if (other) this.watching = false;
    this.section = section;
  }

  wantsUpdate(update: Update): boolean {
    return careful(update) ? this.updates.extra.has(update.id) : !this.settings.offUpdates.includes(update.id);
  }
  setUpdates(updates: Update[], on: boolean): void {
    const { extra } = this.updates;
    for (const { id } of updates.filter(careful)) on ? extra.add(id) : extra.delete(id);
    const known = updates.filter((u) => !careful(u)).map((u) => u.id);
    if (!known.length) return;
    const rest = this.settings.offUpdates.filter((o) => !known.includes(o));
    this.set('offUpdates', on ? rest : [...rest, ...known]);
  }

  /** The person goes on with something else. A result nobody has looked at yet stays. */
  goOn(free: boolean): void {
    if (!this.running && !this.left.clearing) this.#leaveResult();
    else if (free) this.watching = false;
  }
  #leaveResult(): void {
    if (this.watching) this.close();
    else this.space.cleaned = null;
  }

  /** Puts the result away. Whatever still goes on stays, and what waits begins. */
  close(): void {
    this.#putAway();
    void this.next();
  }
  #putAway(): void {
    this.space.cleaned = null;
    if (!this.run || !isOver(this.run)) return;
    this.run = null;
    this.left.hide();
    // Rust only forgets the result. Nobody has to wait for that.
    bridge.answer('finish').catch(console.error);
  }

  /** Shows what removing this one would do. The button on the right starts it. */
  previewRemove(id: string): void {
    if (this.section !== 'programs') this.open('programs');
    if (!this.selection.has(id)) this.selection.only(id);
    this.watching = false;
    this.toMain = true;
  }

  remove(ids: string[]): Promise<void> {
    return this.launch('remove', ids, bridge.startRemove);
  }
  update(ids: string[]): Promise<void> {
    return this.launch('update', ids, bridge.startUpdate);
  }

  /** Packages of the other managers. */
  uninstall(ids: string[]): Promise<void> {
    return this.launch('uninstall', ids, bridge.startUninstall);
  }

  /** Starts it, or puts it behind the run that goes on. */
  async launch(kind: Queued['kind'], all: string[], start: (ids: string[]) => Promise<void>, page = PAGE[kind]): Promise<void> {
    const ids = all.filter((id) => !this.taken.has(id));
    if (!ids.length) return;
    const wanted: Queued = { kind, ids, page, start: () => start(ids) };
    this.shut = [];
    if (!this.running) return this.#begin(wanted, true);
    this.queue = [...this.queue, wanted];
    // There it says at once that it waits, and it can be taken back.
    this.watching = true;
    if (kind === 'remove') this.selection.set(ids, false);
  }

  async #begin({ page, start, ids }: Queued, watching: boolean): Promise<void> {
    this.space.cleaned = null;
    // The old result stays in view until the new run is there, winget sometimes thinks for a while.
    const old = this.run;
    this.watching = watching;
    this.starting = true;
    this.#begins = ids;
    this.startError = null;
    try {
      await start();
      const run = await this.#ask();
      if (this.run === old) this.run = run;
    } catch (e) {
      this.#putAway();
      // The reason stands on the page it belongs to, and nothing waits for a run that never came.
      this.section = page;
      this.queue = [];
      this.startError = String(e);
      this.watching = true;
    } finally {
      this.starting = false;
      this.#begins = [];
    }
  }

  /** What waits longest begins. */
  async next(): Promise<void> {
    const [first, ...rest] = this.queue;
    if (!first || this.running) return;
    this.queue = rest;
    await this.#begin(first, this.watching);
  }
  drop(waiting: Queued): void {
    this.queue = this.queue.filter((q) => q !== waiting);
  }

  #hear(run: Run | null): void {
    this.run = run;
    if (!run || !isOver(run)) return;
    this.closing = false;
    // What did not work has to be read first.
    if (run.items.every(isGone)) void this.next();
  }

  /** Once more, only what did not work. */
  retry(): void {
    if (!this.run) return;
    const [first, ...rest] = tries(this.run);
    if (!first) return;
    this.#once(first.kind, first.ids, false);
    // Only now, or it would count as something that happens to these programs already.
    this.queue = [...rest.map(({ kind, ids }): Queued => ({ kind, ids, page: PAGE[kind], start: () => bridge.startInstall(ids, false) })), ...this.queue];
  }
  /** Once more, with the window of its installer. */
  showInstaller(id: string): void {
    if (this.run) this.#once(this.run.kind, [id], true);
  }
  #once(kind: RunKind, ids: string[], shown: boolean): void {
    if (kind === 'install') void this.launch(kind, ids, (all) => bridge.startInstall(all, shown));
    else if (kind === 'uninstall') void this.launch(kind, ids, bridge.startUninstall);
    else void this.launch('update', ids, (all) => bridge.startUpdate(all, shown));
  }

  /** What only has to be closed, and Janitor knows which program that is. */
  closable = $derived(this.run ? stillOpen(this.run).filter((id) => this.#program(id) && !this.shut.includes(id)) : []);
  /** Closed before the last try. If they are open again, closing them once more is no way out. */
  shut = $state<string[]>([]);
  /** They are being closed right now. */
  shutting = $state(false);
  /** Those that did not want to. */
  stubborn = $state<string[]>([]);
  async closeAndRetry(ids: string[]): Promise<void> {
    if (this.shutting || this.running) return;
    const run = this.run;
    this.shutting = true;
    this.stubborn = [];
    const close = (id: string) => bridge.closeProgram(this.#program(id)!).catch((e) => (console.error(e), false));
    const closed = await Promise.all(ids.map(close));
    this.shutting = false;
    // Meanwhile the person went on with something else.
    if (this.run !== run || this.running) return;
    this.stubborn = ids.filter((_, i) => !closed[i]);
    const ready = ids.filter((_, i) => closed[i]);
    if (!ready.length) return;
    // With those that did not close, or they would be gone from the page without a word.
    this.#once('update', ids, false);
    this.shut = ready;
  }

  #program = (id: string): string | null => this.updates.list?.find((u) => u.id === id)?.program ?? null;
  /** What only works without its old version, and Janitor knows which program that is. */
  renewable = $derived(this.run ? needsRemoval(this.run).filter((id) => this.#program(id)) : []);
  /** The old version goes, and once that is done the new one comes by itself. */
  renew(ids: string[]): void {
    if (this.running) return;
    void this.remove(ids.map((id) => this.#program(id)!));
    // Only now, or it would count as something that happens to these programs already.
    this.queue = [{ kind: 'install', ids, page: PAGE.install, start: () => bridge.startInstall(ids) }, ...this.queue];
  }

  async leave(): Promise<void> {
    await bridge.leave().catch(console.error);
  }
  stay(): void {
    this.closing = false;
    bridge.stay().catch(console.error);
  }

  async answer(answer: Answer): Promise<void> {
    if (this.answering) return;
    this.answering = true;
    this.answerFailed = null;
    try {
      await bridge.answer(answer);
    } catch (e) {
      console.error(e);
      this.answerFailed = answer;
    } finally {
      this.answering = false;
    }
  }

  async openFolder(id: string): Promise<void> {
    this.folderFailed = false;
    try {
      await bridge.openFolder(id);
    } catch (e) {
      console.error(e);
      this.folderFailed = true;
    }
  }

  change({ added, changed, removed }: Change): void {
    const gone = new Set(removed);
    const fresh = new Map(changed.map((p) => [p.id, p]));
    this.programs = [...this.programs.filter((p) => !gone.has(p.id)).map((p) => fresh.get(p.id) ?? p), ...added];
    this.selection.follow(this.programs);
  }

  #addIcons(icons: IconMessage[]): void {
    for (const { id, plate } of icons) this.icons.set(id, { plate, revision: (this.icons.get(id)?.revision ?? 0) + 1 });
  }

  #speak(): void {
    setLanguage(this.settings.language ?? spoken(this.#display));
  }
}

export const app = new App();
